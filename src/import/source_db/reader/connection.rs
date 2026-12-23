// SPDX-License-Identifier: AGPL-3.0-only

use futures_util::{StreamExt, stream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub(crate) struct SourceDbSnapshotSession {
    client: Option<Client>,
    connection_task: Option<tokio::task::JoinHandle<()>>,
}

impl SourceDbSnapshotSession {
    pub(crate) fn new(client: Client, connection_task: tokio::task::JoinHandle<()>) -> Self {
        Self {
            client: Some(client),
            connection_task: Some(connection_task),
        }
    }

    #[cfg(test)]
    fn for_connection_task(connection_task: tokio::task::JoinHandle<()>) -> Self {
        Self {
            client: None,
            connection_task: Some(connection_task),
        }
    }

    pub(crate) fn client(&self) -> &Client {
        self.client
            .as_ref()
            .expect("snapshot client exists until session finish")
    }

    pub(crate) async fn finish(mut self) -> Result<(), SourceDbReaderError> {
        let rollback = match self.client.as_ref() {
            Some(client) => {
                match timeout(SNAPSHOT_ROLLBACK_TIMEOUT, client.batch_execute("ROLLBACK")).await {
                    Ok(result) => result.map_err(SourceDbReaderError::Postgres),
                    Err(_) => Err(SourceDbReaderError::SnapshotRollbackTimedOut),
                }
            }
            None => Ok(()),
        };
        self.client.take();
        let shutdown = finish_connection_task(
            &mut self.connection_task,
            SNAPSHOT_CONNECTION_SHUTDOWN_TIMEOUT,
        )
        .await;
        rollback.and(shutdown)
    }
}

impl Drop for SourceDbSnapshotSession {
    fn drop(&mut self) {
        self.client.take();
        abort_connection_task(&mut self.connection_task);
    }
}

fn abort_connection_task(task: &mut Option<tokio::task::JoinHandle<()>>) {
    if let Some(task) = task.take() {
        task.abort();
    }
}

async fn finish_connection_task(
    task: &mut Option<tokio::task::JoinHandle<()>>,
    shutdown_timeout: Duration,
) -> Result<(), SourceDbReaderError> {
    let Some(connection_task) = task.as_mut() else {
        return Ok(());
    };
    match timeout(shutdown_timeout, connection_task).await {
        Ok(result) => {
            task.take();
            result.map_err(|error| SourceDbReaderError::SnapshotConnectionTaskFailed {
                cancelled: error.is_cancelled(),
                panicked: error.is_panic(),
            })
        }
        Err(_) => {
            task.as_ref()
                .expect("connection task remains owned after shutdown timeout")
                .abort();
            let aborted = timeout(
                shutdown_timeout,
                task.as_mut()
                    .expect("connection task remains owned while aborting"),
            )
            .await;
            match aborted {
                Ok(Ok(())) => {
                    task.take();
                    Err(SourceDbReaderError::SnapshotConnectionShutdownTimedOut)
                }
                Ok(Err(error)) if error.is_cancelled() => {
                    task.take();
                    Err(SourceDbReaderError::SnapshotConnectionShutdownTimedOut)
                }
                Ok(Err(error)) => {
                    task.take();
                    Err(SourceDbReaderError::SnapshotConnectionTaskFailed {
                        cancelled: error.is_cancelled(),
                        panicked: error.is_panic(),
                    })
                }
                Err(_) => {
                    let connection_task = task
                        .take()
                        .expect("timed-out connection task remains owned for draining");
                    spawn_connection_task_drain(connection_task);
                    Err(SourceDbReaderError::SnapshotConnectionAbortTimedOut)
                }
            }
        }
    }
}

#[cfg(test)]
tokio::task_local! {
    static DRAINED_CONNECTION: tokio::sync::mpsc::UnboundedSender<tokio::task::Id>;
}

fn spawn_connection_task_drain(connection_task: tokio::task::JoinHandle<()>) {
    // A JoinHandle detaches its task when dropped. Keep the non-cooperative
    // aborted task owned by a runtime task until it actually reaches a terminal
    // state; the bounded caller can then report the timeout without leaking an
    // unowned PostgreSQL connection task.
    #[cfg(test)]
    let witness = DRAINED_CONNECTION.try_with(Clone::clone).ok();
    tokio::spawn(async move {
        let _result = connection_task.await;
        #[cfg(test)]
        if let (Some(sender), Err(error)) = (witness, _result) {
            let _ = sender.send(error.id());
        }
    });
}

/// A read-only source transaction that keeps one PostgreSQL snapshot available
/// for bounded capture lanes. Dropping the lease releases the source snapshot;
/// callers must retain it until every lane has completed.
pub(crate) struct ExportedSnapshotLease {
    session: SourceDbSnapshotSession,
    snapshot_id: String,
}

impl ExportedSnapshotLease {
    pub(crate) fn snapshot_id(&self) -> &str {
        &self.snapshot_id
    }

    /// Run one bounded read in the owner transaction for this exact exported
    /// snapshot. Capture lanes must finish before the lease does.
    pub(crate) fn client(&self) -> &Client {
        self.session.client()
    }

    pub(crate) async fn finish(self) -> Result<(), SourceDbReaderError> {
        self.session.finish().await
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceConnectionKind {
    Reader,
    Takeover { allow_private_plaintext: bool },
}

async fn connect_source(
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    limits: SourceDbReadLimits,
) -> Result<(Client, tokio::task::JoinHandle<()>), SourceDbReaderError> {
    connect_source_for(source, password, limits, SourceConnectionKind::Reader).await
}

pub(crate) async fn connect_source_for(
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    limits: SourceDbReadLimits,
    kind: SourceConnectionKind,
) -> Result<(Client, tokio::task::JoinHandle<()>), SourceDbReaderError> {
    if !postgres_source_queries_allowed() {
        return Err(SourceDbReaderError::SourceQueriesForbiddenAfterHandoff);
    }
    let user = source
        .user()
        .ok_or(SourceDbReaderError::SourceUserRequired)?;
    let connect_started = tokio::time::Instant::now();
    let (client, connection_task) = timeout(limits.connect_timeout, async {
        let addresses = resolve_source_addresses(source).await?;
        if addresses.is_empty() {
            return Err(SourceDbReaderError::SourceAddressesUnavailable);
        }
        let mut connection_limits = limits;
        connection_limits.connect_timeout = limits
            .connect_timeout
            .saturating_sub(connect_started.elapsed());
        if connection_limits.connect_timeout.is_zero() {
            return Err(SourceDbReaderError::ConnectTimedOut);
        }

        match source_transport(source, &addresses, kind) {
            SourceTransport::PlaintextLoopback => {
                connect_source_without_tls(source, user, password, connection_limits, &addresses)
                    .await
            }
            SourceTransport::VerifiedTls => {
                let addresses =
                    answering_source_addresses(&addresses, connection_limits.connect_timeout).await;
                connect_source_with_tls(source, user, password, connection_limits, &addresses).await
            }
            SourceTransport::PrivateNetworkMayUsePlaintext => {
                connect_private_source(source, user, password, connection_limits, &addresses).await
            }
        }
    })
    .await
    .map_err(|_| SourceDbReaderError::ConnectTimedOut)??;
    admit_source_connection(source, client, connection_task, limits).await
}

/// Resolve once and pin every attempt to its returned address. For DNS hosts,
/// the original hostname is still supplied to PostgreSQL so Rustls verifies
/// the certificate against that name.
async fn resolve_source_addresses(
    source: &ReadOnlySource,
) -> Result<Vec<std::net::SocketAddr>, SourceDbReaderError> {
    let host = source.connection_host();
    let port = source.port();
    let mut addresses = match host.parse::<std::net::IpAddr>() {
        Ok(address) => vec![std::net::SocketAddr::new(address, port)],
        Err(_) => tokio::net::lookup_host((host, port))
            .await?
            .collect::<Vec<_>>(),
    };

    // Preserve resolver order while avoiding a duplicate attempt.
    let mut seen = std::collections::HashSet::new();
    addresses.retain(|address| seen.insert(*address));
    Ok(addresses)
}

/// How the sources of this process were reached, by host and port.
#[derive(Default)]
struct SourceTransportHistory {
    verified_tls: std::collections::BTreeSet<(String, u16)>,
    warned_of_clear: std::collections::BTreeSet<(String, u16)>,
}

fn transport_history() -> std::sync::MutexGuard<'static, SourceTransportHistory> {
    static HISTORY: std::sync::LazyLock<std::sync::Mutex<SourceTransportHistory>> =
        std::sync::LazyLock::new(Default::default);
    HISTORY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn transport_key(source: &ReadOnlySource) -> (String, u16) {
    (source.connection_host().to_ascii_lowercase(), source.port())
}

/// Say once per source that its history crosses the network in clear.
fn note_clear_connection(source: &ReadOnlySource, addresses: &[std::net::SocketAddr]) {
    if addresses.iter().all(|address| address.ip().is_loopback()) {
        return;
    }
    if transport_history().warned_of_clear.insert(transport_key(source)) {
        tracing::warn!(
            "the source database declined TLS and is read in clear on the private network; if its server has a trusted certificate, add ?sslmode=verify-full to the source URL"
        );
    }
}

/// The URL to keep for later reads of an imported source. Once a connection
/// used verified TLS the kept URL demands it, so that a later refusal of TLS
/// ends the read instead of turning it into clear text.
pub fn source_url_to_keep(source: &ReadOnlySource, source_url: &str) -> String {
    if source.requires_verified_tls()
        || !transport_history().verified_tls.contains(&transport_key(source))
    {
        return source_url.to_owned();
    }
    format!("{source_url}?sslmode=verify-full")
}

async fn connect_private_source(
    source: &ReadOnlySource,
    user: &str,
    password: &SourceDbPassword,
    limits: SourceDbReadLimits,
    addresses: &[std::net::SocketAddr],
) -> Result<(Client, tokio::task::JoinHandle<()>), SourceDbReaderError> {
    let probe_timeout = private_source_probe_timeout(limits.connect_timeout, addresses.len());
    let (tls_addresses, plaintext_addresses, last_probe_error) =
        probe_private_source_addresses(addresses, probe_timeout).await;

    // Try every SSL-capable endpoint with verified TLS first. A certificate,
    // TLS handshake or PostgreSQL authentication error is returned as-is; it
    // can never cause a retry against a plaintext endpoint.
    if !tls_addresses.is_empty() {
        return connect_source_with_tls(source, user, password, limits, &tls_addresses).await;
    }
    if !plaintext_addresses.is_empty() {
        // The refusal of TLS is not authenticated. From a server that proved
        // itself before, it may come from someone else on the network.
        if transport_history().verified_tls.contains(&transport_key(source)) {
            return Err(SourceDbReaderError::SourceTlsDeclined);
        }
        note_clear_connection(source, &plaintext_addresses);
        return connect_source_without_tls(source, user, password, limits, &plaintext_addresses)
            .await;
    }

    Err(last_probe_error.map_or(
        SourceDbReaderError::SourceAddressesUnavailable,
        SourceDbReaderError::from,
    ))
}

/// The addresses worth a verified-TLS attempt, in resolver order. The driver
/// tries addresses one after another, so one that never answers would use the
/// whole connect budget before the next is tried. A server that declines TLS
/// is still refused by the driver, and with no answer at all every address is
/// kept, so that the attempt ends with the driver's own error. Once one address
/// offers TLS the others get [`SOURCE_TLS_ANSWER_GRACE`] only: a silent one must
/// not hold up every connection to a source that answers.
async fn answering_source_addresses(
    addresses: &[std::net::SocketAddr],
    connect_budget: Duration,
) -> Vec<std::net::SocketAddr> {
    if addresses.len() <= 1 {
        return addresses.to_vec();
    }
    let probe_timeout = private_source_probe_timeout(connect_budget, addresses.len());
    let (tls_addresses, plaintext_addresses, _) =
        probe_source_addresses(addresses, probe_timeout, Some(SOURCE_TLS_ANSWER_GRACE)).await;
    if !tls_addresses.is_empty() {
        tls_addresses
    } else if !plaintext_addresses.is_empty() {
        plaintext_addresses
    } else {
        addresses.to_vec()
    }
}

/// Keep one destination's SSL offer open for the full configured budget. With
/// multiple destinations, use three quarters of the remaining budget for
/// concurrent probes and reserve the final quarter for an answered endpoint's
/// verified-TLS or plaintext PostgreSQL startup. Dividing by bounded batches
/// keeps that reserve available even for a large DNS answer set.
fn private_source_probe_timeout(connect_budget: Duration, address_count: usize) -> Duration {
    if address_count <= 1 {
        return connect_budget;
    }
    let probe_budget = connect_budget.saturating_sub(connect_budget / 4);
    let batch_count = address_count.div_ceil(SOURCE_SSL_PROBE_CONCURRENCY);
    let batch_count = u32::try_from(batch_count).unwrap_or(u32::MAX).max(1);
    probe_budget / batch_count
}

/// Probe every resolved destination concurrently, with bounded fanout
/// and a short per-address deadline. This keeps TLS preference for a mixed set
/// without letting one later blackholed address consume the full connect
/// timeout after an earlier address has already answered.
async fn probe_private_source_addresses(
    addresses: &[std::net::SocketAddr],
    attempt_timeout: Duration,
) -> (
    Vec<std::net::SocketAddr>,
    Vec<std::net::SocketAddr>,
    Option<io::Error>,
) {
    probe_source_addresses(addresses, attempt_timeout, None).await
}

/// The probe itself. With `tls_answer_grace`, the probes still open that long
/// after the first TLS offer are dropped and their addresses left out.
async fn probe_source_addresses(
    addresses: &[std::net::SocketAddr],
    attempt_timeout: Duration,
    tls_answer_grace: Option<Duration>,
) -> (
    Vec<std::net::SocketAddr>,
    Vec<std::net::SocketAddr>,
    Option<io::Error>,
) {
    let probes = stream::iter(addresses.iter().copied().enumerate().map(
        |(index, address)| async move {
            let probe = async {
                let mut stream = tokio::net::TcpStream::connect(address).await?;
                postgres_ssl_supported(&mut stream).await
            };
            let outcome = match timeout(attempt_timeout, probe).await {
                Ok(result) => result,
                Err(_) => Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "PostgreSQL SSL probe timed out",
                )),
            };
            (index, address, outcome)
        },
    ))
    .buffer_unordered(SOURCE_SSL_PROBE_CONCURRENCY);
    tokio::pin!(probes);
    let mut outcomes = Vec::with_capacity(addresses.len());
    let mut answer_deadline = None;
    loop {
        let next = match answer_deadline {
            Some(deadline) => tokio::time::timeout_at(deadline, probes.next())
                .await
                .ok()
                .flatten(),
            None => probes.next().await,
        };
        let Some(outcome) = next else { break };
        if answer_deadline.is_none() && matches!(outcome, (_, _, Ok(true))) {
            answer_deadline = tls_answer_grace.map(|grace| tokio::time::Instant::now() + grace);
        }
        outcomes.push(outcome);
    }

    // Keep resolver preference for later PostgreSQL connection attempts even
    // though probe completion itself is concurrent.
    outcomes.sort_by_key(|(index, _, _)| *index);
    let mut tls_addresses = Vec::new();
    let mut plaintext_addresses = Vec::new();
    let mut last_probe_error = None;
    for (_, address, outcome) in outcomes {
        match outcome {
            Ok(true) => tls_addresses.push(address),
            Ok(false) => plaintext_addresses.push(address),
            Err(error) => last_probe_error = Some(error),
        }
    }
    (tls_addresses, plaintext_addresses, last_probe_error)
}

async fn connect_source_with_tls(
    source: &ReadOnlySource,
    user: &str,
    password: &SourceDbPassword,
    limits: SourceDbReadLimits,
    addresses: &[std::net::SocketAddr],
) -> Result<(Client, tokio::task::JoinHandle<()>), SourceDbReaderError> {
    let configuration =
        source_configuration(source, user, password, limits, addresses, SslMode::Require);
    let tls = verified_source_tls()?;
    let (client, connection) = match configuration.connect(tls).await {
        Ok(connected) => connected,
        Err(error) if error.code().is_none() && !rejected_certificate(&error) => {
            let probe_timeout =
                private_source_probe_timeout(limits.connect_timeout, addresses.len());
            let (offering, declining, _) =
                probe_private_source_addresses(addresses, probe_timeout).await;
            return Err(if offering.is_empty() && !declining.is_empty() {
                SourceDbReaderError::SourceTlsDeclined
            } else {
                error.into()
            });
        }
        Err(error) => return Err(error.into()),
    };
    transport_history().verified_tls.insert(transport_key(source));
    let connection_task = tokio::spawn(drive_source_connection(connection));
    Ok((client, connection_task))
}

async fn connect_source_without_tls(
    source: &ReadOnlySource,
    user: &str,
    password: &SourceDbPassword,
    limits: SourceDbReadLimits,
    addresses: &[std::net::SocketAddr],
) -> Result<(Client, tokio::task::JoinHandle<()>), SourceDbReaderError> {
    let configuration =
        source_configuration(source, user, password, limits, addresses, SslMode::Disable);
    let (client, connection) = configuration.connect(NoTls).await?;
    let connection_task = tokio::spawn(drive_source_connection(connection));
    Ok((client, connection_task))
}

fn source_configuration(
    source: &ReadOnlySource,
    user: &str,
    password: &SourceDbPassword,
    limits: SourceDbReadLimits,
    addresses: &[std::net::SocketAddr],
    ssl_mode: SslMode,
) -> Config {
    let mut configuration = Config::new();
    for address in addresses {
        configuration
            .host(source.connection_host())
            .hostaddr(address.ip());
    }
    configuration
        .port(source.port())
        .user(user)
        .password(password.as_str())
        .dbname(source.database_name())
        .ssl_mode(ssl_mode)
        .connect_timeout(limits.connect_timeout);
    configure_source_keepalives(&mut configuration);
    configuration
}

fn verified_source_tls() -> Result<MakeRustlsConnect, SourceDbReaderError> {
    crate::crypto::install_default_provider();
    let (tls, certificate_errors) = MakeRustlsConnect::with_native_certs()
        .map_err(|_| SourceDbReaderError::NativeTrustStoreUnavailable)?;
    if !certificate_errors.is_empty() {
        tracing::warn!(
            count = certificate_errors.len(),
            "some native TLS certificates could not be loaded"
        );
    }
    Ok(tls)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourceTransport {
    /// A literal loopback address, including the guided SSH tunnel.
    PlaintextLoopback,
    /// TLS is required on every resolved destination, including a mixed DNS
    /// answer set with both private and public addresses.
    VerifiedTls,
    /// Private home-network destinations may use plaintext only after the
    /// PostgreSQL server explicitly declines the SSL request.
    PrivateNetworkMayUsePlaintext,
}

fn source_transport(
    source: &ReadOnlySource,
    addresses: &[std::net::SocketAddr],
    kind: SourceConnectionKind,
) -> SourceTransport {
    if source.requires_verified_tls() {
        return SourceTransport::VerifiedTls;
    }
    if source.is_loopback() && !source.verifies_history_role() {
        // The guided import and take-over both use a local SSH forward.
        // The remote certificate need not name the loopback address.
        return SourceTransport::PlaintextLoopback;
    }
    // The source application's role can have write access. Never accept
    // a remote refusal of TLS for that role without explicit consent.
    let allow_private_plaintext = match kind {
        SourceConnectionKind::Takeover {
            allow_private_plaintext,
        } if !source.is_loopback() => allow_private_plaintext,
        _ => source.verifies_history_role(),
    };
    if !allow_private_plaintext
        || addresses.is_empty()
        || !addresses
            .iter()
            .all(|address| is_private_source_address(address.ip()))
    {
        SourceTransport::VerifiedTls
    } else {
        SourceTransport::PrivateNetworkMayUsePlaintext
    }
}

fn is_private_source_address(address: std::net::IpAddr) -> bool {
    match address {
        std::net::IpAddr::V4(address) => {
            address.is_loopback() || address.is_private() || address.is_link_local()
        }
        std::net::IpAddr::V6(address) => {
            address.is_loopback()
                || address.is_unique_local()
                || address.is_unicast_link_local()
                || address.to_ipv4_mapped().is_some_and(|mapped| {
                    mapped.is_loopback() || mapped.is_private() || mapped.is_link_local()
                })
        }
    }
}

const POSTGRES_SSL_REQUEST: [u8; 8] = [0, 0, 0, 8, 4, 210, 22, 47];
const SOURCE_SSL_PROBE_CONCURRENCY: usize = 16;
/// How long the other addresses of a verified-TLS source may still answer once
/// one has offered TLS.
const SOURCE_TLS_ANSWER_GRACE: Duration = Duration::from_millis(500);

/// Send PostgreSQL's eight-byte SSLRequest and report only its defined S/N
/// replies. No user or database credentials are sent during this probe.
async fn postgres_ssl_supported<S>(stream: &mut S) -> std::io::Result<bool>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    stream.write_all(&POSTGRES_SSL_REQUEST).await?;
    let mut response = [0];
    stream.read_exact(&mut response).await?;
    match response[0] {
        b'S' => Ok(true),
        b'N' => Ok(false),
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "PostgreSQL SSLRequest returned neither S nor N",
        )),
    }
}

