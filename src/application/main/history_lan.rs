// SPDX-License-Identifier: AGPL-3.0-only

// `lan-tls --listen-ip`: the TLS identity of a history-only Hub's private LAN
// listener (Linux-first gap 1). The Hub serves one exact RFC1918 IPv4 address;
// its self-signed P-256 leaf names that address as its only subject alternative
// name, and the pairing link carries the leaf's SHA-256 as the phone's pin. The
// Mac app asks with `--host` for every Hub; for a history-only one that form
// chooses the address and ends here too.

/// One `lan-tls --listen-ip` request.
#[cfg(unix)]
#[derive(Debug, Clone, Copy)]
struct HistoryLanRequest {
    ip: std::net::Ipv4Addr,
    port: u16,
    /// Replace a configured identity (a new pin).
    renew: bool,
    /// Write the identity only; never edit (or lock) the configuration.
    identity_only: bool,
}

/// The two `lan-tls` forms: the Mac's `--host`, or a history-only Hub's
/// `--listen-ip` with its options, which mean nothing to the Mac form and are
/// refused there rather than ignored.
#[cfg(unix)]
#[derive(Debug)]
enum LanTlsForm<'a> {
    Host(&'a str),
    History(HistoryLanRequest),
}

#[cfg(unix)]
fn lan_tls_form(
    host: Option<&str>,
    listen_ip: Option<std::net::Ipv4Addr>,
    port: Option<u16>,
    renew: bool,
    identity_only: bool,
) -> Result<LanTlsForm<'_>, &'static str> {
    match (host, listen_ip) {
        (Some(host), None) if port.is_none() && !renew && !identity_only => Ok(LanTlsForm::Host(host)),
        (Some(_), None) => Err("--port, --renew and --identity-only go with --listen-ip"),
        (None, Some(ip)) => Ok(LanTlsForm::History(HistoryLanRequest {
            ip,
            port: port.unwrap_or(LAN_TLS_PORT),
            renew,
            identity_only,
        })),
        _ => Err("lan-tls needs exactly one of --host and --listen-ip"),
    }
}

#[cfg(all(unix, target_os = "linux"))]
fn unprivileged_port_start(contents: Result<String, std::io::Error>) -> u32 {
    contents.ok().and_then(|s| s.trim().parse::<u32>().ok())
        .filter(|port| *port <= 65536).unwrap_or(1024)
}

#[cfg(all(unix, target_os = "linux"))]
fn warn_privileged_history_port(port: u16) {
    let start = unprivileged_port_start(fs::read_to_string("/proc/sys/net/ipv4/ip_unprivileged_port_start"));
    if u32::from(port) < start {
        eprintln!("Warning: port {port} is privileged on this host; the packaged tesatlas service may not be able to bind it (unprivileged ports start at {start}).");
    }
}

/// What `lan-tls --listen-ip` reports. It names no secret: the pin is the public
/// leaf's digest and the private key stays in its file.
#[cfg(unix)]
#[derive(Debug, serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct HistoryLanTlsReport {
    /// `created`, `renewed` (a configured identity was replaced) or `existing`.
    status: &'static str,
    /// Whether this run published the configuration.
    config_updated: bool,
    bind: String,
    public_url: String,
    /// SHA-256 of the leaf certificate's DER, 64 lowercase hex: the pairing pin.
    tls_pin: String,
    certificate_path: String,
    private_key_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    certificate_expires_at_ms: Option<i64>,
}

