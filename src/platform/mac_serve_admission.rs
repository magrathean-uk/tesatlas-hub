// SPDX-License-Identifier: AGPL-3.0-only

//! The macOS serve admission: what `serve` and `preflight` decide on a Mac
//! before a listener opens, for a source run.

use std::{
    ffi::OsStr,
    fs,
    io,
    net::IpAddr,
    os::unix::fs::MetadataExt,
    path::Path,
};

#[path = "mac_serve_admission/fixture_clock.rs"]
mod fixture_clock;
pub use fixture_clock::fixture_summary_now_ms;

pub const DEVELOPMENT_SERVE_ENV: &str = "TESATLAS_HUB_DEVELOPMENT";
pub const DEVELOPMENT_SERVE_MODE_ENV: &str = "TESATLAS_HUB_DEVELOPMENT_MODE";

/// Validate the configured collection authority, including receiver-only
/// Fleet ingestion where no Tesla Fleet token is owned by Hub.
pub fn preflight_hub_for_config(config: &crate::config::HubConfig) -> io::Result<()> {
    if config.collector.interval_seconds == 0 && config.collector.fleet_telemetry.is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "production Hub requires an enabled collector path",
        ));
    }
    preflight_hub_for_provider(&config.data_dir, config.collector.provider)
}

use super::start_preflight::preflight_history_only;

/// Whether this Hub was never configured, so it starts idle (M02-T21, DEC-115).
///
/// Never configured means every collector path is off (no cadence, no Fleet
/// Telemetry, no source-database producer), the bind is loopback, and the data
/// folder has no Hub database, or one whose catalogue holds no configured car,
/// no published vehicle and no credential in either slot. Idle serves the
/// operator channel and the loopback listener only: no collector can start
/// (it needs a cadence, a car and the Hub's own pair) and nothing is sent to
/// Tesla. `Ok(false)` is any other state, which keeps today's admission; a
/// store that cannot be read is an error, never idle.
///
/// An existing catalogue is read through `HubStore::readiness_check` (it opens
/// at a supported schema, its core tables respond and no car is quarantined)
/// and the configured-car, published-car and credential-presence rows, a read
/// that grows with the number of cars only: no pack is opened and no
/// `PRAGMA quick_check` runs (M08-T25).
pub fn hub_is_never_configured(config: &crate::config::HubConfig) -> io::Result<bool> {
    if config.collector.interval_seconds != 0
        || config.collector.fleet_telemetry.is_some()
        || config.import_source.current.is_some()
        || !config.bind.ip().is_loopback()
    {
        return Ok(false);
    }
    // A Hub that was set up before is never new, whatever its catalogue
    // holds now (M02-T21, DEC-116): a lost or emptied catalogue is refused by
    // the marker check, never started idle.
    let marker = crate::storage::setup_marker::read(&config.data_dir)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
    if marker.is_some() {
        return Ok(false);
    }
    match fs::symlink_metadata(config.data_dir.join("hub.sqlite")) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(error),
        Ok(_) => {}
    }
    let unavailable =
        |error: &dyn std::fmt::Display| io::Error::new(io::ErrorKind::InvalidData, format!("Hub data is unavailable: {error}"));
    let store = crate::db::HubStore::open_migration_candidate_read_only(&config.data_dir).map_err(|error| unavailable(&error))?;
    store.readiness_check().map_err(|error| unavailable(&error))?;
    if !store.configured_tesla_vehicles().map_err(|error| unavailable(&error))?.is_empty()
        || !store.published_vehicles().map_err(|error| unavailable(&error))?.is_empty()
    {
        return Ok(false);
    }
    for slot in [
        crate::auth::credential_envelope::CredentialSlot::OwnerApi,
        crate::auth::credential_envelope::CredentialSlot::FleetApi,
    ] {
        let present = store
            .credential_pair_presence(slot)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "credential presence unavailable"))?
            .is_some();
        if present {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether this Hub awaits the owner's own Tesla sign-in (M09-T16, B2): a
/// configured collecting Legacy Hub (for example one with imported history
/// whose source login was not taken over, or one that was signed out) whose
/// converted credential store holds no Owner API pair. Production admits it
/// with the collector off: the API, the operator channel and the window
/// supervisor run, nothing is sent to Tesla, and the existing owner sign-in
/// stores the Hub's own login, after which the supervisor starts collection
/// inside the open window. Any stored pair, a blocked or unconverted slot, a
/// Fleet provider, a disabled Legacy collector or a catalogue without a
/// configured car keeps today's admission (`Ok(false)`). A credential key
/// store that is absent stays admitted (the sign-in creates it); one that
/// exists but cannot be used is refused here with the vault's own refusal,
/// rather than at the sign-in (M09-T16, N1).
///
/// The catalogue is read through `HubStore::readiness_check` (M08-T22): it
/// opens at a supported schema, its core tables respond and no car is
/// quarantined; the same readable-catalogue gate `/readyz` applies. With the
/// configured-car join, the Owner slot's format row and its presence row that
/// follow, the admission reads a number of rows that grows with the number of
/// cars, not with the history or the packs; no pack is opened and no
/// `PRAGMA quick_check` runs. The production serve admission uses it before
/// the listener opens, and the command-line `preflight` runs it (M08-T25).
pub fn hub_awaits_owner_sign_in(config: &crate::config::HubConfig) -> io::Result<bool> {
    awaits_owner_sign_in(config, || Ok(()))
}

/// [`hub_awaits_owner_sign_in`]'s rule; `after_readiness` runs once the
/// catalogue's readiness is read (`preflight` reads its clock there).
pub(crate) fn awaits_owner_sign_in(
    config: &crate::config::HubConfig,
    after_readiness: impl FnOnce() -> Result<(), crate::db::StoreError>,
) -> io::Result<bool> {
    if config.collector.provider != crate::config::CollectorProvider::Legacy
        || config.collector.interval_seconds == 0
        || !config.collector.legacy_auth.enabled
    {
        return Ok(false);
    }
    match fs::symlink_metadata(config.data_dir.join("hub.sqlite")) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
        Ok(_) => {}
    }
    let unavailable =
        |error: &dyn std::fmt::Display| io::Error::new(io::ErrorKind::InvalidData, format!("Hub data is unavailable: {error}"));
    let store = crate::db::HubStore::open_migration_candidate_read_only(&config.data_dir).map_err(|error| unavailable(&error))?;
    store.readiness_check().map_err(|error| unavailable(&error))?;
    after_readiness().map_err(|error| unavailable(&error))?;
    if store.configured_tesla_vehicles().map_err(|error| unavailable(&error))?.is_empty() {
        return Ok(false);
    }
    let Some(format) = store.credential_format_state().map_err(|error| unavailable(&error))? else {
        return Ok(false);
    };
    if format.owner_api_state == crate::db::CredentialSlotFormatState::Pending || format.owner_api_blocked.is_some() {
        return Ok(false);
    }
    let present = store
        .credential_pair_presence(crate::auth::credential_envelope::CredentialSlot::OwnerApi)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "credential presence unavailable"))?
        .is_some();
    if present {
        return Ok(false);
    }
    owner_sign_in_keyring_usable(&config.data_dir)?;
    Ok(true)
}