/// Check privileges using catalogues alone. No credential table is named or
/// opened. Privilege checks include grants inherited by the current role and
/// column-level INSERT/UPDATE grants on source relations.
const HISTORY_ROLE_SQL: &str = r#"
SELECT
    EXISTS (
        SELECT 1 FROM pg_catalog.pg_namespace AS n
        WHERE n.nspname = 'private'
          AND pg_catalog.has_schema_privilege(current_user, n.oid, 'USAGE')
    ) AS private_usage,
    pg_catalog.has_database_privilege(current_user, current_database(), 'CREATE')
    OR pg_catalog.has_schema_privilege(current_user, 'public', 'CREATE')
    OR EXISTS (
        SELECT 1
        FROM pg_catalog.pg_class AS c
        JOIN pg_catalog.pg_namespace AS n ON n.oid = c.relnamespace
        WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p', 'v', 'f')
          AND (
              pg_catalog.has_table_privilege(current_user, c.oid, 'DELETE,TRUNCATE,TRIGGER')
              OR pg_catalog.has_any_column_privilege(current_user, c.oid, 'INSERT,UPDATE')
          )
    ) AS writable
"#;

async fn admit_source_connection(
    source: &ReadOnlySource,
    client: Client,
    connection_task: tokio::task::JoinHandle<()>,
    limits: SourceDbReadLimits,
) -> Result<(Client, tokio::task::JoinHandle<()>), SourceDbReaderError> {
    if source.verifies_history_role() {
        let checked = async {
            let row = within_source_reply_deadline(
                limits.connect_timeout,
                client.query_one(HISTORY_ROLE_SQL, &[]),
            )
            .await?;
            if row.try_get::<_, bool>("private_usage")? {
                return Err(SourceDbReaderError::PrivateSchemaUsageGranted);
            }
            if row.try_get::<_, bool>("writable")? {
                return Err(SourceDbReaderError::SourceRoleWritable);
            }
            Ok(())
        }
        .await;
        if let Err(error) = checked {
            connection_task.abort();
            return Err(error);
        }
    }
    Ok((client, connection_task))
}