/// The certificate parameters for `ip`: the address as subject and its only (IP)
/// subject alternative name, a server-authentication leaf that is not a CA, valid
/// from `now` for 397 days.
#[cfg(unix)]
fn history_lan_certificate_params(
    ip: std::net::Ipv4Addr,
    now: SystemTime,
) -> Result<rcgen::CertificateParams, Box<dyn std::error::Error>> {
    let mut params = rcgen::CertificateParams::default();
    params.subject_alt_names = vec![rcgen::SanType::IpAddress(std::net::IpAddr::V4(ip))];
    let mut name = rcgen::DistinguishedName::new();
    name.push(rcgen::DnType::CommonName, ip.to_string());
    params.distinguished_name = name;
    params.is_ca = rcgen::IsCa::ExplicitNoCa;
    params.key_usages = vec![rcgen::KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
    let not_before = time::OffsetDateTime::from(now);
    params.not_before = not_before;
    params.not_after = not_before + time::Duration::days(LAN_TLS_VALIDITY_DAYS);
    Ok(params)
}

/// The pin of the configured leaf, read as `pair` and `serve` read it.
#[cfg(unix)]
fn configured_leaf_pin(
    tls: &tesatlas_hub::config::TlsListenerConfig,
) -> Result<String, Box<dyn std::error::Error>> {
    let pem = read_tls_identity_file(&tls.certificate_path, MAX_TLS_CERTIFICATE_CHAIN_BYTES, false)?;
    Ok(leaf_certificate_sha256_from_pem(&pem)?)
}

/// A private receipt ties one generated pair to its exact contents.
#[cfg(unix)]
#[derive(serde::Serialize, serde::Deserialize)]
struct HistoryLanReceipt {
    certificate_path: PathBuf,
    certificate_sha256: String,
    private_key_path: PathBuf,
    private_key_sha256: String,
}

#[cfg(unix)]
fn history_receipt_path(directory: &Path, certificate: &Path, key: &Path) -> Option<PathBuf> {
    let name = certificate.file_name()?.to_str()?;
    let id = name.strip_prefix(LAN_TLS_FILE_PREFIX)?.strip_suffix(LAN_TLS_CERTIFICATE_SUFFIX)?;
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {
        return None;
    }
    let [expected_cert, expected_key, _] = lan_tls_run_paths(directory, id);
    if certificate != expected_cert || key != expected_key {
        return None;
    }
    Some(directory.join(format!("{LAN_TLS_FILE_PREFIX}{id}.receipt.json")))
}

#[cfg(unix)]
fn retire_history_identity(directory: &Path, previous: &[PathBuf]) {
    if previous.len() != 2 { return; }
    let Some(receipt_path) = history_receipt_path(directory, &previous[0], &previous[1]) else { return; };
    let Ok(metadata) = fs::symlink_metadata(&receipt_path) else { return; };
    if !metadata.file_type().is_file() || metadata.len() > 8192 { return; }
    let Ok(bytes) = fs::read(&receipt_path) else { return; };
    let Ok(receipt) = serde_json::from_slice::<HistoryLanReceipt>(&bytes) else { return; };
    if receipt.certificate_path != previous[0] || receipt.private_key_path != previous[1] { return; }
    let mut removed = true;
    for (path, expected) in [(&previous[0], &receipt.certificate_sha256), (&previous[1], &receipt.private_key_sha256)] {
        let matches = fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
            && fs::read(path).is_ok_and(|bytes| hex::encode(Sha256::digest(&bytes)) == *expected);
        if !matches || fs::remove_file(path).is_err() { removed = false; }
    }
    if removed { let _ = fs::remove_file(receipt_path); }
    let _ = sync_directory(directory);
}

#[cfg(unix)]
fn utf8_path(path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| "the Hub data folder path must be UTF-8".into())
}

