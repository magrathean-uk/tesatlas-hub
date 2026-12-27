// SPDX-License-Identifier: AGPL-3.0-only

/// The process entry: the Tokio runtime is torn down explicitly (issue #38).
/// After a service stop it gets only what is left of the shared shutdown
/// budget, the teardown reserve included, so a blocking task still running
/// cannot hold the process open; other commands keep the plain teardown.
fn main() -> ExitCode {
    #[cfg(unix)]
    disable_core_dumps();
    tesatlas_hub::crypto::install_default_provider();
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("tesatlas-hub: the async runtime did not start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let code = runtime.block_on(hub_main());
    let budget = tesatlas_hub::runtime::shutdown::ShutdownBudget::process();
    if budget.is_stopping() {
        // A token exchange that was already sent is waited for past the budget: its
        // answer replaces the login's refresh token and comes only once.
        if !budget.wait_for_token_exchanges(&tesatlas_hub::runtime::shutdown::TokenExchanges::process()) {
            tracing::warn!("a token exchange did not finish before the Hub stopped");
        }
        runtime.shutdown_timeout(budget.remaining_total());
    } else {
        drop(runtime);
    }
    code
}

async fn hub_main() -> ExitCode {
    #[cfg(unix)]
    if let Some(code) = tesatlas_hub::platform::name_migration::run_if_requested() { return code; }
    run_cli(Cli::parse()).await
}

async fn run_cli(cli: Cli) -> ExitCode {
    // The Fleet figures in effect (M09-T21, DEC-225) are answered first, before
    // the development journal is initialised, a command event is recorded or
    // logging is set up: the verb writes nothing, answers even when the journal
    // folder is unusable, and its streams carry only the contract's lines (a
    // program reads them). Not forwarded: no store, channel, input or rename
    // hand-over.
    #[cfg(unix)]
    if let Command::SetupFleet { step: Some(operator::cli::FleetSetupStep::Figures), .. } = &cli.command {
        let config_path = cli.config.clone().unwrap_or_else(default_config_path);
        return ExitCode::from(tesatlas_hub::runtime::fleet_figures::answer_fleet_figures(
            &config_path,
            &mut std::io::stdout().lock(),
            &mut std::io::stderr().lock(),
        ));
    }
    // `recording-check` is answered before the journal and logging too: a
    // monitor reads its one line and exit status, and it writes nothing.
    #[cfg(unix)]
    if matches!(&cli.command, Command::RecordingCheck) {
        let config_path = cli.config.clone().unwrap_or_else(default_config_path);
        return ExitCode::from(answer_recording_check(&config_path, &mut std::io::stdout().lock()));
    }
    // `fleet-count` likewise: it reads standard input, writes only its answer
    // or one diagnostic, and needs no configuration.
    if matches!(&cli.command, Command::FleetCount) {
        return fleet_count::run(
            std::io::stdin().lock(),
            &mut std::io::stdout().lock(),
            &mut std::io::stderr().lock(),
        );
    }
    // So is `fleet-summary`: its replay stays in memory.
    if let &Command::FleetSummary { ordered } = &cli.command {
        return fleet_summary::run(
            ordered,
            std::io::stdin().lock(),
            &mut std::io::stdout().lock(),
            &mut std::io::stderr().lock(),
        );
    }
    use tesatlas_hub::runtime::development_event_log as dev;
    if dev::initialize().is_err() {
        eprintln!("tesatlas-hub: development journal unavailable");
        return ExitCode::FAILURE;
    }
    // Opt-in error reporting: a no-op unless built with the `sentry` feature
    // and TESATLAS_HUB_SENTRY_DSN is set.
    let _telemetry = tesatlas_hub::runtime::telemetry::init();
    // The Mac app reads both streams of `status` through one pipe and decodes
    // all of it, so `status` logs only when `RUST_LOG` asks.
    let quiet = matches!(&cli.command, Command::Status);
    let filter = if dev::enabled() {
        EnvFilter::new("off")
    } else {
        EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::new(if quiet { "off" } else { "info" }))
    };
    let logging = tracing_subscriber::fmt::layer()
        .with_ansi(std::io::stderr().is_terminal())
        .with_target(false);
    // `preflight` and `status` answer with one JSON document on stdout, which
    // the app and scripts decode; their log lines (an orphan keyring moved
    // aside) go to stderr (NOW-FIX P2).
    #[cfg(unix)]
    let json_answer = matches!(&cli.command, Command::Preflight { .. } | Command::Status);
    #[cfg(not(unix))]
    let json_answer = false;
    if json_answer || matches!(&cli.command,
        Command::Setup { .. } | Command::SetupFleet { .. } | Command::Migrate { history_only: false, .. }
        | Command::TakeOverSourceToken { .. }
        | Command::Control { command: ControlCommand::SignOut, .. }
        | Command::Control { command: ControlCommand::RotateCredentialKey, .. }
        | Command::Control { command: ControlCommand::SetGeofence { .. }, .. }) {
        tesatlas_hub::runtime::telemetry::install_logging(filter, logging.with_writer(std::io::stderr));
    } else { tesatlas_hub::runtime::telemetry::install_logging(filter, logging); }
    #[cfg(target_os = "macos")]
    if matches!(&cli.command, Command::Serve) {
        tesatlas_hub::macos_launch_agent::compact_inherited_logs();
        // A service can run for months: keep its log files short meanwhile.
        let _ = std::thread::Builder::new().name("log-compaction".to_owned()).spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_secs(6 * 60 * 60));
            tesatlas_hub::macos_launch_agent::compact_inherited_logs();
        });
    }
    let kind = match &cli.command {
        Command::Migrate { .. } => dev::Kind::Import,
        Command::Serve => dev::Kind::Serve,
        _ => dev::Kind::Command,
    };
    // Every other `setup-fleet` verb ends through the Fleet report (M09-T24).
    #[cfg(unix)]
    let fleet = matches!(&cli.command, Command::SetupFleet { .. });
    #[cfg(not(unix))]
    let fleet = false;
    let started = Instant::now();
    dev::record(dev::Event::new(kind, dev::Outcome::Start));
    let result = run(cli).await;
    let mut event = dev::Event::new(
        kind,
        if result.is_ok() {
            dev::Outcome::Complete
        } else {
            dev::Outcome::Failed
        },
    );
    event.duration_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
    dev::record(event);
    if !dev::flush() {
        eprintln!("tesatlas-hub: development journal incomplete");
    }
    let mut stderr = std::io::stderr();
    ExitCode::from(if fleet { report_fleet_outcome(result, &mut stderr) } else { report_outcome(result, &mut stderr) })
}