/// Grace beyond the source's statement timeout for one reply. The source ends
/// a slow statement first; this bounds a peer that keeps the transport open
/// but has stopped replying.
const SOURCE_REPLY_GRACE: Duration = Duration::from_secs(5 * 60);
/// The reply deadline of a read with no `SourceDbReadLimits` in reach: the
/// longest statement timeout `SourceDbReadLimits::validate` accepts, plus the
/// grace.
pub(crate) const MAX_SOURCE_REPLY_DEADLINE: Duration =
    Duration::from_secs(24 * 60 * 60 + SOURCE_REPLY_GRACE.as_secs());
/// TCP keepalive probes find a source host that went away without closing the
/// connection.
const SOURCE_KEEPALIVE_IDLE: Duration = Duration::from_secs(60);
const SOURCE_KEEPALIVE_INTERVAL: Duration = Duration::from_secs(15);
const SOURCE_KEEPALIVE_RETRIES: u32 = 4;

fn configure_source_keepalives(configuration: &mut Config) {
    configuration
        .keepalives(true)
        .keepalives_idle(SOURCE_KEEPALIVE_IDLE)
        .keepalives_interval(SOURCE_KEEPALIVE_INTERVAL)
        .keepalives_retries(SOURCE_KEEPALIVE_RETRIES);
}

