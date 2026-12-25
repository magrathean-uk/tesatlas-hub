// SPDX-License-Identifier: AGPL-3.0-only

//! Start's `preflight`: would the service start, and would it collect. The
//! check reads the data folder and the catalogue only, so it is compiled on
//! every Unix platform; the parts that are the macOS serve admission's own
//! rules stay behind `cfg(target_os = "macos")` (M08-T25-LINUX).

use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::Path,
};

mod leftover_keyring;

/// Admit an explicit history-only installation without opening provider keys,
/// resuming a window or touching collector settings. An empty installation may
/// start on loopback so that onboarding can import its first vehicle.
///
/// A store that collected always-on (the owner's daily hand-back) is admitted
/// with the Hub's own login, its keyring and its closed window files left in
/// place. Any other store is admitted only when its catalogue proves both
/// credential slots empty, whether or not a keyring is there; a keyring, as
/// sign-out leaves it, must read, and closed window files stay. An open window
/// or a held grant is refused in every store.
///
/// Outside macOS the stored and the supported schema versions are reported too
/// (see [`schema_versions`]): in the text of a refusal, and on standard error
/// when the start is admitted, because the count is the whole answer here.
pub fn preflight_history_only(config: &crate::config::HubConfig) -> io::Result<usize> {
    let checked = history_only_checks(config);
    #[cfg(target_os = "macos")]
    {
        checked
    }
    #[cfg(not(target_os = "macos"))]
    {
        let schema = schema_versions(stored_schema_version(&config.data_dir));
        match checked {
            Ok(published) => {
                eprintln!("{schema}");
                Ok(published)
            }
            Err(error) => Err(io::Error::new(
                error.kind(),
                RefusedWithSchema { refusal: Box::new(error), schema },
            )),
        }
    }
}

/// What a history-only `serve` checks before it opens its store: the preflight,
/// then the general catalogue check, which records the set-up marker of an
/// intact catalogue that publishes a vehicle. `restore-data` brings no marker,
/// and without one a later loss of the catalogue would start a new, empty Hub.
pub fn admit_history_only_serve(
    config: &crate::config::HubConfig,
    admission: &crate::hub_user_process::AdmittedUserHub,
) -> io::Result<usize> {
    let published = preflight_history_only(config)?;
    if published > 0 {
        crate::storage::setup_marker::check_catalogue_holding_lifetime_lock(&config.data_dir, admission)
            .map_err(io::Error::other)?;
    }
    Ok(published)
}

/// The stored and the supported schema version as the Debian package's
/// `postinst` reads them, to tell an upgrade that changes the data from one
/// that does not. `stored` is `0` while there is no catalogue and `unknown`
/// when it cannot be read. The script matches this text at the end of a line:
/// change both together.
#[cfg(not(target_os = "macos"))]
fn schema_versions(stored: Option<i32>) -> String {
    let stored = stored.map_or_else(|| "unknown".to_owned(), |version| version.to_string());
    format!("schema stored={stored} supported={}", crate::db::SCHEMA_VERSION)
}

/// The catalogue's schema version, whatever it is: read without the version
/// range, the credentials or the folders that the checks above refuse on.
#[cfg(not(target_os = "macos"))]
fn stored_schema_version(data_dir: &Path) -> Option<i32> {
    let catalogue = data_dir.join("hub.sqlite");
    match fs::symlink_metadata(&catalogue) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Some(0),
        Ok(metadata) if metadata.file_type().is_file() => {}
        _ => return None,
    }
    let connection = rusqlite::Connection::open_with_flags(
        &catalogue,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    let pragma = |sql: &str| connection.query_row(sql, [], |row| row.get::<_, i32>(0)).ok();
    let version = pragma("PRAGMA user_version")?;
    match pragma("PRAGMA application_id")? {
        crate::db::APPLICATION_ID => Some(version),
        // A file SQLite created and nothing wrote to yet.
        0 if version == 0 => Some(0),
        _ => None,
    }
}

/// A refusal with the schema versions after its own words. Its causes are the
/// refusal's, so the command prints nothing twice.
#[cfg(not(target_os = "macos"))]
#[derive(Debug)]
struct RefusedWithSchema<E: ?Sized> {
    schema: String,
    refusal: Box<E>,
}