/// Writes the `recording-check` line and gives its exit status: 0 only when
/// recording is fine and the line was written.
#[cfg(unix)]
fn answer_recording_check(config_path: &Path, stdout: &mut impl std::io::Write) -> u8 {
    use tesatlas_hub::runtime::recording_check;
    let report = recording_check::check(config_path);
    let written = serde_json::to_string(&report)
        .is_ok_and(|line| writeln!(stdout, "{line}").is_ok());
    if written { report.exit_status() } else { 1 }
}

/// The exit status of a finished `setup-fleet` verb. A refusal is the
/// contract's bare `<code>: <text>` line on `stderr` (M09-T19a sections 1 and
/// 11), the form `setup-fleet figures` writes and the Mac app reads, with
/// exit 1. An error that carries no refusal code is reported as every other
/// command reports it.
fn report_fleet_outcome(
    result: Result<(), Box<dyn std::error::Error>>,
    stderr: &mut impl std::io::Write,
) -> u8 {
    match result {
        Err(error) => match error.downcast::<OperatorRefusal>() {
            Ok(refusal) => {
                let _ = writeln!(stderr, "{refusal}");
                1
            }
            Err(error) => report_outcome(Err(error), stderr),
        },
        result => report_outcome(result, stderr),
    }
}

/// The exit status of a finished command (0, or 1 for an error) after the error
/// and each of its causes are written to `stderr` (C8 R40).
fn report_outcome(
    result: Result<(), Box<dyn std::error::Error>>,
    stderr: &mut impl std::io::Write,
) -> u8 {
    match result {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(stderr, "tesatlas-hub: {error}");
            let mut source = error.source();
            while let Some(cause) = source {
                let _ = writeln!(stderr, "caused by: {cause}");
                source = cause.source();
            }
            1
        }
    }
}

fn control_target(
    store: &HubStore,
    requested_vehicle_id: Option<uuid::Uuid>,
) -> Result<uuid::Uuid, Box<dyn std::error::Error>> {
    let vehicles = store.published_vehicles()?;
    let vehicle_id = match requested_vehicle_id {
        Some(vehicle_id)
            if vehicles
                .iter()
                .any(|vehicle| vehicle.vehicle_id == vehicle_id) =>
        {
            vehicle_id
        }
        Some(_) => return Err("--vehicle-id does not identify a published car".into()),
        None if vehicles.len() == 1 => vehicles[0].vehicle_id,
        None => return Err("control command requires --vehicle-id with multiple cars".into()),
    };
    store.v2_projection_binding(vehicle_id)?;
    Ok(vehicle_id)
}