/// The client-side deadline for one reply of the source under `limits`.
pub(crate) fn source_reply_deadline(limits: SourceDbReadLimits) -> Duration {
    limits
        .copy_statement_timeout
        .saturating_add(SOURCE_REPLY_GRACE)
}

/// Await one reply of the source, such as the next COPY row, for at most
/// `deadline`. A stalled peer ends the read with the typed
/// [`SourceDbReaderError::SourceReplyTimedOut`]; the caller then drops its
/// session, which releases the connection task.
pub(crate) async fn within_source_reply_deadline<T, E>(
    deadline: Duration,
    reply: impl std::future::Future<Output = Result<T, E>>,
) -> Result<T, SourceDbReaderError>
where
    SourceDbReaderError: From<E>,
{
    match timeout(deadline, reply).await {
        Ok(result) => result.map_err(SourceDbReaderError::from),
        Err(_) => Err(SourceDbReaderError::SourceReplyTimedOut),
    }
}

/// Drive a source connection until it ends. The driver's own `Future` writes
/// the text of every server notice to the log; the source database chooses
/// that text, so notices are read and dropped here instead.
async fn drive_source_connection<S, T>(mut connection: tokio_postgres::Connection<S, T>)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    while let Some(Ok(_)) = std::future::poll_fn(|context| connection.poll_message(context)).await {
    }
}