#[cfg(not(target_os = "macos"))]
impl<E: std::error::Error + ?Sized> std::fmt::Display for RefusedWithSchema<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} ({})", self.refusal, self.schema)
    }
}

#[cfg(not(target_os = "macos"))]
impl<E: std::error::Error + ?Sized> std::error::Error for RefusedWithSchema<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.refusal.source()
    }
}

fn history_only_checks(config: &crate::config::HubConfig) -> io::Result<usize> {
    use crate::{
        auth::credential_envelope::CredentialSlot, collection::window::state::WindowStore,
        db::HubStore, runtime::operator::window_dir, storage::setup_marker,
    };

    let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
    if !config.is_history_only() {
        return Err(invalid("history-only Hub mode is not selected"));
    }
    config.validate().map_err(io::Error::other)?;
    let installation = setup_marker::read(&config.data_dir).map_err(io::Error::other)?;
    if let Some(tls) = &config.tls {
        crate::server::validate_tls_identity(tls)?;
        if let std::net::IpAddr::V4(ip) = config.bind.ip()
            && !ip.is_loopback()
        {
            // Config validation matched the LAN URL to the bind; the leaf
            // the phone pins must also name that address.
            history_lan_certificate_names(tls, ip)?;
        }
    }

    // The owner's daily hand-back (always-on by night, history-only by day, one
    // store): a store that has collected always-on keeps the Hub's own login,
    // its keyring and its closed window state across the history-only day, so
    // the next always-on start collects again with the same login. Such a
    // store carries the always-on era mark, which the service writes only once
    // the store holds a login. Every other store keeps the refusals below.
    let database = fs::symlink_metadata(config.database_path());
    // The start this check admits runs the migrations, so a store that an
    // interrupted upgrade left between two schemas passes and is finished.
    let store = if database.is_ok() {
        Some(HubStore::open_migration_candidate_read_only(&config.data_dir).map_err(io::Error::other)?)
    } else {
        None
    };
    let collected_always_on = match &store {
        Some(_) => store_collected_always_on(&config.database_path())?,
        None => false,
    };
    // Outside an always-on era the catalogue has to show that no login is
    // stored. A store older than the credential format cannot.
    let shows_logins = match &store {
        Some(store) if !collected_always_on => {
            store.credential_format_state().map_err(io::Error::other)?.is_some()
        }
        _ => false,
    };
    let window = WindowStore::new(&window_dir(&config.data_dir));
    let mut window_files = false;
    for path in [window.trust_path(), window.state_path(), window.ledger_path()] {
        match fs::symlink_metadata(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
            Ok(_) => window_files = true,
        }
    }
    if window_files && !collected_always_on && !shows_logins {
        return Err(invalid("history-only Hub cannot hold collection permission"));
    }
    if window_files || collected_always_on {
        window_permits_no_collection(&window).map_err(|error| {
            if collected_always_on || error.kind() != io::ErrorKind::InvalidData {
                error
            } else {
                invalid(leftover_keyring::WINDOW_OPEN)
            }
        })?;
    }
    let keyring = config.data_dir.join("secrets").join(crate::auth::credential_keys::KEYRING_NAME);
    // Sign-out keeps the keyring. Outside an always-on era it is admitted
    // below, once it reads and the catalogue shows that no login is stored.
    let leftover_keyring = match fs::symlink_metadata(keyring) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(error),
        Ok(_) => !collected_always_on,
    };
    if leftover_keyring && store.is_none() {
        return Err(invalid(leftover_keyring::NO_CATALOGUE));
    }
    let store = match (database, store) {
        (_, Some(store)) => store,
        (Err(error), None) if error.kind() == io::ErrorKind::NotFound && installation.is_none() => return Ok(0),
        (Err(error), None) if error.kind() == io::ErrorKind::NotFound => {
            return Err(io::Error::new(error.kind(), setup_marker::SetupMarkerError::CatalogueMissing));
        }
        (Err(error), None) => return Err(error),
        (Ok(_), None) => unreachable!("a present catalogue is opened above"),
    };
    if let Some(installation) = installation
        && store.installation_id().map_err(io::Error::other)? != installation
    {
        return Err(invalid("history-only Hub catalogue does not match its installation"));
    }
    if leftover_keyring {
        leftover_keyring::require_readable_keyring(&config.data_dir)?;
    } else if !collected_always_on {
        for slot in [CredentialSlot::OwnerApi, CredentialSlot::FleetApi] {
            if store.credential_pair_presence(slot).map_err(io::Error::other)?.is_some() {
                return Err(invalid(leftover_keyring::PAIR_WITHOUT_KEYRING));
            }
        }
    }
    // A blocked or unconverted slot of an older format leaves no pair to find,
    // so this is asked also when the keyring was moved away.
    if leftover_keyring || shows_logins {
        leftover_keyring::require_no_login(&store)?;
    }
    store.published_vehicles().map(|vehicles| vehicles.len()).map_err(io::Error::other)
}