/// Where an unfinished Fleet set-up stands (M09-T19 ruling 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleetSetupPending {
    /// No Fleet login is stored (never signed in, or signed out): the owner
    /// signs in (`setup-fleet begin`, then `setup-fleet`).
    SignIn,
    /// The Hub's own Fleet login is stored and no car is configured (the
    /// discovery failed or was cut off): `setup-fleet discover`.
    Vehicles,
    /// The login and a car are stored and the collection interval is 0: the
    /// owner's consent switches collection on (`setup-fleet activate`).
    Activation,
}

impl FleetSetupPending {
    /// The fixed `state` value `preflight` prints.
    pub const fn state(self) -> &'static str {
        match self {
            Self::SignIn => "awaiting_sign_in",
            Self::Vehicles => "awaiting_vehicles",
            Self::Activation => "awaiting_activation",
        }
    }
}

/// Whether this Fleet Hub's set-up is unfinished, so it serves for the
/// owner's next step with the collector off (M09-T19 ruling 3): the Fleet
/// counterpart of [`hub_awaits_owner_sign_in`]. Admitted only in production
/// for provider `fleet` with no Fleet Telemetry, a Hub database whose
/// credential store is converted and whose Fleet slot is neither pending nor
/// blocked, and one of:
/// - no Fleet pair ([`FleetSetupPending::SignIn`]); an absent key store stays
///   admitted (the sign-in creates it), an unusable one is refused with the
///   vault's own refusal;
/// - the Hub's own Fleet pair, sound as the provider preflight reads it, and
///   no configured car ([`FleetSetupPending::Vehicles`]);
/// - that pair, a configured car and interval 0
///   ([`FleetSetupPending::Activation`]).
///
/// The collector cannot start in any of these (it needs a cadence, a car and
/// the Hub's own pair) and nothing is sent to Tesla until the owner acts. A
/// Hub with the pair, a car and a cadence keeps today's admission (`None`); a
/// never-configured data folder is the idle admission's, checked first.
///
/// This is `setup-fleet activate`'s form: the catalogue must pass the
/// whole-store `catalogue_check`. The production serve admission (M08-T22) and
/// `preflight` (M08-T25) decide by the same rule on the bounded read of
/// `AdmissionStoreCheck::Bounded`.
pub fn hub_awaits_fleet_setup(config: &crate::config::HubConfig) -> io::Result<Option<FleetSetupPending>> {
    awaits_fleet_setup(config, AdmissionStoreCheck::WholeStore)
}