#[cfg(test)]
mod source_wire_tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
    use tokio_postgres::tls::NoTlsStream;

    use super::*;

    pub(super) const SENTINEL: &str = "harmless-fix-b5-sentinel";

    fn backend(tag: u8, body: &[u8]) -> Vec<u8> {
        let mut message = vec![tag];
        let length = i32::try_from(body.len() + 4).expect("short message");
        message.extend_from_slice(&length.to_be_bytes());
        message.extend_from_slice(body);
        message
    }

    /// An ErrorResponse or NoticeResponse body whose message, detail and hint
    /// all carry `text`.
    fn server_fields(severity: &str, code: &str, text: &str) -> Vec<u8> {
        let mut body = Vec::new();
        for (field, value) in [
            (b'S', severity),
            (b'V', severity),
            (b'C', code),
            (b'M', text),
            (b'D', text),
            (b'H', text),
        ] {
            body.push(field);
            body.extend_from_slice(value.as_bytes());
            body.push(0);
        }
        body.push(0);
        body
    }

    pub(super) fn notice(text: &str) -> Vec<u8> {
        backend(b'N', &server_fields("NOTICE", "01000", text))
    }

    pub(super) fn refusal(code: &str, text: &str) -> Vec<u8> {
        let mut reply = backend(b'E', &server_fields("ERROR", code, text));
        reply.extend(backend(b'Z', b"I"));
        reply
    }

    /// Read the startup message and accept the client without a password.
    pub(super) async fn accept(server: &mut DuplexStream) {
        let length = server.read_i32().await.expect("startup length");
        let mut startup = vec![0; usize::try_from(length - 4).expect("startup body")];
        server.read_exact(&mut startup).await.expect("startup body");
        let mut ready = backend(b'R', &0_i32.to_be_bytes());
        ready.extend(backend(b'Z', b"I"));
        server.write_all(&ready).await.expect("authentication");
    }

    /// Read one typed frontend message, such as a simple query.
    pub(super) async fn read_request(server: &mut DuplexStream) {
        server.read_u8().await.expect("message type");
        let length = server.read_i32().await.expect("message length");
        let mut body = vec![0; usize::try_from(length - 4).expect("message body")];
        server.read_exact(&mut body).await.expect("message body");
    }

    /// An in-memory PostgreSQL transport; the test plays the server on the
    /// returned end.
    pub(super) async fn connect_in_memory<F>(
        server: impl FnOnce(DuplexStream) -> F,
    ) -> (
        Client,
        tokio_postgres::Connection<DuplexStream, NoTlsStream>,
    )
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        let (client_end, server_end) = tokio::io::duplex(64 * 1024);
        tokio::spawn(server(server_end));
        let mut configuration = Config::new();
        configuration
            .user("reader")
            .dbname("sourcedb")
            .ssl_mode(SslMode::Disable);
        configuration
            .connect_raw(client_end, NoTls)
            .await
            .expect("in-memory startup")
    }

    fn public_chain(error: &dyn std::error::Error) -> String {
        let mut lines = vec![error.to_string()];
        let mut cause = error.source();
        while let Some(next) = cause {
            lines.push(next.to_string());
            cause = next.source();
        }
        lines.join("\n")
    }

    /// The operator sees the SQLSTATE of a server refusal, never its text, in
    /// every error and cause that `report_outcome` prints; a server notice is
    /// consumed by the driver instead of being written to the log.
    #[tokio::test]
    async fn source_server_text_stays_out_of_public_errors() {
        let (client, connection) = connect_in_memory(|mut server| async move {
            accept(&mut server).await;
            server.write_all(&notice(SENTINEL)).await.expect("notice");
            for _ in 0..2 {
                read_request(&mut server).await;
                server
                    .write_all(&refusal("42P01", SENTINEL))
                    .await
                    .expect("refusal");
            }
            let _ = server.read_u8().await;
        })
        .await;
        let driver = tokio::spawn(drive_source_connection(connection));
        let reader = SourceDbReaderError::from(
            client
                .batch_execute("SELECT 1")
                .await
                .expect_err("the server refuses"),
        );
        let direct = crate::source_db_direct::SourceDbDirectError::from(
            client
                .batch_execute("SELECT 1")
                .await
                .expect_err("the server refuses"),
        );
        for public in [public_chain(&reader), public_chain(&direct)] {
            assert!(public.contains("SQLSTATE 42P01"), "{public}");
            assert!(!public.contains(SENTINEL), "{public}");
        }
        drop(client);
        driver.await.expect("the driver ends with the connection");
    }

    /// A peer that authenticates, then keeps the transport open without
    /// replying, ends the wait with the typed deadline error, and dropping the
    /// session releases the connection task.
    #[tokio::test(start_paused = true)]
    async fn a_stalled_source_reply_ends_with_a_typed_error_and_releases_the_connection() {
        let (client, connection) = connect_in_memory(|mut server| async move {
            accept(&mut server).await;
            read_request(&mut server).await;
            std::future::pending::<()>().await;
        })
        .await;
        let (released, connection_released) = tokio::sync::oneshot::channel::<()>();
        let connection_task = tokio::spawn(async move {
            let _released = released;
            drive_source_connection(connection).await;
        });
        let session = SourceDbSnapshotSession::new(client, connection_task);
        let error = within_source_reply_deadline(
            Duration::from_secs(60),
            session.client().batch_execute("SELECT 1"),
        )
        .await
        .expect_err("the source never replies");
        assert!(
            matches!(error, SourceDbReaderError::SourceReplyTimedOut),
            "{error}"
        );
        drop(session);
        assert!(
            connection_released.await.is_err(),
            "the connection task ended without completing"
        );
    }

    /// A peer that authenticates, then never answers the first statement.
    async fn silent_after_authentication() -> (Client, tokio::task::JoinHandle<()>) {
        let (client, connection) = connect_in_memory(|mut server| async move {
            accept(&mut server).await;
            read_request(&mut server).await;
            std::future::pending::<()>().await;
        })
        .await;
        (client, tokio::spawn(drive_source_connection(connection)))
    }

    /// Snapshot setup, the first statement of every source read, ends at the
    /// reply deadline of its limits when the source never answers.
    #[tokio::test(start_paused = true)]
    async fn a_source_that_never_answers_snapshot_setup_ends_with_the_typed_deadline_error() {
        let (client, _driver) = silent_after_authentication().await;
        let source =
            ReadOnlySource::parse("postgresql://reader@127.0.0.1/sourcedb").expect("valid source");
        let limits = SourceDbReadLimits::default();
        let setup = timeout(
            source_reply_deadline(limits) + Duration::from_secs(1),
            prepare_read_only_snapshot(&client, &source, limits),
        )
        .await
        .expect("the setup wait is bounded by the reply deadline");
        match setup {
            Err(SourceDbReaderError::SourceReplyTimedOut) => {}
            Err(other) => panic!("expected the typed deadline error, got {other}"),
            Ok(_) => panic!("the silent source completed the setup"),
        }
    }

    /// The statement that opens each checkpoint read ends at the reply deadline
    /// of its limits when the source stops answering before it.
    #[tokio::test(start_paused = true)]
    async fn a_source_silent_before_a_checkpoint_ends_with_the_typed_deadline_error() {
        let (client, _driver) = silent_after_authentication().await;
        let limits = SourceDbReadLimits::default();
        let opened = timeout(
            checkpoint_reply_deadline(limits) + Duration::from_secs(1),
            limit_checkpoint_statements(&client, limits),
        )
        .await
        .expect("the checkpoint setup is bounded by the reply deadline");
        assert!(
            matches!(opened, Err(SourceDbReaderError::SourceReplyTimedOut)),
            "{opened:?}"
        );
    }

    /// A page read ends at the reply deadline of the limits its budget came
    /// from when the source never answers it.
    #[tokio::test(start_paused = true)]
    async fn a_page_read_from_a_silent_source_ends_with_the_typed_deadline_error() {
        let (client, _driver) = silent_after_authentication().await;
        let limits = SourceDbReadLimits::default();
        let read = timeout(
            source_reply_deadline(limits) + Duration::from_secs(1),
            query_bounded(&client, "SELECT 1", &[], "positions", limits.page_budget()),
        )
        .await
        .expect("the page read is bounded by the reply deadline");
        assert!(
            matches!(read, Err(SourceDbReaderError::SourceReplyTimedOut)),
            "{read:?}"
        );
    }

    /// A server that answers every SSLRequest with "no TLS".
    async fn declining_server() -> std::net::SocketAddr {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("listener");
        let address = listener.local_addr().expect("listener address");
        tokio::spawn(async move {
            while let Ok((mut server, _)) = listener.accept().await {
                let mut request = [0; 8];
                if server.read_exact(&mut request).await.is_ok() {
                    let _ = server.write_all(b"N").await;
                }
            }
        });
        address
    }

    /// Once a source proved itself with verified TLS, a refusal of TLS ends
    /// the connection, and the URL kept for later reads demands TLS.
    #[tokio::test]
    async fn a_source_that_used_verified_tls_is_not_read_in_clear_later() {
        let address = declining_server().await;
        let url = format!("postgresql://reader@127.0.0.1:{}/sourcedb", address.port());
        let source = ReadOnlySource::parse(&url)
            .expect("valid source")
            .require_history_role();
        let password = SourceDbPassword::from_bytes(b"fixture-password").expect("password");
        assert_eq!(source_url_to_keep(&source, &url), url);

        transport_history().verified_tls.insert(transport_key(&source));
        let refused = connect_source(&source, &password, SourceDbReadLimits::default()).await;
        assert!(matches!(refused, Err(SourceDbReaderError::SourceTlsDeclined)));

        let kept = source_url_to_keep(&source, &url);
        assert_eq!(kept, format!("{url}?sslmode=verify-full"));
        let kept_source = ReadOnlySource::parse(&kept).expect("valid kept URL");
        assert!(kept_source.requires_verified_tls());
        assert_eq!(source_url_to_keep(&kept_source, &kept), kept);
        let refused = connect_source(&kept_source, &password, SourceDbReadLimits::default()).await;
        assert!(matches!(refused, Err(SourceDbReaderError::SourceTlsDeclined)));
    }

    /// A silent address beside answering ones does not use up the probe's
    /// share of the connect budget, and every answering address stays
    /// available to the driver, in resolver order.
    #[tokio::test]
    async fn a_silent_address_does_not_hold_up_the_verified_tls_addresses_that_answer() {
        let mut addresses = Vec::new();
        let mut listeners = Vec::new();
        for _ in 0..3 {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("listener");
            addresses.push(listener.local_addr().expect("listener address"));
            listeners.push(listener);
        }
        // The backlog accepts the connection; nothing ever answers on it.
        let _silent = listeners.remove(1);
        for listener in listeners {
            tokio::spawn(async move {
                let (mut server, _) = listener.accept().await.expect("probe accept");
                let mut request = [0; 8];
                server.read_exact(&mut request).await.expect("SSLRequest");
                assert_eq!(request, POSTGRES_SSL_REQUEST);
                server.write_all(b"S").await.expect("TLS response");
            });
        }

        // The silent address alone would hold the probe for 15 of these 20
        // seconds, as long as a whole live current-position read may take.
        let usable = timeout(
            Duration::from_secs(5),
            answering_source_addresses(&addresses, Duration::from_secs(20)),
        )
        .await
        .expect("the answering addresses are used without waiting for the silent one");
        assert_eq!(usable, [addresses[0], addresses[2]]);
    }

    #[test]
    fn the_reply_deadline_outlasts_the_source_statement_timeout() {
        let limits = SourceDbReadLimits::default();
        assert_eq!(
            source_reply_deadline(limits),
            limits.copy_statement_timeout + SOURCE_REPLY_GRACE
        );
    }

    #[test]
    fn source_connections_probe_a_peer_that_went_away() {
        let mut configuration = Config::new();
        configure_source_keepalives(&mut configuration);
        assert!(configuration.get_keepalives());
        assert_eq!(configuration.get_keepalives_idle(), SOURCE_KEEPALIVE_IDLE);
        assert_eq!(
            configuration.get_keepalives_interval(),
            Some(SOURCE_KEEPALIVE_INTERVAL)
        );
        assert_eq!(
            configuration.get_keepalives_retries(),
            Some(SOURCE_KEEPALIVE_RETRIES)
        );
    }
}