/// Whether the catalogue at `database` has collected always-on: it carries the
/// always-on era mark ([`crate::db::always_on_era_start`]), kept after every
/// hand-back. Read-only; the mark is never written here.
fn store_collected_always_on(database: &Path) -> io::Result<bool> {
    let connection = rusqlite::Connection::open_with_flags(
        database,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(io::Error::other)?;
    crate::db::always_on_era_start(&connection)
        .map(|start| start.is_some())
        .map_err(io::Error::other)
}

/// Largest window state file the history-only start reads.
const WINDOW_STATE_MAX_BYTES: u64 = 1 << 20;

/// A store that collected always-on may keep its window files across a
/// history-only day, but never a window that permits collection: the state
/// file, when present, must be a regular, readable `window-state/1` file of a
/// Closed window with no grant and no drive grace.
fn window_permits_no_collection(window: &crate::collection::window::state::WindowStore) -> io::Result<()> {
    use crate::collection::window::state::{Phase, STATE_FORMAT, WindowState};
    let refused = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "history-only Hub cannot start while a collection window is open or holds a grant",
        )
    };
    let path = window.state_path();
    let metadata = match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
        Ok(metadata) => metadata,
    };
    if !metadata.file_type().is_file() || metadata.len() > WINDOW_STATE_MAX_BYTES {
        return Err(refused());
    }
    let state: WindowState = serde_json::from_slice(&fs::read(&path)?).map_err(|_| refused())?;
    if state.format != STATE_FORMAT
        || state.phase != Phase::Closed
        || state.grant.is_some()
        || state.drive_grace_until.is_some()
    {
        return Err(refused());
    }
    Ok(())
}

/// The leaf certificate of a history-only Hub's private LAN listener must carry
/// an IP subject alternative name equal to the bind address: the phone pins the
/// leaf and then evaluates it for that address, so a leaf for another address
/// (the LAN address changed, or a hand-made identity) is refused before the
/// listener opens rather than failing on every phone.
pub fn history_lan_certificate_names(
    tls: &crate::config::TlsListenerConfig,
    ip: std::net::Ipv4Addr,
) -> io::Result<()> {
    use rustls::pki_types::{CertificateDer, ServerName, pem::PemObject};

    let refused = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "history-only Hub LAN certificate does not name {ip}; run lan-tls --listen-ip {ip} --renew, then pair again"
            ),
        )
    };
    let pem = crate::server::read_tls_identity_file(
        &tls.certificate_path,
        crate::server::MAX_TLS_CERTIFICATE_CHAIN_BYTES,
        false,
    )?;
    let leaf = CertificateDer::pem_slice_iter(&pem)
        .next()
        .transpose()
        .map_err(|_| refused())?
        .ok_or_else(refused)?;
    let parsed = rustls::server::ParsedCertificate::try_from(&leaf).map_err(|_| refused())?;
    rustls::client::verify_server_name(&parsed, &ServerName::IpAddress(std::net::IpAddr::V4(ip).into()))
        .map_err(|_| refused())
}