/// How much of the catalogue the Fleet set-up admission reads (M08-T22).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AdmissionStoreCheck {
    /// `HubStore::catalogue_check`: the whole store and every referenced pack.
    WholeStore,
    /// `HubStore::readiness_check`: the catalogue opens at a supported schema,
    /// its core tables respond and no car is quarantined; the same
    /// readable-catalogue gate `/readyz` applies. With the configured-car join,
    /// the Fleet slot's format row and its presence row and the stored pair's
    /// clear header that follow, the admission reads a number of rows that
    /// grows with the number of cars, not with the history or the packs; no
    /// pack is opened and no `PRAGMA quick_check` runs. Used at a production
    /// start, before the listener opens, and by `preflight`.
    Bounded,
}

/// [`hub_awaits_fleet_setup`]'s rule on the chosen catalogue check.
pub(crate) fn awaits_fleet_setup(
    config: &crate::config::HubConfig,
    check: AdmissionStoreCheck,
) -> io::Result<Option<FleetSetupPending>> {
    if config.collector.provider != crate::config::CollectorProvider::Fleet || config.collector.fleet_telemetry.is_some() {
        return Ok(None);
    }
    match fs::symlink_metadata(config.data_dir.join("hub.sqlite")) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
        Ok(_) => {}
    }
    let unavailable =
        |error: &dyn std::fmt::Display| io::Error::new(io::ErrorKind::InvalidData, format!("Hub data is unavailable: {error}"));
    // The bounded check (`preflight`) reads only the cars, the credential
    // rows and the readiness probe, valid at every supported older schema, so a
    // set-up Hub that an update left at v81 or v82 is answered before its
    // migrations run. The whole-store check keeps the live set.
    let store = match check {
        AdmissionStoreCheck::Bounded => crate::db::HubStore::open_migration_candidate_read_only(&config.data_dir),
        AdmissionStoreCheck::WholeStore => crate::db::HubStore::open_read_only(&config.data_dir),
    }
    .map_err(|error| unavailable(&error))?;
    match check {
        AdmissionStoreCheck::WholeStore => store.catalogue_check(),
        AdmissionStoreCheck::Bounded => store.readiness_check(),
    }
    .map_err(|error| unavailable(&error))?;
    let cars = !store.configured_tesla_vehicles().map_err(|error| unavailable(&error))?.is_empty();
    let Some(format) = store.credential_format_state().map_err(|error| unavailable(&error))? else {
        return Ok(None);
    };
    if format.fleet_api_state == crate::db::CredentialSlotFormatState::Pending || format.fleet_api_blocked.is_some() {
        return Ok(None);
    }
    let present = store
        .credential_pair_presence(crate::auth::credential_envelope::CredentialSlot::FleetApi)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "credential presence unavailable"))?
        .is_some();
    if !present {
        owner_sign_in_keyring_usable(&config.data_dir)?;
        return Ok(Some(FleetSetupPending::SignIn));
    }
    if cars && config.collector.interval_seconds > 0 {
        return Ok(None);
    }
    // The stored pair must be the Hub's own usable login, as the provider
    // preflight reads it: any other is refused with that preflight's text.
    provider_credentials_are_usable(&store, &config.data_dir, crate::config::CollectorProvider::Fleet)?;
    Ok(Some(if cars { FleetSetupPending::Activation } else { FleetSetupPending::Vehicles }))
}