/// The `control paired-devices` document: every device with the vehicles it is
/// granted, then every invitation that can still be claimed, each marked
/// `"status":"pending"` and carrying no `device_id`. It never contains bearer
/// or invitation secret material.
fn paired_devices_json(store: &HubStore) -> Result<String, Box<dyn std::error::Error>> {
    paired_devices_json_at(store, current_epoch_ms()?)
}

fn paired_devices_json_at(
    store: &HubStore,
    now_ms: i64,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut entries = Vec::new();
    for device in store.list_paired_devices_with_vehicles()? {
        entries.push(serde_json::to_value(device)?);
    }
    for pending in store.list_pending_pairings(now_ms)? {
        let mut entry = serde_json::to_value(pending)?;
        entry["status"] = serde_json::Value::from("pending");
        entries.push(entry);
    }
    Ok(serde_json::to_string(&entries)?)
}

/// `control revoke-pairing`: cancel one unclaimed invitation. An id that is
/// not pending (claimed, expired and swept, already revoked or never issued)
/// is refused, so a mistyped id is not reported as a success.
fn revoke_pairing_json(
    store: &HubStore,
    invitation_id: uuid::Uuid,
) -> Result<String, Box<dyn std::error::Error>> {
    if !store.revoke_pairing_reporting(invitation_id)? {
        return Err(
            "no pending pairing invitation has that id (it may be claimed, expired or already \
             revoked); `control paired-devices` lists the pending ones"
                .into(),
        );
    }
    Ok(serde_json::json!({"status": "revoked", "pairingId": invitation_id}).to_string())
}

/// Recognise retired action spellings and their confirmation flags so clients
/// receive an explicit refusal.
fn vehicle_action(
    command: &ControlCommand,
) -> Option<(tesatlas_hub::owner_api::LegacyVehicleAction, bool)> {
    use tesatlas_hub::owner_api::LegacyVehicleAction as Action;
    Some(match command {
        ControlCommand::Wake { confirm } => (Action::Wake, *confirm),
        ControlCommand::ClimateStart { confirm } => (Action::ClimateStart, *confirm),
        ControlCommand::ClimateStop { confirm } => (Action::ClimateStop, *confirm),
        ControlCommand::ChargeStart { confirm } => (Action::ChargeStart, *confirm),
        ControlCommand::ChargeStop { confirm } => (Action::ChargeStop, *confirm),
        ControlCommand::SetChargeLimit { percent, confirm } => {
            (Action::SetChargeLimit(*percent), *confirm)
        }
        ControlCommand::Lock { confirm } => (Action::Lock, *confirm),
        ControlCommand::Unlock { confirm } => (Action::Unlock, *confirm),
        ControlCommand::FlashLights { confirm } => (Action::FlashLights, *confirm),
        ControlCommand::HonkHorn { confirm } => (Action::HonkHorn, *confirm),
        _ => return None,
    })
}

fn validate_streaming_setting(
    provider: CollectorProvider,
    streaming: Option<bool>,
) -> Result<(), &'static str> {
    if provider == CollectorProvider::Fleet && streaming == Some(true) {
        return Err("Fleet provider does not support legacy streaming");
    }
    Ok(())
}

fn clear_provider_credentials(
    entry: &tesatlas_hub::CredentialVaultEntry,
) -> Result<Option<&'static str>, Box<dyn std::error::Error>> {
    let result = tesatlas_hub::auth::credential_sign_in::sign_out(entry);
    if result.scrub_pending { tracing::warn!(operation = "post_clear_scrub", outcome = "pending", "credential scrub"); }
    let mut failures = Vec::new();
    for (slot, code) in [("owner_api", result.owner_api), ("fleet_api", result.fleet_api)] {
        if let Some(code) = code {
            let text = tesatlas_hub::auth::credential_sign_in::credential_owner_message(code, None, None, None).unwrap_or_default();
            failures.push(format!("{slot}: {code}: {text}"));
        }
    }
    if result.rows_remain { failures.push("credential_rows_remain".to_owned()); }
    // A cleared take-over is reported once: a failure must not lose it.
    if !failures.is_empty() && let Some(state) = result.source_login {
        failures.push(cleared_source_login(state));
    }
    if failures.is_empty() { Ok(result.source_login) } else { Err(std::io::Error::other(failures.join("; ")).into()) }
}

/// The state of a removed take-over login, for the error of a command that
/// failed after removing it: no later command can tell.
fn cleared_source_login(state: &str) -> String {
    format!("sourceLogin: {state}. {}", source_login_next_step(state))
}