/// The command-line `preflight` (not `--history-only`), whole: the check the Mac
/// app's Start runs before it starts the service, with a 30-second limit; the
/// app's diagnostics report shows it, and the imported-history sign-in requires
/// its `awaiting_sign_in` answer. The answer is the JSON line `preflight` prints;
/// a refusal is the error it reports.
///
/// It answers one question: would the service start, and would it collect
/// (M08-T25). It reads what the production start reads before its listener
/// opens, read-only and bounded by the number of cars and by what interrupted
/// work left behind, never by the history or the packs: the set-up marker, the
/// catalogue through the read-only reader that admits every supported older
/// schema (`HubStore::open_migration_candidate_read_only`; SQLite's own
/// consistent read; no immutable snapshot, so no hash of the whole file), `readiness_check`,
/// the clock, the configured cars, the start's own
/// pack staging and import spool folders, and the selected pair's credential
/// rows, decided as the `doctor` decides
/// ([`crate::diagnostics::selected_credential_decision`]). No `PRAGMA
/// quick_check` runs and no pack is opened. Damage that only those find is the
/// `doctor`'s, the app's diagnostics report's (it runs `doctor`), backup's,
/// restore's and repair's to report.
///
/// Platforms. Everything above is the same reads on every Unix platform. The
/// idle answer and the `awaiting_sign_in` answer are the macOS production serve
/// admission's two rules (`preflight_hub_for_serve` in the LaunchAgent module);
/// a serve on another platform applies neither, so there `preflight` leaves
/// both out, never answers `idle` or `awaiting_sign_in`, and checks every Hub
/// as a configured one, as the verb did before M08-T25. The unfinished Fleet
/// set-up states (`awaiting_sign_in`, `awaiting_vehicles`,
/// `awaiting_activation`, M09-T19 ruling 3) are that admission's third rule,
/// decided on the same bounded read, and are macOS-only in the same way.
///
/// Outside macOS both the answer (`storedSchemaVersion`, `null` when it cannot
/// be read, and `supportedSchemaVersion`) and the text of a refusal carry the
/// schema versions, for the Debian package's `postinst`.
pub fn start_preflight(config: &crate::config::HubConfig) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let checked = start_checks(config);
    #[cfg(target_os = "macos")]
    {
        checked
    }
    #[cfg(not(target_os = "macos"))]
    {
        let stored = stored_schema_version(&config.data_dir);
        match checked {
            Ok(answer) => Ok(answer_with_schema(answer, stored)),
            Err(refusal) => Err(Box::new(RefusedWithSchema { refusal, schema: schema_versions(stored) })),
        }
    }
}

/// The two keys stay next to each other and in this order when printed, which
/// the package's `postinst` relies on.
#[cfg(not(target_os = "macos"))]
fn answer_with_schema(mut answer: serde_json::Value, stored: Option<i32>) -> serde_json::Value {
    answer["storedSchemaVersion"] = serde_json::json!(stored);
    answer["supportedSchemaVersion"] = serde_json::json!(crate::db::SCHEMA_VERSION);
    answer
}