/// The key store the sign-in's vault would load: absent is usable (the vault
/// creates it); an existing directory or key file that the vault would refuse
/// fails with that refusal's code and owner text. Non-mutating: nothing is
/// repaired, created or loaded into a key handle.
fn owner_sign_in_keyring_usable(data_dir: &Path) -> io::Result<()> {
    use crate::auth::{credential_keys::CredentialKeyError, credential_vault::CredentialStoreError};
    let refused = |error: CredentialStoreError| {
        io::Error::new(io::ErrorKind::InvalidData, crate::auth::credential_sign_in::CredentialCommandError::from(error).to_string())
    };
    let path = data_dir.join("secrets");
    let secrets = match crate::platform::private_directory::open_validated_read_only(&path) {
        Ok(Some(secrets)) => secrets,
        Ok(None) => return Ok(()),
        // The vault's writable open makes the Hub's own secrets directory
        // private again (an ancestor stays refused); its key file is checked
        // there, at the sign-in.
        Err(crate::platform::private_directory::PrivateDirectoryError::WritableByOthers(leaf)) if fs::canonicalize(&path).is_ok_and(|own| own == leaf) => return Ok(()),
        // The vault's own mapping of an unusable secrets directory.
        Err(_) => return Err(refused(CredentialStoreError::Key(CredentialKeyError::Io { operation: "secrets_directory" }))),
    };
    crate::auth::credential_keys::check_keyring(&secrets).map(drop).map_err(|error| refused(error.into()))
}

#[cfg(test)]
use super::start_preflight::{preflight_clock_ms, start_preflight, PREFLIGHT_CLOCK};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DevelopmentServeMode {
    Fixture,
    Standalone,
    PrivateLan,
}

/// Parse the process-level source-run opt-in without consulting global state.
/// An absent opt-in always selects production admission. The historical
/// fixture behavior remains the default for existing explicit development
/// launchers; standalone composition must be selected by name.
pub fn development_serve_mode(
    opt_in: Option<&OsStr>,
    mode: Option<&OsStr>,
) -> io::Result<Option<DevelopmentServeMode>> {
    match (opt_in, mode) {
        (None, None) => Ok(None),
        (None, Some(_)) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{DEVELOPMENT_SERVE_MODE_ENV} requires {DEVELOPMENT_SERVE_ENV}=1"),
        )),
        (Some(value), _) if value != OsStr::new("1") => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{DEVELOPMENT_SERVE_ENV} must be exactly 1 when supplied"),
        )),
        (Some(_), None) => Ok(Some(DevelopmentServeMode::Fixture)),
        (Some(_), Some(value)) if value == OsStr::new("fixture") => {
            Ok(Some(DevelopmentServeMode::Fixture))
        }
        (Some(_), Some(value)) if value == OsStr::new("standalone") => {
            Ok(Some(DevelopmentServeMode::Standalone))
        }
        (Some(_), Some(value)) if value == OsStr::new("private-lan") => {
            Ok(Some(DevelopmentServeMode::PrivateLan))
        }
        (Some(_), Some(_)) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{DEVELOPMENT_SERVE_MODE_ENV} must be fixture, standalone, or private-lan"),
        )),
    }
}