/// `lan-tls --listen-ip <ip> [--port N] [--renew] [--identity-only]` for a
/// history-only Hub.
///
/// Without `--identity-only` it is the same recoverable transaction as the Mac's
/// `setup_lan_tls`, under the configuration writer lock: a pending marker, the
/// key and certificate written (`O_EXCL`, 0600, in the owner-only `tls/` folder)
/// and synced, then `bind = "<ip>:<port>"` and `[tls]` published only when the
/// file still holds the bytes that were read and the new configuration loads (the
/// listener rules of [`HubConfig::validate`]) with an identity that `serve`
/// admits and that names the address. A rerun for the same address and port
/// answers `existing` and writes nothing, so a restart keeps the pin. A different
/// address or port needs `--renew`; a renewal retires the previous run's files
/// once the new configuration is durable.
///
/// With `--identity-only` the configuration is read but never locked or written
/// (a packaged install's configuration folder belongs to root, while the
/// identity must belong to the Hub user): the files are written and checked the
/// same way and the report gives the values to put in the configuration.
#[cfg(unix)]
fn setup_history_lan_tls(
    config_path: &Path,
    request: HistoryLanRequest,
    now: SystemTime,
) -> Result<HistoryLanTlsReport, Box<dyn std::error::Error>> {
    setup_history_lan_tls_observed(config_path, request, now, &mut || {}, LAN_TLS_LOCK_WAIT)
}