fn start_checks(config: &crate::config::HubConfig) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    // A Hub that was set up and lost its catalogue is refused, never idle and
    // never new (M02-T21, DEC-116).
    crate::storage::setup_marker::check_catalogue(&config.data_dir)?;
    // A Hub that was never configured starts idle (M02-T21, DEC-115): the
    // store is neither opened nor created here, and the serve admission
    // applies the same rule. Anything else is checked below.
    #[cfg(target_os = "macos")]
    if super::macos_launch_agent::hub_is_never_configured(config)? {
        return Ok(serde_json::json!({
            "status": "ready",
            "state": "idle",
            "version": crate::BUILD_VERSION,
            "provider": config.collector.provider,
            "collectorEnabled": false,
        }));
    }
    // A configured Hub without the Hub's own login starts for the owner's
    // sign-in, the serve admission's same rule (M09-T16, B2). The clock is read
    // where the whole-store check read it, with the same refusal.
    #[cfg(target_os = "macos")]
    if super::macos_launch_agent::awaits_owner_sign_in(config, || preflight_clock_ms().map(drop))? {
        start_folders_usable(&config.data_dir)?;
        return Ok(serde_json::json!({
            "status": "ready",
            "state": "awaiting_sign_in",
            "version": crate::BUILD_VERSION,
            "provider": config.collector.provider,
            "collectorEnabled": false,
        }));
    }
    // An unfinished Fleet set-up starts for the owner's next step, the serve
    // admission's same rule on the same bounded read (M09-T19 ruling 3,
    // M08-T22). The clock is read once that state is found, with the full
    // check's refusal; a Fleet Hub that is not waiting reads it below.
    #[cfg(target_os = "macos")]
    if let Some(pending) = super::macos_launch_agent::awaits_fleet_setup(
        config,
        super::macos_launch_agent::AdmissionStoreCheck::Bounded,
    )? {
        preflight_clock_ms()?;
        start_folders_usable(&config.data_dir)?;
        return Ok(serde_json::json!({
            "status": "ready",
            "state": pending.state(),
            "version": crate::BUILD_VERSION,
            "provider": config.collector.provider,
            "collectorEnabled": false,
        }));
    }
    // The catalogue file as the immutable snapshot's open first inspected it,
    // with its refusals: present, and a regular file.
    let catalogue = config.data_dir.join("hub.sqlite");
    let metadata = fs::symlink_metadata(&catalogue).map_err(crate::db::StoreError::InspectCatalogue)?;
    if !metadata.file_type().is_file() {
        return Err(crate::db::StoreError::InvalidCataloguePath.into());
    }
    let store = crate::db::HubStore::open_migration_candidate_read_only(&config.data_dir)?;
    store.readiness_check()?;
    let now_ms = preflight_clock_ms()?;
    if store.configured_tesla_vehicles()?.is_empty() {
        return Err("at least one configured vehicle is required".into());
    }
    start_folders_usable(&config.data_dir)?;
    let status = crate::auth::credential_sign_in::credential_status(&store, &config.data_dir, now_ms)?;
    if !crate::diagnostics::selected_credential_decision(&store, config, &status, now_ms)?.selected_admitted {
        return Err(crate::auth::credential_sign_in::diagnostic_admission_error(&status, config.collector.provider == crate::config::CollectorProvider::Fleet).into());
    }
    Ok(serde_json::json!({
        "status": "ready",
        "version": crate::BUILD_VERSION,
        "provider": config.collector.provider,
    }))
}

/// The service's start reads two of its own folders before its listener opens
/// and stops on what it finds there (`HubStore::initialize`,
/// `src/storage/db/store_opening.rs`): the pack staging folder it sweeps
/// (`cleanup_stale_pack_staging`) and the import spool it recovers
/// (`recover_stale_import_projection_state_spools`). Read-only, this refuses
/// what would stop that start: a staging folder that cannot be inspected or is
/// not the Hub's own private folder (a folder of the Hub's own that is not
/// private the start makes private, so it passes here), and an import spool
/// that cannot be inspected or listed or is not private. Where the old
/// `preflight` refused the same folder (its catalogue inventory listed the
/// staging folder), the refusal keeps its words. The leftovers inside either
/// folder are not read: deciding which of them the start would remove needs its
/// own rules (M08-T25 notes).
fn start_folders_usable(data_dir: &Path) -> Result<(), crate::db::StoreError> {
    use crate::db::StoreError;
    let own_uid = rustix::process::geteuid().as_raw();
    // Startup checks the root even when the staging directory is absent.
    // A missing root is created by startup, never by this read-only check.
    let packs = data_dir.join("packs");
    match fs::symlink_metadata(&packs) {
        Ok(_) => crate::db::validate_private_store_directory(&packs)
            .map_err(|()| StoreError::UnsafePacksDir(packs.clone()))?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(source) => return Err(StoreError::InspectCatalogPack { path: packs, source }),
    }
    let staging = packs.join(".staging");
    // The old `preflight`'s words for a pack folder it could not inspect.
    let inspect = |source: io::Error| StoreError::InspectCatalogPack { path: data_dir.join("packs").join(".staging"), source };
    match fs::symlink_metadata(&staging) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(source) => return Err(inspect(source)),
        Ok(metadata) => {
            if metadata.file_type().is_symlink()
                || !metadata.is_dir()
                || metadata.uid() != own_uid
                || metadata.mode() & 0o022 != 0
            {
                fs::read_dir(&staging).map_err(inspect)?;
                return Err(StoreError::PackStartupRepair(crate::hub_pack::ProjectionPackError::UnsafeStaging(staging)));
            }
        }
    }
    // The import spool: the start's private folder for an interrupted import,
    // owned like the data folder, mode 0700 (`src/storage/db.rs`).
    let spool = data_dir.join("import-spool");
    let spool_metadata = match fs::symlink_metadata(&spool) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(StoreError::InspectImportSpool(error)),
        Ok(metadata) => metadata,
    };
    let root = fs::symlink_metadata(data_dir).map_err(StoreError::InspectImportSpool)?;
    if root.file_type().is_symlink() || !root.is_dir() {
        return Err(StoreError::UnsafeImportSpool(data_dir.to_path_buf()));
    }
    if spool_metadata.file_type().is_symlink()
        || !spool_metadata.is_dir()
        || spool_metadata.uid() != root.uid()
        || spool_metadata.gid() != root.gid()
        || spool_metadata.mode() & 0o777 != 0o700
    {
        return Err(StoreError::UnsafeImportSpool(spool));
    }
    match fs::read_dir(&spool) {
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied && own_uid != root.uid() => Ok(()),
        Err(error) => Err(StoreError::InspectImportSpool(error)),
        Ok(_) => Ok(()),
    }
}