/// Every setting that the history-only start check requires.
macro_rules! make_history_only {
    () => {
        "To go back, make this configuration history-only: set [import_source] mode = \"history-only\" \
         and remove [import_source.current]; set [collector] interval_seconds = 0; remove [collector] \
         mode and provider (or set them to \"windows\" and \"legacy\"); set [collector.legacy_auth] \
         enabled = false and remove its token_url; remove [collector.fleet_telemetry], \
         fleet_command_proxy_url and fleet_command_proxy_root_certificate_path; keep bind on loopback \
         without [tls], or on a private IPv4 address with a [tls] whose public_url and certificate are for \
         that address (`lan-tls --listen-ip ADDRESS --renew` makes one). Then start \
         this Hub, then start the other recorder"
    };
}

/// What to do after signing out a login that the take-over copied in.
fn source_login_next_step(state: &str) -> &'static str {
    if state == "not_refreshed" {
        concat!("This Hub did not refresh the other recorder's stored login. ", make_history_only!(), ".")
    } else {
        concat!(
            "A token refresh may have been sent, so the other recorder's stored login may no longer work. ",
            make_history_only!(),
            " and sign in to Tesla again there."
        )
    }
}

#[cfg(unix)]
const MIGRATION_OUTCOME_AMBIGUOUS: &str = "TESATLAS_MIGRATION_OUTCOME_AMBIGUOUS";

#[cfg(unix)]
fn migration_outcome_ambiguous(
    action: &str,
    error: impl std::fmt::Display,
) -> Box<dyn std::error::Error> {
    std::io::Error::other(format!(
        "{MIGRATION_OUTCOME_AMBIGUOUS}: {action}: {error}; keep the migration handover gate and Hub stopped"
    ))
    .into()
}

/// What `control --vehicle-id X pair` says: that flag picks the car a vehicle
/// command acts on, and an invitation is scoped by `pair --vehicle` instead.
const CONTROL_PAIR_VEHICLE_ID_USAGE: &str = "--vehicle-id does not apply to `control pair`: it \
    selects the car of a vehicle command. Scope the invitation with `control pair --vehicle <UUID>` \
    (repeatable) or `--all-vehicles`";

/// The one deprecation line of an old `--mode` value (C2 R53a).
fn deprecated_charge_cost_mode_line(alias: &str, mode: ChargeCostMode) -> String {
    format!(
        "tesatlas-hub: --mode {alias} is deprecated and will stop working in the next \
         release; use --mode {}",
        mode.as_str()
    )
}

/// The store call each mode makes (C2 R53): `total` sets the total; the two
/// rate modes set a unit price and let the Hub work the total out.
fn set_charge_cost_by_mode(
    store: &HubStore,
    vehicle_id: uuid::Uuid,
    charge_id: i64,
    value: f64,
    mode: ChargeCostMode,
) -> Result<tesatlas_hub::hub_pack::ProjectionCharge, StoreError> {
    match mode {
        ChargeCostMode::Total => store.set_charge_cost(vehicle_id, charge_id, value),
        ChargeCostMode::PerKwh => {
            store.set_charge_cost_rate(vehicle_id, charge_id, value, GeofenceBillingType::PerKwh)
        }
        ChargeCostMode::PerMinute => {
            store.set_charge_cost_rate(vehicle_id, charge_id, value, GeofenceBillingType::PerMinute)
        }
    }
}

/// `control set-charge-cost` after the vehicle is chosen: the deprecation line
/// of an old mode value goes to `diagnostics` first (once, before the store
/// call), then the store call, then the document the command prints (C2 R54):
/// `{"status": "updated", "vehicleId": ..., "charge": <row>}`.
fn run_set_charge_cost(
    store: &HubStore,
    vehicle_id: uuid::Uuid,
    charge_id: i64,
    value: f64,
    choice: &ChargeCostModeChoice,
    diagnostics: &mut dyn Write,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    if let Some(alias) = &choice.deprecated_alias {
        writeln!(
            diagnostics,
            "{}",
            deprecated_charge_cost_mode_line(alias, choice.mode)
        )?;
    }
    let charge = set_charge_cost_by_mode(store, vehicle_id, charge_id, value, choice.mode)?;
    Ok(serde_json::json!({
        "status": "updated",
        "vehicleId": vehicle_id,
        "charge": charge,
    }))
}

/// A billing type outside the stored vocabulary. The option's value parser
/// already refuses one, so this only guards a directly built command; it names
/// no value and no vocabulary (C8 R35).
#[derive(Debug)]
struct UnknownBillingType;

impl std::fmt::Display for UnknownBillingType {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("unsupported billing type")
    }
}