/// Validate Serve without weakening production preflight.
/// Existing source-run modes remain loopback-only. Private LAN is an explicit
/// local-v1 opt-in with an exact RFC1918 IPv4 HTTPS identity.
/// Fixture mode additionally requires the historical published fixture;
/// standalone permits empty/import-only state.
pub fn preflight_hub_for_serve(
    config: &crate::config::HubConfig,
    development_mode: Option<DevelopmentServeMode>,
) -> io::Result<()> {
    if config.is_history_only() {
        return preflight_history_only(config).map(drop);
    }
    let Some(development_mode) = development_mode else {
        // A Hub that was never configured is admitted idle (DEC-115); any
        // other production state keeps the full admission below.
        if hub_is_never_configured(config)? {
            tracing::info!(state = "idle", "nothing is configured: Hub serves idle with every collector path off");
            return Ok(());
        }
        // A configured Hub without the Hub's own login serves for the
        // owner's sign-in, collecting nothing until then (M09-T16, B2). The
        // rule is decided on a read that grows with the number of cars only:
        // no whole-store check and no pack is read before the listener opens
        // (M08-T22).
        if hub_awaits_owner_sign_in(config)? {
            tracing::info!(state = "awaiting_sign_in", "no Tesla login is stored: Hub serves for the owner's sign-in with the collector off");
            return Ok(());
        }
        // An unfinished Fleet set-up serves for the owner's next step,
        // collecting nothing until then (M09-T19 ruling 3), decided on the
        // same bounded read (M08-T22).
        if let Some(pending) = awaits_fleet_setup(config, AdmissionStoreCheck::Bounded)? {
            tracing::info!(state = pending.state(), "the Fleet set-up is unfinished: Hub serves for the owner's next step with the collector off");
            return Ok(());
        }
        return preflight_hub_for_config(config);
    };
    if development_mode == DevelopmentServeMode::PrivateLan {
        return preflight_private_lan_serve(config);
    }
    if !config.bind.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "source-run Serve requires a loopback bind address",
        ));
    }
    let tls = config.tls.as_ref().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "source-run Serve requires strict TLS",
        )
    })?;
    let public_url = url::Url::parse(&tls.public_url).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "source-run Serve public URL is invalid",
        )
    })?;
    // The typed host drops the brackets of an IPv6 literal.
    let public_ip = match public_url.host() {
        Some(url::Host::Ipv4(address)) => Some(IpAddr::V4(address)),
        Some(url::Host::Ipv6(address)) => Some(IpAddr::V6(address)),
        _ => None,
    };
    if public_url.scheme() != "https"
        || !public_ip.is_some_and(|address| address.is_loopback())
        || public_url.port_or_known_default() != Some(config.bind.port())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "source-run Serve requires a matching literal loopback HTTPS public URL",
        ));
    }
    crate::server::validate_tls_identity(tls)?;

    match development_mode {
        DevelopmentServeMode::Standalone => {
            if config.collector.interval_seconds != 0 || config.collector.fleet_telemetry.is_some()
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "standalone source-run Serve requires every collector path to be disabled",
                ));
            }
            crate::db::HubStore::preflight_standalone_schema_read_only(&config.data_dir).map_err(
                |error| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("standalone source-run Hub data is unavailable: {error}"),
                    )
                },
            )?;
            return Ok(());
        }
        DevelopmentServeMode::PrivateLan => unreachable!("private LAN preflight returned above"),
        DevelopmentServeMode::Fixture => {}
    }

    if config.collector.interval_seconds != 0 || config.collector.fleet_telemetry.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "fixture source-run Serve requires every collector path to be disabled",
        ));
    }

    let store = crate::db::HubStore::open_read_only(&config.data_dir).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("fixture source-run Hub data is unavailable: {error}"),
        )
    })?;
    let published = store.published_vehicles().map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("source-run fixture catalogue is unavailable: {error}"),
        )
    })?;
    if published.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "fixture source-run Serve requires published fixture data",
        ));
    }
    let key_bytes =
        crate::legacy_owner_credentials::load_existing_cursor_key_bytes(&config.data_dir)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "source-run fixture cursor key is unavailable",
                )
            })?;
    let mut key = [0_u8; 32];
    key.copy_from_slice(key_bytes.as_slice());
    let cursor_key = crate::protocol::CursorKey::from_bytes(key);
    for vehicle in published {
        let (manifest_bytes, _) = crate::updates_delivery::schema_22_signed_artifacts(
            &store,
            vehicle.vehicle_id,
            &cursor_key,
        )
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.message))?;
        let manifest: crate::protocol::SyncManifest = serde_json::from_slice(&manifest_bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        for pack in manifest.chunks {
            let stored = store
                .pack_for_digest(pack.sha256)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "source-run fixture pack is not authorized",
                    )
                })?;
            let metadata = fs::symlink_metadata(&stored.path)?;
            if !metadata.is_file()
                || metadata.uid() != rustix::process::getuid().as_raw()
                || metadata.mode() & 0o022 != 0
                || metadata.len() != stored.compressed_bytes
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "source-run fixture pack is unavailable or unsafe",
                ));
            }
        }
    }
    Ok(())
}