/// The clock the whole-store check read before M08-T25 (the retired-lineage
/// clock of `verify_referenced_packs`), with its refusals: a clock before 1970
/// or past the millisecond range refuses Start with the words it had.
pub(crate) fn preflight_clock_ms() -> Result<i64, crate::db::StoreError> {
    let elapsed = preflight_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(crate::db::StoreError::RetiredLineageClock)?;
    i64::try_from(elapsed.as_millis()).map_err(|_| crate::db::StoreError::RetiredLineageClockOverflow)
}

#[cfg(test)]
thread_local! {
    /// A clock a test sets for Start's `preflight` on this thread.
    pub(crate) static PREFLIGHT_CLOCK: std::cell::Cell<Option<std::time::SystemTime>> = const { std::cell::Cell::new(None) };
}

fn preflight_now() -> std::time::SystemTime {
    #[cfg(test)]
    if let Some(now) = PREFLIGHT_CLOCK.with(std::cell::Cell::get) {
        return now;
    }
    std::time::SystemTime::now()
}

#[cfg(test)]
mod tests {
    use super::start_preflight;
    use crate::{config::HubConfig, db::HubStore};
    use std::path::Path;

    fn never_configured(data_dir: &Path) -> HubConfig {
        HubConfig {
            data_dir: data_dir.to_owned(),
            bind: "127.0.0.1:8080".parse().expect("loopback bind"),
            tls: None,
            collector: crate::config::CollectorConfig {
                interval_seconds: 0,
                ..Default::default()
            },
            geocoder: Default::default(),
            import_source: Default::default(),
            terrain: Default::default(),
            http: Default::default(),
            pairing: Default::default(),
            backup: Default::default(),
        history: Default::default(),
        }
    }

    #[test]
    fn preflight_checks_the_existing_pack_root_before_staging_exists() {
        use std::fs;
        use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
        let directory = crate::private_tempdir().expect("data directory");
        let data = directory.path();
        let packs = data.join("packs");
        super::start_folders_usable(data).expect("runtime can create missing packs");
        assert!(!packs.exists());
        fs::DirBuilder::new().mode(0o700).create(&packs).unwrap();
        super::start_folders_usable(data).expect("private packs");
        fs::set_permissions(&packs, fs::Permissions::from_mode(0o750)).unwrap();
        assert!(!packs.join(".staging").exists());
        assert!(
            matches!(super::start_folders_usable(data),Err(crate::db::StoreError::UnsafePacksDir(p)) if p==packs)
        );
        assert_eq!(
            fs::metadata(&packs).unwrap().permissions().mode() & 0o777,
            0o750
        );
        assert!(fs::read_dir(&packs).unwrap().next().is_none());
        assert!(
            matches!(HubStore::initialize(data),Err(crate::db::StoreError::UnsafePacksDir(p)) if p==packs)
        );
    }