impl std::error::Error for UnknownBillingType {}

/// `control set-geofence` after the vehicle is chosen (C8 R37): save the fence,
/// with every omitted option left omitted so the store applies its own rule
/// (C8 table 5.2) and `--clear-tariff` removes the stored tariff first; then,
/// only when `--recalculate-missing-costs` is set, fill the unknown costs of
/// the Hub's own charges that started inside it (C2 R49, R50). The document
/// carries the number of rows priced as `recalculatedChargeCosts` (0 without
/// the flag).
fn run_set_geofence(
    store: &HubStore,
    vehicle_id: uuid::Uuid,
    command: &ControlCommand,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let ControlCommand::SetGeofence {
        id,
        name,
        latitude,
        longitude,
        radius_m,
        billing_type,
        cost_per_unit,
        session_fee,
        clear_tariff,
        recalculate_missing_costs,
    } = command
    else {
        return Err("not a set-geofence command".into());
    };
    // C8 R35, C8 R37: an omitted billing type stays omitted, so the store keeps
    // the stored one (edit) or takes its own default (create).
    let billing_type = billing_type
        .as_deref()
        .map(str::parse::<GeofenceBillingType>)
        .transpose()
        .map_err(|()| UnknownBillingType)?;
    let geofence = store.save_geofence(
        vehicle_id,
        *id,
        tesatlas_hub::source_db_projection::SourceDbGeofence {
            id: id.unwrap_or_default(),
            name: name.clone(),
            latitude: Some(*latitude),
            longitude: Some(*longitude),
            radius_m: *radius_m,
            billing_type,
            cost_per_unit: *cost_per_unit,
            session_fee: *session_fee,
        },
        *clear_tariff,
    )?;
    let recalculated_charge_costs = if *recalculate_missing_costs {
        store.recalculate_missing_charge_costs(vehicle_id, geofence.id)?
    } else {
        0
    };
    Ok(serde_json::json!({
        "status": "updated",
        "vehicleId": vehicle_id,
        "geofence": geofence,
        "recalculatedChargeCosts": recalculated_charge_costs,
    }))
}

/// The control CLI's collector actions (C3 R65, R66, section 8 item 5). `retry` and
/// `resume` insert a row the running collector reads at its next settings refresh
/// and applies in one tick transaction; `gaps acknowledge` marks the alert gaps as
/// notified, which on Linux and Docker is how the owner answers the readiness detail
/// `collector_gap_unnotified`. Nothing here contacts Tesla, and the printed document
/// holds only the action, a count and Hub ids.
fn run_collector_command(
    config_path: &Path,
    command: &CollectorCommand,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = HubConfig::load(config_path)?;
    let store = HubStore::open_existing(&config.data_dir)?;
    let now_ms = current_epoch_ms()?;
    let document = match command {
        CollectorCommand::Retry => {
            let action_id =
                store.insert_collector_owner_action("retry_collection", None, now_ms)?;
            serde_json::json!({"status": "requested", "action": "retry_collection", "actionId": action_id})
        }
        CollectorCommand::Resume { vehicle } => {
            if !store
                .configured_tesla_vehicles()?
                .iter()
                .any(|(hub_id, _, _)| hub_id == vehicle)
            {
                return Err("the vehicle UUID does not identify a configured car".into());
            }
            let action_id =
                store.insert_collector_owner_action("resume_vehicle", Some(*vehicle), now_ms)?;
            serde_json::json!({
                "status": "requested",
                "action": "resume_vehicle",
                "vehicleId": vehicle,
                "actionId": action_id,
            })
        }
        CollectorCommand::Gaps {
            command: CollectorGapsCommand::Acknowledge,
        } => {
            let acknowledged = store.acknowledge_collection_gaps(now_ms)?;
            serde_json::json!({"status": "acknowledged", "gaps": acknowledged})
        }
    };
    println!("{document}");
    Ok(())
}

/// The refusal of `control sign-out` and `control rotate-credential-key` from an
/// account that does not own the data folder, such as root with the Debian
/// package. It comes before the service is touched.
const CREDENTIAL_CONTROL_ACCOUNT: &str = "the Hub's data folder is not a private folder (mode 0700) of this \
    account, so the stored credentials cannot be changed from it; nothing was stopped or changed. Run the \
    command as the account the Hub runs as. With the Debian package: stop the service (systemctl stop tesatlas-hub.service), run the command \
    with runuser -u tesatlas -- before it, then start the service again";