fn preflight_private_lan_serve(config: &crate::config::HubConfig) -> io::Result<()> {
    let IpAddr::V4(bind_ip) = config.bind.ip() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "private-LAN source-run Serve requires a literal RFC1918 IPv4 bind address",
        ));
    };
    if !bind_ip.is_private() || config.bind.port() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "private-LAN source-run Serve requires a literal RFC1918 IPv4 bind address",
        ));
    }
    let tls = config.tls.as_ref().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "private-LAN source-run Serve requires strict TLS",
        )
    })?;
    let expected_url = format!("https://{bind_ip}:{}", config.bind.port());
    if tls.public_url != expected_url && tls.public_url != format!("{expected_url}/") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "private-LAN source-run Serve requires an exact matching HTTPS public URL",
        ));
    }
    crate::server::validate_tls_identity(tls)?;
    if config.collector.fleet_telemetry.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "private-LAN source-run Serve does not admit Fleet Telemetry",
        ));
    }
    if config.collector.interval_seconds == 0 {
        crate::db::HubStore::open_read_only(&config.data_dir).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("private-LAN source-run Hub data is unavailable: {error}"),
            )
        })?;
        return Ok(());
    }
    if config.collector.provider != crate::config::CollectorProvider::Legacy {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "private-LAN source-run Serve admits only native Legacy collection",
        ));
    }
    preflight_hub_for_provider(&config.data_dir, crate::config::CollectorProvider::Legacy)
}

/// Validate the credentials selected by configuration without mutating them.
pub fn preflight_hub_for_provider(
    data_dir: &Path,
    provider: crate::config::CollectorProvider,
) -> io::Result<()> {
    let store = preflight_store(data_dir)?;
    provider_credentials_are_usable(&store, data_dir, provider)
}

fn preflight_store(data_dir: &Path) -> io::Result<crate::db::HubStore> {
    let store = crate::db::HubStore::open_read_only(data_dir).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Hub data is unavailable: {error}"),
        )
    })?;
    if store
        .configured_tesla_vehicles()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
        .is_empty()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "at least one configured vehicle is required before serving",
        ));
    }
    Ok(store)
}

fn provider_credentials_are_usable(
    store: &crate::db::HubStore,
    data_dir: &Path,
    provider: crate::config::CollectorProvider,
) -> io::Result<()> {
    match provider {
        crate::config::CollectorProvider::Legacy => {
            let presence=store.credential_pair_presence(crate::auth::credential_envelope::CredentialSlot::OwnerApi)
                .map_err(|_|io::Error::new(io::ErrorKind::InvalidData,"credential presence unavailable"))?
                .ok_or_else(||io::Error::new(io::ErrorKind::InvalidData,"legacy Owner API credentials are required before serving"))?;
            presence.header_check.map_err(|_|io::Error::new(io::ErrorKind::InvalidData,"credential header unreadable"))?;
            // Source credentials are disabled: only the Hub's own login is usable.
            if let Some(code)=crate::auth::credential_vault::stored_origin_refusal(presence.slot,presence.origin,presence.refresh_owner) {
                return Err(io::Error::new(io::ErrorKind::InvalidData,format!("{code}: sign in with the Hub's own login before serving")));
            }
            let secrets=crate::platform::private_directory::open_validated_read_only(&data_dir.join("secrets"))
                .map_err(|_|io::Error::new(io::ErrorKind::InvalidData,"credential directory unavailable"))?
                .ok_or_else(||io::Error::new(io::ErrorKind::InvalidData,"credential keyring missing"))?;
            crate::auth::credential_keys::check_keyring(&secrets)
                .map_err(|_|io::Error::new(io::ErrorKind::InvalidData,"credential keyring unusable"))?
                .ok_or_else(||io::Error::new(io::ErrorKind::InvalidData,"credential keyring missing"))?;
            // A stored sign-out holds while the stored pair is the stopped one or
            // its refresh successor, or a refresh is unresolved; a pair that does
            // not descend from it by refresh is admitted (M09-T16, B4).
            if store.owner_sign_out_stop_holds().map_err(|_|io::Error::new(io::ErrorKind::InvalidData,"credential status unavailable"))? {
                return Err(io::Error::new(io::ErrorKind::InvalidData,"credential sign-in required"));
            }
        }
        crate::config::CollectorProvider::Fleet => {
            // Diagnostic admission (C3 R47, B2 clarification 3): the pair, key,
            // ciphertext, generation, claims and scopes must be sound, but an
            // identified unresolved refresh passes: the Hub then starts as a
            // running reconnect stop and sends nothing. The inspection reads only.
            crate::fleet_credentials::inspect_stored_fleet_credentials(store, data_dir)
                .map(drop)
                .map_err(|error| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Fleet credentials are unusable: {error}"),
                    )
                })?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "mac_serve_admission/tests.rs"]
mod tests;