    /// The owner's daily hand-back: a store that collected always-on keeps the
    /// Hub's own login, its keyring and its closed window files across a
    /// history-only start, which leaves them as they are; an open window, a
    /// drive grace or an unreadable window state is still refused, and a store
    /// that never collected always-on keeps every earlier refusal.
    #[test]
    fn history_only_start_admits_the_always_on_login_and_still_refuses_an_open_window() {
        use super::preflight_history_only;
        use crate::collection::window::state::{Phase, WindowState};
        use std::{fs, os::unix::fs::DirBuilderExt as _};

        let temporary = crate::private_tempdir().expect("temporary directory");
        let data = temporary.path().join("data");
        let store = HubStore::initialize(&data).expect("store");
        crate::auth::credential_sign_in::seed_owner_pair_for_test(&data, "access-0001", "refresh-0001", None)
            .expect("the Hub's own login");
        let config: HubConfig = toml::from_str(&format!(
            "data_dir = {data:?}\nbind = '127.0.0.1:18443'\n[collector.legacy_auth]\nenabled = false\n\
             [import_source]\nmode = 'history-only'\n"
        ))
        .expect("history-only config");
        assert!(config.is_history_only());
        let refused = || preflight_history_only(&config).expect_err("refused").to_string();

        // No always-on era: every earlier refusal holds.
        assert!(refused().contains("provider credential keyring"), "{}", refused());
        let window = crate::runtime::operator::window_dir(&data);
        fs::DirBuilder::new().mode(0o700).create(&window).expect("window directory");
        fs::write(window.join("trust.json"), b"synthetic retained trust").expect("trust");
        assert!(refused().contains("while a login is stored"), "{}", refused());

        // The store collected always-on: its login, keyring and closed window
        // files stay, untouched.
        let era = crate::db::begin_always_on_era(&store.open().expect("store"), 1_800_000_000_000).expect("era");
        assert!(era.is_some(), "the always-on era is recorded");
        fs::write(window.join("ledger.jsonl"), b"synthetic retained ledger\n").expect("ledger");
        let closed = serde_json::to_vec(&WindowState::closed()).expect("closed state");
        fs::write(window.join("state.json"), &closed).expect("state");
        let keyring = data.join("secrets").join(crate::auth::credential_keys::KEYRING_NAME);
        let kept = fs::read(&keyring).expect("keyring");
        let pairs = || -> Option<String> {
            store
                .open()
                .expect("store")
                .query_row(
                    "SELECT group_concat(quote(slot) || quote(generation) || quote(access_envelope) ||
                         quote(refresh_envelope) || quote(next_refresh_at) || quote(written_at_ms), ';')
                       FROM credential_pairs",
                    [],
                    |row| row.get(0),
                )
                .expect("credential pairs")
        };
        let before = pairs();
        assert!(before.is_some(), "the login is stored");
        assert_eq!(preflight_history_only(&config).expect("the always-on store starts history-only"), 0);
        assert_eq!(fs::read(&keyring).expect("keyring"), kept, "the keyring is untouched");
        assert_eq!(pairs(), before, "the login is untouched");