/// The installed service as a credential command finds it and puts it back.
trait CredentialService {
    /// Whether it runs, so that a pause owes it a start.
    fn is_running(&mut self) -> Result<bool, Box<dyn std::error::Error>>;
    /// Stops it until the owner starts it.
    fn stop(&mut self) -> Result<(), Box<dyn std::error::Error>>;
    /// Stops it for the length of one command.
    fn pause(&mut self) -> Result<(), Box<dyn std::error::Error>>;
    /// Starts it after a pause.
    fn resume(&mut self) -> Result<(), Box<dyn std::error::Error>>;
}

/// The per-user LaunchAgent on a Mac, the packaged systemd unit on Linux.
struct InstalledCredentialService;

#[cfg(target_os = "macos")]
impl CredentialService for InstalledCredentialService {
    fn is_running(&mut self) -> Result<bool, Box<dyn std::error::Error>> {
        Ok(tesatlas_hub::macos_launch_agent::service_is_loaded()?)
    }
    fn stop(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        Ok(tesatlas_hub::macos_launch_agent::stop_installed()?)
    }
    fn pause(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        Ok(tesatlas_hub::macos_launch_agent::pause_installed()?)
    }
    fn resume(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        Ok(tesatlas_hub::macos_launch_agent::load_installed()?)
    }
}

#[cfg(target_os = "linux")]
impl CredentialService for InstalledCredentialService {
    /// Without systemd (a container) there is no unit to stop. A Hub that runs
    /// another way holds the lifetime lock, which refuses the command.
    fn is_running(&mut self) -> Result<bool, Box<dyn std::error::Error>> {
        Ok(tesatlas_hub::linux_systemd::status().is_ok_and(|status| status.needs_stop()))
    }
    /// A unit that is stopped already needs no administrator rights here.
    fn stop(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.is_running()? { self.pause() } else { Ok(()) }
    }
    fn pause(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        use tesatlas_hub::linux_systemd::{ServiceAction, apply};
        apply(ServiceAction::Stop).map(drop).map_err(|error| {
            format!(
                "{error}; nothing was changed. Stop the service as an administrator first \
                 (systemctl stop tesatlas-hub.service), then run this command again"
            )
            .into()
        })
    }
    fn resume(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        use tesatlas_hub::linux_systemd::{ServiceAction, apply};
        Ok(apply(ServiceAction::Start).map(drop)?)
    }
}

/// `control sign-out` and `control rotate-credential-key`. Sign-out leaves the
/// service stopped. A rotation only pauses it: a service that ran is started
/// again whatever the rotation answered, because a Hub left off records nothing.
fn run_credential_command(
    config: &HubConfig,
    command: &ControlCommand,
    service: &mut impl CredentialService,
    open: impl FnOnce(HubStore, std::sync::Arc<AdmittedUserHub>, &Path) -> Result<tesatlas_hub::CredentialVaultEntry, tesatlas_hub::CredentialVaultEntryError>,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    if !matches!(command, ControlCommand::RotateCredentialKey) {
        return run_credential_control_with(config, command, || service.stop(), open);
    }
    let mut paused = false;
    let result = run_credential_control_with(config, command, || {
        if service.is_running()? {
            // Noted first: a stop that fails half-way still owes the start.
            paused = true;
            service.pause()?;
        }
        Ok(())
    }, open);
    // A refused stop leaves the service running, and then nothing is owed.
    let resumed = if paused && !matches!(service.is_running(), Ok(true)) { service.resume() } else { Ok(()) };
    match (result, resumed) {
        (Ok(mut document), Ok(())) => {
            document["service"] = serde_json::Value::from(if paused { "started" } else { "stopped" });
            Ok(document)
        }
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(restart)) => Err(format!(
            "the credential key was rotated, but the Hub service is not running and could not be started again: {restart}"
        )
        .into()),
        (Err(error), Err(restart)) => Err(format!(
            "{error}; the Hub service is not running and could not be started again: {restart}"
        )
        .into()),
    }
}