/// `setup_history_lan_tls` with the test seams of `setup_lan_tls_observed`.
#[cfg(unix)]
fn setup_history_lan_tls_observed(
    config_path: &Path,
    request: HistoryLanRequest,
    now: SystemTime,
    before_replace: &mut dyn FnMut(),
    lock_wait: Duration,
) -> Result<HistoryLanTlsReport, Box<dyn std::error::Error>> {
    use std::os::unix::fs::OpenOptionsExt as _;
    use tesatlas_hub::{
        config::{ConfigError, TlsListenerConfig, history_lan_public_url},
        platform::start_preflight::history_lan_certificate_names,
    };

    if !request.ip.is_private() {
        return Err(ConfigError::HistoryListenerNotPrivate.into());
    }
    if request.port == 0 {
        return Err("--port must not be zero".into());
    }
    // Held to the end of this function, every return included.
    let _writer = if request.identity_only {
        None
    } else {
        Some(lock_config_writer(config_path, lock_wait)?)
    };
    let admitted = read_admitted_config(config_path)?;
    let (config, _) = HubConfig::from_exact_bytes(&admitted.bytes)?;
    if !config.is_history_only() {
        return Err(
            "lan-tls --listen-ip is for a history-only Hub ([import_source] mode = \"history-only\"); a Mac Hub uses --host"
                .into(),
        );
    }
    let bind = std::net::SocketAddr::from((request.ip, request.port));
    let public_url = history_lan_public_url(request.ip, request.port);
    let directory = config.data_dir.join(LAN_TLS_DIRECTORY);
    if let Some(tls) = &config.tls
        && !request.renew
    {
        if config.bind != bind || tls.public_url != public_url {
            return Err(format!(
                "this Hub already has a TLS identity for {}; pass --renew to replace it, then pair every phone again",
                tls.public_url
            )
            .into());
        }
        server::validate_tls_identity(tls)?;
        history_lan_certificate_names(tls, request.ip)?;
        if !request.identity_only {
            // Housekeeping only, as in `setup_lan_tls`: settles pending markers.
            let _ = recover_lan_tls_runs(
                &directory,
                &[tls.certificate_path.as_path(), tls.private_key_path.as_path()],
            );
        }
        return Ok(HistoryLanTlsReport {
            status: "existing",
            config_updated: false,
            bind: bind.to_string(),
            public_url,
            tls_pin: configured_leaf_pin(tls)?,
            certificate_path: utf8_path(&tls.certificate_path)?,
            private_key_path: utf8_path(&tls.private_key_path)?,
            certificate_expires_at_ms: None,
        });
    }
    let previous: Vec<PathBuf> = config
        .tls
        .iter()
        .flat_map(|tls| [tls.certificate_path.clone(), tls.private_key_path.clone()])
        .collect();

    if prepare_lan_tls_directory(&directory)? {
        sync_directory(&config.data_dir)?;
    }
    if !request.identity_only {
        let referenced: Vec<&Path> = previous.iter().map(PathBuf::as_path).collect();
        recover_lan_tls_runs(&directory, &referenced)?;
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    let [certificate_path, private_key_path, marker_path] = lan_tls_run_paths(&directory, &id);
    let receipt_path = history_receipt_path(&directory, &certificate_path, &private_key_path).expect("generated paths");
    let certificate_text = utf8_path(&certificate_path)?;
    let private_key_text = utf8_path(&private_key_path)?;

    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)?;
    let params = history_lan_certificate_params(request.ip, now)?;
    let expires_at_ms = params.not_after.unix_timestamp().checked_mul(1_000);
    let certificate = params.self_signed(&key)?;
    let private_key_pem = zeroize::Zeroizing::new(key.serialize_pem());
    let tls_pin = hex::encode(Sha256::digest(certificate.der()));
    let identity = TlsListenerConfig {
        certificate_path: certificate_path.clone(),
        private_key_path: private_key_path.clone(),
        public_url: public_url.clone(),
    };

    let folder = config_path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let staged = folder.join(format!(".config.{}.tmp", uuid::Uuid::new_v4()));
    let mut created: Vec<PathBuf> = Vec::with_capacity(4);
    let prepared = (|| -> Result<(), Box<dyn std::error::Error>> {
        if !request.identity_only {
            // The marker claims the run before any identity file exists.
            write_new_private_file(&marker_path, b"", &mut created)?;
            sync_directory(&directory)?;
        }
        write_new_private_file(&private_key_path, private_key_pem.as_bytes(), &mut created)?;
        write_new_private_file(&certificate_path, certificate.pem().as_bytes(), &mut created)?;
        let receipt = HistoryLanReceipt {
            certificate_path: certificate_path.clone(),
            certificate_sha256: hex::encode(Sha256::digest(certificate.pem().as_bytes())),
            private_key_path: private_key_path.clone(),
            private_key_sha256: hex::encode(Sha256::digest(private_key_pem.as_bytes())),
        };
        write_new_private_file(&receipt_path, &serde_json::to_vec(&receipt)?, &mut created)?;
        sync_directory(&directory)?;
        server::validate_tls_identity(&identity)?;
        history_lan_certificate_names(&identity, request.ip)?;
        if request.identity_only {
            return Ok(());
        }
        let mut table: toml::Table = std::str::from_utf8(&admitted.bytes)?.parse()?;
        table.insert("bind".to_owned(), toml::Value::String(bind.to_string()));
        let mut tls = toml::Table::new();
        tls.insert("certificate_path".to_owned(), toml::Value::String(certificate_text.clone()));
        tls.insert("private_key_path".to_owned(), toml::Value::String(private_key_text.clone()));
        tls.insert("public_url".to_owned(), toml::Value::String(public_url.clone()));
        table.insert("tls".to_owned(), toml::Value::Table(tls));
        let updated = toml::to_string(&table)?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&staged)?;
        created.push(staged.clone());
        file.write_all(updated.as_bytes())?;
        file.sync_all()?;
        // The listener rules: one RFC1918 address, TLS, the canonical URL.
        let staged_config = HubConfig::load(&staged)?;
        if staged_config.bind != bind || staged_config.tls.as_ref().map(|tls| &tls.public_url) != Some(&public_url) {
            return Err("the new configuration does not name the requested listener".into());
        }
        // Another writer's change is never lost: the file must still be the one
        // read, with the same bytes, immediately before it is replaced.
        before_replace();
        let current = read_admitted_config(config_path)?;
        if current.device != admitted.device
            || current.inode != admitted.inode
            || current.bytes != admitted.bytes
        {
            return Err(
                "the Hub configuration changed while the LAN identity was prepared; nothing was changed, try again"
                    .into(),
            );
        }
        fs::rename(&staged, config_path)?;
        Ok(())
    })();
    if let Err(error) = prepared {
        for path in created.iter().rev() {
            let _ = fs::remove_file(path);
        }
        let _ = sync_directory(&directory);
        return Err(error);
    }
    let renewed = request.renew && !previous.is_empty();
    if !request.identity_only {
        sync_directory(folder).map_err(|_| {
            "the new Hub configuration could not be confirmed on disk; check the disk, then try again"
        })?;
        if fs::remove_file(&marker_path).is_ok() {
            let _ = sync_directory(&directory);
        }
        retire_history_identity(&directory, &previous);
    }
    Ok(HistoryLanTlsReport {
        status: if renewed { "renewed" } else { "created" },
        config_updated: !request.identity_only,
        bind: bind.to_string(),
        public_url,
        tls_pin,
        certificate_path: certificate_text,
        private_key_path: private_key_text,
        certificate_expires_at_ms: expires_at_ms,
    })
}