        // A window that permits collection is still refused.
        let mut open = WindowState::closed();
        open.phase = Phase::Open;
        let mut grace = WindowState::closed();
        grace.drive_grace_until = Some(1_800_000_600);
        for state in [
            serde_json::to_vec(&open).expect("open"),
            serde_json::to_vec(&grace).expect("grace"),
            b"not a window state".to_vec(),
        ] {
            fs::write(window.join("state.json"), state).expect("state");
            assert!(refused().contains("collection window is open"), "{}", refused());
        }
        fs::remove_file(window.join("state.json")).expect("no state");
        fs::DirBuilder::new().mode(0o700).create(window.join("state.json")).expect("a folder in its place");
        assert!(refused().contains("collection window is open"), "{}", refused());
        fs::remove_dir(window.join("state.json")).expect("no state");
        assert_eq!(preflight_history_only(&config).expect("no state file"), 0);
    }

    /// A never-configured Hub, before and after its empty store exists: idle
    /// on macOS; on any other platform the idle rule is left out and the Hub
    /// is checked as a configured one, so it is refused, never called idle.
    #[test]
    fn start_preflight_claims_idle_only_where_the_serve_admits_it() {
        let temporary = crate::private_tempdir().expect("temporary directory");
        let data = temporary.path().join("data");
        let config = never_configured(&data);
        let before = start_preflight(&config);
        drop(HubStore::initialize(&data).expect("the empty store serve creates"));
        let after = start_preflight(&config);
        if cfg!(target_os = "macos") {
            for answer in [before, after] {
                assert_eq!(answer.expect("idle")["state"], "idle");
            }
        } else {
            let supported = crate::db::SCHEMA_VERSION;
            let missing = crate::db::StoreError::InspectCatalogue(std::io::ErrorKind::NotFound.into()).to_string();
            let before = before.expect_err("no catalogue to check").to_string();
            assert!(
                before.starts_with(missing.split(':').next().expect("words"))
                    && before.ends_with(&format!(" (schema stored=0 supported={supported})")),
                "missing catalogue must fail inspection: {before}"
            );
            assert_eq!(
                after.expect_err("no configured car").to_string(),
                format!("at least one configured vehicle is required (schema stored={supported} supported={supported})")
            );
        }
    }

    /// The Debian package decides from these versions whether an upgrade
    /// changes the data, so they are reported whatever else is refused: an
    /// older, a half-migrated and a newer catalogue, and one that is unreadable.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn start_preflight_reports_the_stored_and_supported_schema_with_every_refusal() {
        use super::{answer_with_schema, preflight_history_only, stored_schema_version};

        let temporary = crate::private_tempdir().expect("temporary directory");
        let data = temporary.path().join("data");
        let supported = crate::db::SCHEMA_VERSION;
        let store = HubStore::initialize(&data).expect("store");
        let collecting = never_configured(&data);
        let history: HubConfig = toml::from_str(&format!(
            "data_dir = {data:?}\nbind = '127.0.0.1:18443'\n[collector.legacy_auth]\nenabled = false\n\
             [import_source]\nmode = 'history-only'\n"
        ))
        .expect("history-only config");
        let stamp = |version: i32| {
            store.open().expect("store").pragma_update(None, "user_version", version).expect("stamp");
        };

        // Newer data goes last: a store at that version is not opened again.
        for stored in [84, 82, supported + 1] {
            stamp(stored);
            let ending = format!(" (schema stored={stored} supported={supported})");
            let refusal = start_preflight(&collecting).expect_err("no configured car").to_string();
            assert!(refusal.ends_with(&ending), "{refusal}");
            // History-only admits every schema its start migrates, a
            // half-migrated one included, and refuses only the newer one.
            match preflight_history_only(&history) {
                Ok(published) => {
                    assert_eq!(published, 0);
                    assert!(stored < supported, "{stored}");
                }
                Err(refusal) => {
                    assert!(refusal.to_string().ends_with(&ending), "{refusal}");
                    assert_eq!(stored, supported + 1, "{refusal}");
                }
            }
        }
        let printed = answer_with_schema(serde_json::json!({ "status": "ready", "version": "1" }), Some(84)).to_string();
        assert!(
            printed.contains(&format!("\"storedSchemaVersion\":84,\"supportedSchemaVersion\":{supported}")),
            "{printed}"
        );

        let unreadable = temporary.path().join("unreadable");
        std::fs::create_dir(&unreadable).expect("folder");
        std::fs::write(unreadable.join("hub.sqlite"), [b'x'; 4096]).expect("not a database");
        assert_eq!(stored_schema_version(&unreadable), None);
        // Never a number the package could take for unchanged data.
        let refusal = start_preflight(&never_configured(&unreadable)).expect_err("not a database").to_string();
        assert!(
            refusal.ends_with(&format!(" (schema stored=unknown supported={supported})")),
            "{refusal}"
        );
    }
}