fn run_credential_control_with(
    config: &HubConfig,
    command: &ControlCommand,
    stop: impl FnOnce() -> Result<(), Box<dyn std::error::Error>>,
    open: impl FnOnce(HubStore, std::sync::Arc<AdmittedUserHub>, &Path) -> Result<tesatlas_hub::CredentialVaultEntry, tesatlas_hub::CredentialVaultEntryError>,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    // Asked before the stop: a refusal after it would leave the Hub off with its
    // credentials unchanged.
    AdmittedUserHub::check_account(&config.data_dir).map_err(|error| -> Box<dyn std::error::Error> {
        match error {
            tesatlas_hub::hub_user_process::UserLifetimeLockError::UnsafeInstallationPath => CREDENTIAL_CONTROL_ACCOUNT.into(),
            error => error.into(),
        }
    })?;
    stop()?;
    let admission = AdmittedUserHub::admit(&config.data_dir)?;
    // The existing-store lane is deliberately read-only and carries no
    // credential connection. Validate it, then obtain the admitted write lane.
    drop(HubStore::open_existing(&config.data_dir)?);
    let store = HubStore::initialize(&config.data_dir)?;
    let entry = open(store.clone(), admission, &config.data_dir)
        .map_err(tesatlas_hub::auth::credential_sign_in::credential_entry_error)?;
    match command {
        ControlCommand::SignOut => {
            let mut checkpoint = CatalogueCheckpointGuard::new(store);
            let source_login = clear_provider_credentials(&entry)?;
            checkpoint.finish().map_err(|error| -> Box<dyn std::error::Error> {
                match source_login {
                    Some(state) => format!("{error}; {}", cleared_source_login(state)).into(),
                    None => error.into(),
                }
            })?;
            let mut document = serde_json::json!({"status":"signed_out","service":"stopped"});
            if let Some(state) = source_login {
                document["sourceLogin"] = state.into();
                document["next"] = source_login_next_step(state).into();
            }
            Ok(document)
        }
        ControlCommand::RotateCredentialKey => Ok(serde_json::to_value(tesatlas_hub::auth::credential_sign_in::rotate_credential_key(&entry)?)?),
        _ => unreachable!("credential controls are selected before this boundary"),
    }
}