/// The IPv4 addresses a phone may reach `host` (this computer's own `.local` name)
/// on, best first: the ones the name resolves to, with the address of the default
/// route in front when it is one of them. That address alone when the name does
/// not resolve.
#[cfg(unix)]
fn private_lan_candidates(host: &str) -> Vec<std::net::Ipv4Addr> {
    use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs as _, UdpSocket};
    let mut addresses: Vec<Ipv4Addr> = (host, LAN_TLS_PORT)
        .to_socket_addrs()
        .map(|found| {
            found
                .filter_map(|address| match address {
                    SocketAddr::V4(address) => Some(*address.ip()),
                    SocketAddr::V6(_) => None,
                })
                .collect()
        })
        .unwrap_or_default();
    // Connecting a datagram socket sends nothing: it only asks the system which
    // address it would use towards a documentation address.
    let outbound = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|socket| {
        socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9))?;
        socket.local_addr()
    });
    if let Ok(SocketAddr::V4(outbound)) = outbound {
        match addresses.iter().position(|address| address == outbound.ip()) {
            Some(position) => addresses.swap(0, position),
            None => addresses.push(*outbound.ip()),
        }
    }
    addresses
}

/// Whether this computer holds `ip` now: only then can a socket be bound to it.
#[cfg(unix)]
fn address_is_local(ip: std::net::Ipv4Addr) -> bool {
    std::net::TcpListener::bind((ip, 0)).is_ok()
}

/// `lan-tls --host <name>.local` for a history-only Hub, which may bind one private
/// address and no wildcard: the address it already serves while this computer still
/// holds it, else the first private one of `candidates`. A configured address that
/// is gone (the network gave another one) is replaced with a new identity, since no
/// phone can reach the old one; every phone then pairs again. The report is the
/// Mac form's, so its caller restarts the service on `created` as for any Hub.
#[cfg(unix)]
fn setup_history_lan_tls_for_host(
    config_path: &Path,
    config: &HubConfig,
    candidates: &[std::net::Ipv4Addr],
    is_local: impl Fn(std::net::Ipv4Addr) -> bool,
    now: SystemTime,
) -> Result<LanTlsReport, Box<dyn std::error::Error>> {
    let configured = match config.bind.ip() {
        std::net::IpAddr::V4(ip) if config.tls.is_some() && ip.is_private() => Some(ip),
        _ => None,
    };
    let ip = configured
        .into_iter()
        .chain(candidates.iter().copied())
        .find(|ip| ip.is_private() && is_local(*ip))
        .ok_or(
            "this computer has no private network address (10.x, 172.16 to 172.31 or 192.168.x) that a phone \
             could reach; connect it to your network, then try again",
        )?;
    let request = HistoryLanRequest {
        ip,
        port: if configured.is_some() { config.bind.port() } else { LAN_TLS_PORT },
        renew: configured.is_some_and(|configured| configured != ip),
        identity_only: false,
    };
    let report = setup_history_lan_tls(config_path, request, now)?;
    Ok(LanTlsReport {
        status: if report.status == "existing" { "existing" } else { "created" },
        public_url: report.public_url,
        bind: report.bind,
        certificate_expires_at_ms: report.certificate_expires_at_ms,
    })
}

#[cfg(all(test, unix))]
mod history_lan_tests {
    include!("history_lan_tests.rs");
}