async fn run_control(
    config_path: &Path,
    requested_vehicle_id: Option<uuid::Uuid>,
    command: &ControlCommand,
) -> Result<(), Box<dyn std::error::Error>> {
    // Refused up front, before any configuration or catalogue is opened: an
    // invitation that silently ignored the flag would grant every vehicle.
    if requested_vehicle_id.is_some() && matches!(command, ControlCommand::Pair { .. }) {
        return Err(CONTROL_PAIR_VEHICLE_ID_USAGE.into());
    }
    if vehicle_action(command).is_some() {
        return Err(format!(
            "vehicle_commands_not_offered: {}",
            collector::VEHICLE_COMMANDS_NOT_OFFERED
        )
        .into());
    }
    let config = HubConfig::load(config_path)?;
    if config.is_history_only() && matches!(command, ControlCommand::SignOut) {
        return Err(OperatorRefusal::new(
            "history_only_hub",
            "this Hub reads imported history and has no provider sign-in authority. To remove a stored login, run control sign-out with a configuration for this data folder whose [import_source] mode is not \"history-only\", then start history-only again",
        )
        .into());
    }
    if config.is_history_only()
        && matches!(command, ControlCommand::SignOut | ControlCommand::RotateCredentialKey | ControlCommand::Resume)
    {
        return Err(history_only_refusal().into());
    }
    if matches!(command, ControlCommand::SignOut | ControlCommand::RotateCredentialKey) {
        let result = run_credential_command(
            &config,
            command,
            &mut InstalledCredentialService,
            tesatlas_hub::open_credential_vault_for_entry,
        )?;
        println!("{}", serde_json::to_string(&result)?);
        return Ok(());
    }
    let store = HubStore::open_existing(&config.data_dir)?;
    match command {
        ControlCommand::PairedDevices => {
            println!("{}", paired_devices_json(&store)?);
            return Ok(());
        }
        ControlCommand::Pair {
            label,
            expires_in_seconds,
            json,
            qr,
            vehicles,
            all_vehicles,
        } => {
            // Like the other control commands this takes short SQLite
            // transactions and no instance lock, so pairing works while the
            // Hub serves. The invitation is single-use and carries no scope.
            let mut stdout = std::io::stdout().lock();
            let show_qr = pairing_qr_wanted(*qr, *json, std::io::IsTerminal::is_terminal(&stdout));
            pair_with_configured_tls(
                &store,
                config.tls.as_ref(),
                PairingRequest {
                    label,
                    expires_in_seconds: *expires_in_seconds,
                    format: PairingFormat::new(*json, show_qr),
                    qr_columns: pairing_terminal_columns(&stdout),
                    scope: pairing_scope_from_flags(vehicles.clone(), *all_vehicles),
                },
                &mut stdout,
            )
            .await?;
            return Ok(());
        }
        ControlCommand::RevokeDevice { device_id } => {
            store.revoke_device(*device_id)?;
            println!(
                "{}",
                serde_json::json!({"status": "revoked", "deviceId": device_id})
            );
            return Ok(());
        }
        ControlCommand::RevokePairing { invitation_id } => {
            println!("{}", revoke_pairing_json(&store, *invitation_id)?);
            return Ok(());
        }
        ControlCommand::SignOut | ControlCommand::RotateCredentialKey => unreachable!("credential control returned before store opening"),
        _ => {}
    }
    let vehicle_id = control_target(&store, requested_vehicle_id)?;
    match command {
        ControlCommand::PairedDevices
        | ControlCommand::Pair { .. }
        | ControlCommand::RevokeDevice { .. }
        | ControlCommand::RevokePairing { .. }
        | ControlCommand::SignOut
        | ControlCommand::RotateCredentialKey => {
            unreachable!("global controls returned before vehicle selection")
        }
        ControlCommand::Wake { .. }
        | ControlCommand::ClimateStart { .. }
        | ControlCommand::ClimateStop { .. }
        | ControlCommand::ChargeStart { .. }
        | ControlCommand::ChargeStop { .. }
        | ControlCommand::SetChargeLimit { .. }
        | ControlCommand::Lock { .. }
        | ControlCommand::Unlock { .. }
        | ControlCommand::FlashLights { .. }
        | ControlCommand::HonkHorn { .. } => {
            unreachable!("vehicle actions returned before the catalogue was opened")
        }
        ControlCommand::Settings {
            enabled,
            streaming,
            suspend_after_idle_min,
            suspend_min,
            require_locked,
            free_supercharging,
            lfp_battery,
        } => {
            validate_streaming_setting(config.collector.provider, *streaming)?;
            let changed = enabled.is_some()
                || streaming.is_some()
                || suspend_after_idle_min.is_some()
                || suspend_min.is_some()
                || require_locked.is_some()
                || free_supercharging.is_some()
                || lfp_battery.is_some();
            let settings = if changed {
                store.edit_car_settings(vehicle_id, |settings| {
                    if let Some(value) = enabled {
                        settings.enabled = *value;
                    }
                    if let Some(value) = streaming {
                        settings.use_streaming_api = *value;
                    }
                    if let Some(value) = suspend_after_idle_min {
                        settings.suspend_after_idle_min = *value;
                    }
                    if let Some(value) = suspend_min {
                        settings.suspend_min = *value;
                        settings.suspend_min_resolved = true;
                    }
                    if let Some(value) = require_locked {
                        settings.req_not_unlocked = *value;
                    }
                    if let Some(value) = free_supercharging {
                        settings.free_supercharging = *value;
                    }
                    if let Some(value) = lfp_battery {
                        settings.lfp_battery = *value;
                    }
                })?
            } else {
                store.load_car_settings(vehicle_id)?
            };
            println!(
                "{}",
                serde_json::json!({
                    "status": if changed { "updated" } else { "ok" },
                    "vehicleId": vehicle_id,
                    "settings": settings,
                })
            );
        }
        ControlCommand::Pause | ControlCommand::Resume => {
            let settings = store.edit_car_settings(vehicle_id, |settings| {
                settings.enabled = matches!(command, ControlCommand::Resume);
            })?;
            println!(
                "{}",
                serde_json::json!({
                    "status": if settings.enabled { "running" } else { "paused" },
                    "vehicleId": vehicle_id,
                })
            );
        }
        ControlCommand::Geofences => {
            println!(
                "{}",
                serde_json::json!({
                    "status": "ok",
                    "vehicleId": vehicle_id,
                    "geofences": store.geofences(vehicle_id)?,
                })
            );
        }
        ControlCommand::SetGeofence { .. } => {
            println!("{}", run_set_geofence(&store, vehicle_id, command)?);
        }
        ControlCommand::DeleteGeofence { id } => {
            store.delete_geofence(vehicle_id, *id)?;
            println!(
                "{}",
                serde_json::json!({
                    "status": "deleted",
                    "vehicleId": vehicle_id,
                    "geofenceId": id,
                })
            );
        }
        ControlCommand::SetChargeCost {
            charge_id,
            cost,
            mode,
        } => {
            let document = run_set_charge_cost(
                &store,
                vehicle_id,
                *charge_id,
                *cost,
                mode,
                &mut std::io::stderr(),
            )?;
            println!("{document}");
        }
        ControlCommand::ExportGpx { drive_id } => {
            let stdout = std::io::stdout();
            let mut writer = std::io::BufWriter::new(stdout.lock());
            export_drive_gpx(&store, vehicle_id, *drive_id, &mut writer)?;
            writer.flush()?;
        }
        ControlCommand::ExportHistory { from, to, output } => {
            history_export::run(&store, vehicle_id, *from, *to, output, &mut std::io::stdout())?;
        }
    }
    Ok(())
}
