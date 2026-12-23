// SPDX-License-Identifier: AGPL-3.0-only

/// Restore the latest complete Fleet snapshot for one configured VIN. Native
/// Fleet Telemetry sends deltas, so a receiver without usable stored
/// accumulator state seeds its accumulator from this durable allowlisted state.
pub(crate) fn fleet_telemetry_seed_for_vin(
    store: &HubStore,
    vin: &str,
) -> Result<Option<Value>, CollectorError> {
    let (vehicle_id, _, _) = configured_fleet_vehicle_for_vin(store, vin)?;
    let observations = store.current_observations_for_vehicle(vehicle_id)?;
    Ok(observations.into_iter().rev().find_map(|observation| {
        (observation
            .payload
            .get("record_type")
            .and_then(Value::as_str)
            == Some(provider_vehicle_data_record_type(CollectorProvider::Fleet)))
        .then(|| {
            observation
                .payload
                .get("provider_raw_json")
                .and_then(|raw| raw.get("response"))
                .cloned()
        })
        .flatten()
    }))
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct FleetTelemetrySetupReport {
    pub vehicles_configured: usize,
    pub vehicles_skipped: usize,
    pub vehicles_revoked: usize,
    pub expires_at: u64,
}

#[cfg(unix)]
async fn apply_fleet_telemetry_configuration(
    store: &HubStore,
    config: &HubConfig,
    manager: &mut FleetAuthManager,
    auth_api: &FleetAuthApi,
    admission: &Arc<crate::hub_user_process::AdmittedUserHub>,
    counter: &RequestLedger,
) -> Result<FleetTelemetrySetupReport, CollectorError> {
    // Polling only (M09-T19 ruling 2): refused before any refresh or send.
    refuse_fleet_telemetry()?;
    admission.assert_sensitive_access()?;
    let telemetry = config
        .collector
        .fleet_telemetry
        .as_ref()
        .ok_or(ConfigError::InvalidFleetTelemetry)?;
    let proxy = fleet_command_proxy(config)?.ok_or(ConfigError::InvalidFleetTelemetry)?;
    let certificate =
        read_fleet_proxy_root_certificate(&telemetry.ca_certificate_path, 128 * 1024)?;
    let certificate =
        std::str::from_utf8(&certificate).map_err(|_| FleetApiConfigError::InvalidTelemetryCa)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| CollectorError::InvalidReceiptTimestamp)?
        .as_secs();
    let expires_at = now
        .checked_add(FLEET_TELEMETRY_CONFIG_LIFETIME_SECONDS)
        .ok_or(CollectorError::InvalidReceiptTimestamp)?;
    let destination = FleetTelemetryConfigBuilder::new(
        telemetry.hostname.clone(),
        telemetry.port,
        certificate,
        expires_at,
    )
    .with_recommended_fields()
    .build()?;
    let mut enabled_vins = Vec::new();
    let mut disabled_vins = Vec::new();
    for (vehicle_id, _, settings) in store.configured_tesla_vehicles()? {
        let Some((_, Some(vin))) = store.configured_tesla_vehicle_identity(vehicle_id)? else {
            return Err(CollectorError::SelectedVehicleMissing);
        };
        if settings.enabled {
            enabled_vins.push(vin);
        } else {
            disabled_vins.push(VehicleVin::parse(&vin)?);
        }
    }
    manager.refresh_if_due(auth_api, SystemTime::now()).await?;

    let (vehicles_configured, vehicles_skipped) = if enabled_vins.is_empty() {
        (0, 0)
    } else {
        let vins = FleetTelemetryVins::parse(&enabled_vins)?;
        admission.assert_sensitive_access()?;
        let first = proxy
            .configure_fleet_telemetry(
                manager.access_token_for_sensitive_use()?,
                &vins,
                &destination,
            )
            .await;
        // C3 R25: a configuration request is a command-priced Fleet request, counted
        // at completion (R27 scope: shown, never blocked).
        counter.record_fleet_result(RequestCategory::Command, &first);
        let result = if matches!(first, Err(FleetApiError::HttpStatus(401 | 403))) {
            manager.mark_refresh_due();
            manager.refresh_if_due(auth_api, SystemTime::now()).await?;
            admission.assert_sensitive_access()?;
            let second = proxy
                .configure_fleet_telemetry(
                    manager.access_token_for_sensitive_use()?,
                    &vins,
                    &destination,
                )
                .await;
            counter.record_fleet_result(RequestCategory::Command, &second);
            second?
        } else {
            first?
        };
        (result.updated_vehicles, result.skipped_vehicles.len())
    };

    let mut vehicles_revoked = 0;
    for vin in disabled_vins {
        admission.assert_sensitive_access()?;
        let first = proxy
            .remove_fleet_telemetry(manager.access_token_for_sensitive_use()?, &vin)
            .await;
        counter.record_fleet_result(RequestCategory::Command, &first);
        let removal = if matches!(first, Err(FleetApiError::HttpStatus(401 | 403))) {
            manager.mark_refresh_due();
            manager.refresh_if_due(auth_api, SystemTime::now()).await?;
            admission.assert_sensitive_access()?;
            let second = proxy
                .remove_fleet_telemetry(manager.access_token_for_sensitive_use()?, &vin)
                .await;
            counter.record_fleet_result(RequestCategory::Command, &second);
            second
        } else {
            first
        };
        match removal {
            Ok(()) => vehicles_revoked += 1,
            Err(error) if error.http_status() == Some(404) => {}
            Err(error) => return Err(error.into()),
        }
    }

    Ok(FleetTelemetrySetupReport {
        vehicles_configured,
        vehicles_skipped,
        vehicles_revoked,
        expires_at,
    })
}

fn configured_fleet_vehicle_for_vin(
    store: &HubStore,
    vin: &str,
) -> Result<(Uuid, i64, crate::hub_pack::ProjectionCarSettings), CollectorError> {
    let mut matched = None;
    for (vehicle_id, eid, settings) in store.configured_tesla_vehicles()? {
        let Some((identity_eid, configured_vin)) =
            store.configured_tesla_vehicle_identity(vehicle_id)?
        else {
            continue;
        };
        if identity_eid == eid && configured_vin.as_deref() == Some(vin) {
            if !settings.enabled {
                continue;
            }
            if matched.is_some() {
                return Err(CollectorError::SelectedVehicleMissing);
            }
            matched = Some((vehicle_id, eid, settings));
        }
    }
    matched.ok_or(CollectorError::SelectedVehicleMissing)
}

/// Which of the listed cars the owner `setup` configures (M02-T13): the one
/// car the account lists (or the one this Hub already holds), the car named
/// by `--vehicle-id`, or every listed car (`--all-vehicles`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerCarSelection {
    Implicit,
    Vehicle(i64),
    All,
}

/// The Owner API client of the owner `setup` discovery: the configured base
/// for the region of the Hub's own pair.
pub(crate) fn owner_discovery_client(
    config: &HubConfig,
    auth: &LegacyAuth,
) -> Result<OwnerApi, CollectorError> {
    Ok(OwnerApi::new(
        config
            .collector
            .owner_api_options_for_region(auth.region())?,
    )?)
}

/// Car discovery of the owner `setup` with the Hub's own login (M02-T13).
/// One bounded products list, sent through the window's egress gate with a
/// permit of its own and strictly parsed; the selection is then applied to
/// that list and the chosen cars are recorded. A failed or malformed list,
/// or a selection the list does not hold, writes nothing. No vehicle-data
/// read, wake or command, and no refresh: `auth` is the pair just loaded.
/// Returns how many cars are configured.
pub(crate) async fn configure_owner_cars(
    store: &HubStore,
    config: &HubConfig,
    client: &OwnerApi,
    auth: &LegacyAuth,
    selection: OwnerCarSelection,
) -> Result<usize, CollectorError> {
    if store.database_path() != config.data_dir.join("hub.sqlite") {
        return Err(CollectorError::NativeSetupStoreMismatch);
    }
    let data_dir = &config.data_dir;
    match selection {
        OwnerCarSelection::All => setup_native_vehicles_with_client(store, data_dir, client, auth)
            .await
            .map(|report| report.vehicles.len()),
        OwnerCarSelection::Vehicle(vehicle_id) => {
            setup_native_vehicle_with_client(store, data_dir, client, auth, Some(vehicle_id))
                .await
                .map(|_| 1)
        }
        OwnerCarSelection::Implicit => {
            setup_native_vehicle_with_client(store, data_dir, client, auth, None)
                .await
                .map(|_| 1)
        }
    }
}

/// The setup commands' vehicle list (C3 R24, R25): a request of category `state`,
/// counted at completion in a ledger of its own and written before the answer is
/// used, because a setup command has no scheduler tick to carry its count (R27
/// scope: shown, never blocked).
async fn counted_fleet_setup_list(
    store: &HubStore,
    config: &HubConfig,
    client: &FleetApi,
    access_token: &crate::fleet_api::FleetAccessToken,
    refresh_token: &crate::fleet_api::FleetRefreshToken,
) -> Result<Result<Vec<Vehicle>, CollectorError>, CollectorError> {
    let counter = RequestLedger::standalone(store, &config.collector.cadence()?.fleet_policy())?;
    let listed = client.list_vehicles(access_token, refresh_token).await;
    counter.record_fleet_result(RequestCategory::State, &listed);
    counter.flush_to_store(store)?;
    Ok(listed.map_err(Into::into))
}

fn fleet_setup_inventory(
    store: &HubStore,
    discovered: Result<Vec<Vehicle>, CollectorError>,
    selection: OwnerCarSelection,
) -> Result<Vec<Vehicle>, CollectorError> {
    let vehicles = discovered?;
    // Reconciliation retires missing cars, which immediately hides them
    // from configured_tesla_vehicles. Validate the original set first.
    ensure_fleet_inventory_contains_configured(store, &vehicles)?;
    if vehicles.is_empty() {
        return Err(CollectorError::NativeSetupNoVehicles);
    }
    let selected = match selection {
        OwnerCarSelection::All => None,
        OwnerCarSelection::Implicit => Some(select_native_setup_vehicle(vehicles.clone(), None)?),
        OwnerCarSelection::Vehicle(id) => {
            Some(select_native_setup_vehicle(vehicles.clone(), Some(id))?)
        }
    };
    reconcile_complete_provider_inventory(
        store,
        CollectorProvider::Fleet,
        &vehicles,
        MissingVehicles::Retire,
    )?;
    Ok(selected.map_or(vehicles, |vehicle| vec![vehicle]))
}

/// Configure one vehicle from a bounded Fleet OAuth credential object.
/// Discovery is read-only and never wakes a vehicle.
pub async fn setup_fleet_vehicle(
    store: &HubStore,
    config: &HubConfig,
    credentials: &FleetSetupCredentials,
    admission: &crate::hub_user_process::AdmittedUserHub,
    requested_vehicle_id: Option<i64>,
) -> Result<NativeSetupReport, CollectorError> {
    if store.database_path() != config.data_dir.join("hub.sqlite") {
        return Err(CollectorError::NativeSetupStoreMismatch);
    }
    if config.collector.provider != CollectorProvider::Fleet {
        return Err(CollectorError::NativeSetupFleetProviderRequired);
    }
    let client = FleetApi::new(
        credentials.region(),
        Duration::from_secs(config.collector.request_timeout_seconds),
    )?;
    let access_token = credentials.access_token()?;
    let refresh_token = credentials.refresh_token()?;
    admission.assert_sensitive_access()?;
    let mut vehicle = fleet_setup_inventory(
        store,
        counted_fleet_setup_list(store, config, &client, &access_token, &refresh_token).await?,
        requested_vehicle_id.map_or(OwnerCarSelection::Implicit, OwnerCarSelection::Vehicle),
    )?
    .pop()
    .ok_or(CollectorError::NativeSetupNoVehicles)?;
    let existing = store.configured_tesla_vehicles()?;
    if let Some(settings) = configured_settings_for_discovered_vehicle(store, &existing, &vehicle)?
    {
        vehicle.settings = settings;
    }
    vehicle.settings.use_streaming_api = false;
    let selected_vehicle_id =
        i64::try_from(vehicle.id.get()).map_err(|_| CollectorError::NativeSetupVehicleIdInvalid)?;
    let display_name = vehicle.display_name.clone();
    let cursor_key = crate::legacy_owner_credentials::load_or_create_cursor_key(&config.data_dir)
        .map_err(|error| {
        CollectorError::Credential(CredentialError::SourceDbCredentialFile(error))
    })?;
    let report = finish_collection_for_provider(
        store,
        &cursor_key,
        &ManualCollection {
            vehicles: vec![vehicle],
            snapshots: Vec::new(),
            failures: Vec::new(),
        },
        CollectorProvider::Fleet,
    )
    .await?;
    Ok(NativeSetupReport {
        selected_vehicle_id,
        display_name,
        snapshots_published: report.snapshots_published,
    })
}

/// Configure every vehicle returned by one Fleet account without waking any.
pub async fn setup_fleet_vehicles(
    store: &HubStore,
    config: &HubConfig,
    credentials: &FleetSetupCredentials,
    admission: &crate::hub_user_process::AdmittedUserHub,
) -> Result<NativeSetupBatchReport, CollectorError> {
    if store.database_path() != config.data_dir.join("hub.sqlite") {
        return Err(CollectorError::NativeSetupStoreMismatch);
    }
    if config.collector.provider != CollectorProvider::Fleet {
        return Err(CollectorError::NativeSetupFleetProviderRequired);
    }
    let client = FleetApi::new(
        credentials.region(),
        Duration::from_secs(config.collector.request_timeout_seconds),
    )?;
    let access_token = credentials.access_token()?;
    let refresh_token = credentials.refresh_token()?;
    admission.assert_sensitive_access()?;
    let mut vehicles = fleet_setup_inventory(
        store,
        counted_fleet_setup_list(store, config, &client, &access_token, &refresh_token).await?,
        OwnerCarSelection::All,
    )?;
    vehicles.sort_by_key(|vehicle| vehicle.id);
    vehicles.dedup_by_key(|vehicle| vehicle.id);
    let existing = store.configured_tesla_vehicles()?;
    for vehicle in &mut vehicles {
        if let Some(settings) =
            configured_settings_for_discovered_vehicle(store, &existing, vehicle)?
        {
            vehicle.settings = settings;
        }
        vehicle.settings.use_streaming_api = false;
    }
    let configured = vehicles
        .iter()
        .map(|vehicle| {
            i64::try_from(vehicle.id.get())
                .map(|vehicle_id| NativeSetupVehicle {
                    vehicle_id,
                    display_name: vehicle.display_name.clone(),
                })
                .map_err(|_| CollectorError::NativeSetupVehicleIdInvalid)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let cursor_key = crate::legacy_owner_credentials::load_or_create_cursor_key(&config.data_dir)
        .map_err(|error| {
        CollectorError::Credential(CredentialError::SourceDbCredentialFile(error))
    })?;
    let report = finish_collection_for_provider(
        store,
        &cursor_key,
        &ManualCollection {
            vehicles,
            snapshots: Vec::new(),
            failures: Vec::new(),
        },
        CollectorProvider::Fleet,
    )
    .await?;
    Ok(NativeSetupBatchReport {
        vehicles: configured,
        snapshots_published: report.snapshots_published,
    })
}

fn configured_settings_for_discovered_vehicle(
    store: &HubStore,
    configured: &[(Uuid, i64, crate::hub_pack::ProjectionCarSettings)],
    discovered: &Vehicle,
) -> Result<Option<crate::hub_pack::ProjectionCarSettings>, CollectorError> {
    let mut matched = None;
    for (hub_vehicle_id, configured_eid, settings) in configured {
        let (_, configured_vin) = store
            .configured_tesla_vehicle_identity(*hub_vehicle_id)?
            .ok_or(StoreError::LineageCatalogConflict)?;
        let identity_matches = *configured_eid as u64 == discovered.id.get()
            || configured_vin
                .as_deref()
                .filter(|vin| !vin.is_empty())
                .is_some_and(|vin| vin.eq_ignore_ascii_case(&discovered.vin));
        if identity_matches {
            if matched.is_some() {
                return Err(CollectorError::FleetSetupInventoryMismatch);
            }
            matched = Some(settings.clone());
        }
    }
    Ok(matched)
}

fn configured_identity_matches_discovered_vehicle(
    store: &HubStore,
    hub_vehicle_id: Uuid,
    configured_eid: i64,
    discovered: &Vehicle,
) -> Result<bool, CollectorError> {
    let (_, configured_vin) = store
        .configured_tesla_vehicle_identity(hub_vehicle_id)?
        .ok_or(StoreError::LineageCatalogConflict)?;
    Ok(configured_eid as u64 == discovered.id.get()
        || configured_vin
            .as_deref()
            .filter(|vin| !vin.is_empty())
            .is_some_and(|vin| vin.eq_ignore_ascii_case(&discovered.vin)))
}

/// A complete provider inventory must map each existing Hub identity to at
/// most one discovered vehicle, and each discovered vehicle to at most one
/// Hub identity. Validate before authoritative inventory reconciliation so an
/// ambiguous EID/VIN response cannot retire or reactivate durable identities.
fn ensure_provider_inventory_identity_mapping_is_unambiguous(
    store: &HubStore,
    configured: &[(Uuid, i64, crate::hub_pack::ProjectionCarSettings)],
    discovered: &[Vehicle],
) -> Result<(), CollectorError> {
    let mut matched_discovered = HashSet::new();
    for (hub_vehicle_id, configured_eid, _) in configured {
        let mut matches = Vec::new();
        for (index, vehicle) in discovered.iter().enumerate() {
            if configured_identity_matches_discovered_vehicle(
                store,
                *hub_vehicle_id,
                *configured_eid,
                vehicle,
            )? {
                matches.push(index);
            }
        }
        if matches.len() > 1
            || matches
                .first()
                .is_some_and(|index| !matched_discovered.insert(*index))
        {
            return Err(CollectorError::FleetSetupInventoryMismatch);
        }
    }
    Ok(())
}

fn implicit_setup_vehicle_id(
    store: &HubStore,
    configured: &[(Uuid, i64, crate::hub_pack::ProjectionCarSettings)],
    discovered: &[Vehicle],
) -> Result<Option<i64>, CollectorError> {
    let Some((hub_vehicle_id, configured_eid, _)) = configured.first() else {
        return Ok(None);
    };
    if configured.len() != 1 {
        return Ok(None);
    }
    for vehicle in discovered {
        if configured_identity_matches_discovered_vehicle(
            store,
            *hub_vehicle_id,
            *configured_eid,
            vehicle,
        )? {
            return i64::try_from(vehicle.id.get())
                .map(Some)
                .map_err(|_| CollectorError::NativeSetupVehicleIdInvalid);
        }
    }
    Ok(Some(*configured_eid))
}

fn ensure_fleet_inventory_contains_configured(
    store: &HubStore,
    discovered: &[Vehicle],
) -> Result<(), CollectorError> {
    let mut matched_discovered = HashSet::new();
    for (hub_vehicle_id, configured_eid, _) in store.configured_tesla_vehicles()? {
        let (_, configured_vin) = store
            .configured_tesla_vehicle_identity(hub_vehicle_id)?
            .ok_or(StoreError::LineageCatalogConflict)?;
        let matches = discovered
            .iter()
            .enumerate()
            .filter_map(|(index, vehicle)| {
                (vehicle.id.get() == configured_eid as u64
                    || configured_vin
                        .as_deref()
                        .filter(|vin| !vin.is_empty())
                        .is_some_and(|vin| vin.eq_ignore_ascii_case(&vehicle.vin)))
                .then_some(index)
            })
            .collect::<Vec<_>>();
        if matches.len() != 1 || !matched_discovered.insert(matches[0]) {
            return Err(CollectorError::FleetSetupInventoryMismatch);
        }
    }
    Ok(())
}

/// Refusal shared by the command line and historic resident clients.
pub const VEHICLE_COMMANDS_NOT_OFFERED: &str =
    "Tesatlas Hub reads vehicle data and does not send vehicle commands";

/// The product rule (M09-T19 ruling 2): the Fleet API is used for polling
/// only. Configuration admission refuses `[collector.fleet_telemetry]`; this
/// is the same refusal at the telemetry maintenance loop's only start and
/// before its configuration send, should a configuration ever carry the
/// table past admission.
fn refuse_fleet_telemetry() -> Result<(), CollectorError> {
    Err(ConfigError::FleetTelemetryNotOffered.into())
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyVehicleActionReport {
    pub provider: CollectorProvider,
    pub hub_vehicle_id: Uuid,
    pub tesla_eid: i64,
    pub action: LegacyVehicleAction,
    pub result: LegacyVehicleActionResult,
    pub audit_receipt_id: i64,
}

const RESIDENT_CONTROL_PROTOCOL: u8 = 1;
const RESIDENT_CONTROL_REQUEST_BYTES: u64 = 8 * 1024;
#[cfg(test)]
const RESIDENT_CONTROL_RESPONSE_BYTES: u64 = 16 * 1024;
const RESIDENT_CONTROL_IO_TIMEOUT: Duration = Duration::from_secs(30);
const RESIDENT_CONTROL_SOCKET_NAME: &str = ".vehicle-control.sock";
/// The wait after a failed `accept`: long enough that a lasting fault does not spin.
const RESIDENT_CONTROL_ACCEPT_RETRY: Duration = Duration::from_secs(1);

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ResidentVehicleActionRequest {
    protocol: u8,
    hub_vehicle_id: Uuid,
    action: LegacyVehicleAction,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ResidentVehicleActionFailure {
    CommandsNotOffered,
    NotPermitted,
    WindowClosed,
    UnknownAction,
    InvalidRequest,
    VehicleMissing,
    AuthenticationRejected,
    ProviderRejected,
    AuditUnavailable,
    OutcomeAmbiguous,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum ResidentVehicleActionResponse {
    Ok { report: LegacyVehicleActionReport },
    Error {
        code: ResidentVehicleActionFailure,
        /// The audit receipt of a send whose outcome is unknown.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        audit_receipt_id: Option<i64>,
    },
}

impl ResidentVehicleActionResponse {
    fn refusal(code: ResidentVehicleActionFailure) -> Self {
        Self::Error {
            code,
            audit_receipt_id: None,
        }
    }
}

#[derive(Debug, Error)]
pub enum ResidentVehicleActionError {
    #[error("{}", VEHICLE_COMMANDS_NOT_OFFERED)]
    CommandsNotOffered,
    #[error("the vehicle action is not permitted")]
    NotPermitted,
    #[error("the collection window is closed")]
    WindowClosed,
    #[error("the vehicle action is not known to the running Hub")]
    UnknownAction,
    #[error("resident Hub vehicle-control service is unavailable")]
    Unavailable,
    #[error("resident Hub vehicle-control request timed out; the action may have been sent, do not repeat it")]
    Timeout,
    #[error("resident Hub vehicle-control protocol failed")]
    Protocol,
    #[error("vehicle command target is not configured")]
    VehicleMissing,
    #[error("resident Hub credentials rejected the vehicle command")]
    AuthenticationRejected,
    #[error("vehicle provider rejected the command")]
    ProviderRejected,
    #[error("vehicle command audit is unavailable")]
    AuditUnavailable,
    #[error("{}", outcome_ambiguous_text(*audit_receipt_id))]
    OutcomeAmbiguous { audit_receipt_id: Option<i64> },
}

/// The line of a send whose outcome is not known, naming its audit receipt
/// when the service reported one.
fn outcome_ambiguous_text(audit_receipt_id: Option<i64>) -> String {
    match audit_receipt_id {
        Some(id) => format!(
            "vehicle command outcome is unknown: it may have been sent (audit receipt {id}); do not repeat it"
        ),
        None => "vehicle command outcome is unknown: it may have been sent; do not repeat it".to_owned(),
    }
}

/// Whether a running service's vehicle-control socket is present in
/// `data_dir`: a Legacy run binds it only while it holds an Open collection
/// window and removes it when the run ends (DEC-246). A socket left by a run
/// that ended abruptly is present but refuses the connection, which the
/// request reports as unavailable.
pub fn resident_vehicle_control_present(data_dir: &Path) -> bool {
    std::fs::symlink_metadata(data_dir.join(RESIDENT_CONTROL_SOCKET_NAME))
        .is_ok_and(|metadata| metadata.file_type().is_socket())
}

/// Retain the library entry point without contacting older resident services.
pub async fn request_resident_vehicle_action(
    _data_dir: &Path,
    _hub_vehicle_id: Uuid,
    _action: LegacyVehicleAction,
) -> Result<LegacyVehicleActionReport, ResidentVehicleActionError> {
    Err(ResidentVehicleActionError::CommandsNotOffered)
}

#[cfg(test)]
async fn send_legacy_resident_request(
    data_dir: &Path,
    hub_vehicle_id: Uuid,
    action: LegacyVehicleAction,
) -> Result<LegacyVehicleActionReport, ResidentVehicleActionError> {
    let request = ResidentVehicleActionRequest {
        protocol: RESIDENT_CONTROL_PROTOCOL,
        hub_vehicle_id,
        action,
    };
    let request = serde_json::to_vec(&request).map_err(|_| ResidentVehicleActionError::Protocol)?;
    if request.len() as u64 > RESIDENT_CONTROL_REQUEST_BYTES {
        return Err(ResidentVehicleActionError::Protocol);
    }
    let path = data_dir.join(RESIDENT_CONTROL_SOCKET_NAME);
    let response = tokio::time::timeout(RESIDENT_CONTROL_IO_TIMEOUT, async move {
        let mut socket = UnixStream::connect(path)
            .await
            .map_err(|_| ResidentVehicleActionError::Unavailable)?;
        socket
            .write_all(&request)
            .await
            .map_err(|_| ResidentVehicleActionError::Unavailable)?;
        socket
            .shutdown()
            .await
            .map_err(|_| ResidentVehicleActionError::Unavailable)?;
        let mut response = Vec::new();
        (&mut socket)
            .take(RESIDENT_CONTROL_RESPONSE_BYTES + 1)
            .read_to_end(&mut response)
            .await
            .map_err(|_| ResidentVehicleActionError::Protocol)?;
        if response.len() as u64 > RESIDENT_CONTROL_RESPONSE_BYTES {
            return Err(ResidentVehicleActionError::Protocol);
        }
        serde_json::from_slice::<ResidentVehicleActionResponse>(&response)
            .map_err(|_| ResidentVehicleActionError::Protocol)
    })
    .await
    .map_err(|_| ResidentVehicleActionError::Timeout)??;

    match response {
        ResidentVehicleActionResponse::Ok { report } => Ok(report),
        ResidentVehicleActionResponse::Error {
            code,
            audit_receipt_id,
        } => Err(match code {
            ResidentVehicleActionFailure::CommandsNotOffered => ResidentVehicleActionError::CommandsNotOffered,
            ResidentVehicleActionFailure::NotPermitted => ResidentVehicleActionError::NotPermitted,
            ResidentVehicleActionFailure::WindowClosed => ResidentVehicleActionError::WindowClosed,
            ResidentVehicleActionFailure::UnknownAction => ResidentVehicleActionError::UnknownAction,
            ResidentVehicleActionFailure::InvalidRequest => ResidentVehicleActionError::Protocol,
            ResidentVehicleActionFailure::VehicleMissing => {
                ResidentVehicleActionError::VehicleMissing
            }
            ResidentVehicleActionFailure::AuthenticationRejected => {
                ResidentVehicleActionError::AuthenticationRejected
            }
            ResidentVehicleActionFailure::ProviderRejected => {
                ResidentVehicleActionError::ProviderRejected
            }
            ResidentVehicleActionFailure::AuditUnavailable => {
                ResidentVehicleActionError::AuditUnavailable
            }
            ResidentVehicleActionFailure::OutcomeAmbiguous => {
                ResidentVehicleActionError::OutcomeAmbiguous { audit_receipt_id }
            }
        }),
    }
}

struct ResidentControlSocket {
    listener: UnixListener,
    path: PathBuf,
    device: u64,
    inode: u64,
}

impl ResidentControlSocket {
    fn bind(data_dir: &Path) -> Result<Self, CollectorError> {
        let path = data_dir.join(RESIDENT_CONTROL_SOCKET_NAME);
        match std::fs::symlink_metadata(&path) {
            Ok(metadata)
                if metadata.file_type().is_socket()
                    && metadata.uid() == rustix::process::getuid().as_raw()
                    && metadata.nlink() == 1 =>
            {
                std::fs::remove_file(&path).map_err(|_| CollectorError::ResidentControlSocket)?;
            }
            Ok(_) => return Err(CollectorError::ResidentControlSocket),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(CollectorError::ResidentControlSocket),
        }
        let listener =
            UnixListener::bind(&path).map_err(|_| CollectorError::ResidentControlSocket)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .map_err(|_| CollectorError::ResidentControlSocket)?;
        let metadata =
            std::fs::symlink_metadata(&path).map_err(|_| CollectorError::ResidentControlSocket)?;
        if !metadata.file_type().is_socket()
            || metadata.uid() != rustix::process::getuid().as_raw()
            || metadata.nlink() != 1
            || metadata.mode() & 0o777 != 0o600
        {
            return Err(CollectorError::ResidentControlSocket);
        }
        Ok(Self {
            listener,
            path,
            device: metadata.dev(),
            inode: metadata.ino(),
        })
    }

    /// [`Self::bind`] for a supervised run. The socket only tells a client that
    /// commands are not offered, so a run whose path is taken records without it.
    fn bind_for_run(data_dir: &Path) -> Option<Self> {
        match Self::bind(data_dir) {
            Ok(socket) => Some(socket),
            Err(_) => {
                tracing::warn!(
                    "the vehicle-control socket could not be opened; collection runs without it"
                );
                None
            }
        }
    }

    /// Keep the historic Unix protocol available for explicit refusals. The
    /// socket has no access to a provider client, credentials or catalogue. It never
    /// ends by itself: a failed `accept` (a shortage of file descriptors) must not
    /// stop the collection that runs beside it.
    async fn serve_refusals(self) -> Result<(), CollectorError> {
        loop {
            let Ok((mut socket, _)) = self.listener.accept().await else {
                sleep(RESIDENT_CONTROL_ACCEPT_RETRY).await;
                continue;
            };
            let code = match tokio::time::timeout(
                RESIDENT_CONTROL_IO_TIMEOUT,
                read_resident_vehicle_action_request(&mut socket),
            )
            .await
            {
                Ok(Ok(_)) => ResidentVehicleActionFailure::CommandsNotOffered,
                Ok(Err(ResidentRequestRefusal::UnknownAction)) => {
                    ResidentVehicleActionFailure::UnknownAction
                }
                _ => ResidentVehicleActionFailure::InvalidRequest,
            };
            let Ok(response) = serde_json::to_vec(&ResidentVehicleActionResponse::refusal(code))
            else {
                continue;
            };
            let _ = socket.write_all(&response).await;
            let _ = socket.shutdown().await;
        }
    }
}

impl Drop for ResidentControlSocket {
    fn drop(&mut self) {
        let removable = std::fs::symlink_metadata(&self.path).is_ok_and(|metadata| {
            metadata.file_type().is_socket()
                && metadata.uid() == rustix::process::getuid().as_raw()
                && metadata.nlink() == 1
                && metadata.dev() == self.device
                && metadata.ino() == self.inode
        });
        if removable {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Why a control request was not read as an action.
#[derive(Debug, PartialEq, Eq)]
enum ResidentRequestRefusal {
    /// A well-formed request of this protocol whose action the service does
    /// not know (DEC-246: refused with its own line, never sent).
    UnknownAction,
    /// Anything else: unreadable, oversized, malformed or another protocol.
    Invalid,
}

/// The shape of a request whose action is not checked, used only to tell an
/// unknown action apart from a malformed request.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResidentVehicleActionEnvelope {
    protocol: u8,
    #[serde(rename = "hub_vehicle_id")]
    _hub_vehicle_id: Uuid,
    #[serde(rename = "action")]
    _action: Value,
}

fn parse_resident_vehicle_action_request(
    request: &[u8],
) -> Result<ResidentVehicleActionRequest, ResidentRequestRefusal> {
    match serde_json::from_slice::<ResidentVehicleActionRequest>(request) {
        Ok(request) if request.protocol == RESIDENT_CONTROL_PROTOCOL => Ok(request),
        Ok(_) => Err(ResidentRequestRefusal::Invalid),
        Err(_) => match serde_json::from_slice::<ResidentVehicleActionEnvelope>(request) {
            Ok(envelope) if envelope.protocol == RESIDENT_CONTROL_PROTOCOL => {
                Err(ResidentRequestRefusal::UnknownAction)
            }
            _ => Err(ResidentRequestRefusal::Invalid),
        },
    }
}

async fn read_resident_vehicle_action_request(
    socket: &mut UnixStream,
) -> Result<ResidentVehicleActionRequest, ResidentRequestRefusal> {
    let mut request = Vec::new();
    socket
        .take(RESIDENT_CONTROL_REQUEST_BYTES + 1)
        .read_to_end(&mut request)
        .await
        .map_err(|_| ResidentRequestRefusal::Invalid)?;
    if request.len() as u64 > RESIDENT_CONTROL_REQUEST_BYTES {
        return Err(ResidentRequestRefusal::Invalid);
    }
    parse_resident_vehicle_action_request(&request)
}

async fn setup_native_vehicle_with_client(
    store: &HubStore,
    data_dir: &std::path::Path,
    client: &OwnerApi,
    auth: &LegacyAuth,
    requested_vehicle_id: Option<i64>,
) -> Result<NativeSetupReport, CollectorError> {
    let existing_before_reconciliation = store.configured_tesla_vehicles()?;
    let discovered = client
        .list_vehicles_with_legacy_auth_once(auth)
        .await
        .map_err(CollectorError::from)?;
    ensure_provider_inventory_identity_mapping_is_unambiguous(
        store,
        &existing_before_reconciliation,
        &discovered,
    )?;
    let effective_vehicle_id = match requested_vehicle_id {
        Some(requested) => Some(requested),
        None => implicit_setup_vehicle_id(
            store,
            &existing_before_reconciliation,
            &discovered,
        )?,
    };
    let selected_before_reconciliation =
        select_native_setup_vehicle(discovered.clone(), effective_vehicle_id)?;
    let restored_settings = configured_settings_for_discovered_vehicle(
        store,
        &existing_before_reconciliation,
        &selected_before_reconciliation,
    )?;
    let vehicles = accept_complete_provider_inventory(
        store,
        CollectorProvider::Legacy,
        Ok(discovered),
    )?;
    let mut vehicle = select_native_setup_vehicle(vehicles, effective_vehicle_id)?;
    let selected_vehicle_id =
        i64::try_from(vehicle.id.get()).map_err(|_| CollectorError::NativeSetupVehicleIdInvalid)?;

    if let Some(settings) = restored_settings {
        vehicle.settings = settings;
    }

    let display_name = vehicle.display_name.clone();
    let cursor_key =
        crate::legacy_owner_credentials::load_or_create_cursor_key(data_dir).map_err(|error| {
            CollectorError::Credential(CredentialError::SourceDbCredentialFile(error))
        })?;
    let report = finish_collection(
        store,
        &cursor_key,
        &ManualCollection {
            vehicles: vec![vehicle],
            snapshots: Vec::new(),
            failures: Vec::new(),
        },
    )
    .await?;

    Ok(NativeSetupReport {
        selected_vehicle_id,
        display_name,
        snapshots_published: report.snapshots_published,
    })
}

async fn setup_native_vehicles_with_client(
    store: &HubStore,
    data_dir: &Path,
    client: &OwnerApi,
    auth: &LegacyAuth,
) -> Result<NativeSetupBatchReport, CollectorError> {
    let existing = store.configured_tesla_vehicles()?;
    let mut discovered = client
        .list_vehicles_with_legacy_auth_once(auth)
        .await
        .map_err(CollectorError::from)?;
    ensure_provider_inventory_identity_mapping_is_unambiguous(store, &existing, &discovered)?;
    for vehicle in &mut discovered {
        if let Some(settings) =
            configured_settings_for_discovered_vehicle(store, &existing, vehicle)?
        {
            vehicle.settings = settings;
        }
    }
    let mut vehicles = accept_complete_provider_inventory(
        store,
        CollectorProvider::Legacy,
        Ok(discovered),
    )?;
    if vehicles.is_empty() {
        return Err(CollectorError::NativeSetupNoVehicles);
    }
    vehicles.sort_by_key(|vehicle| vehicle.id);
    vehicles.dedup_by_key(|vehicle| vehicle.id);
    let configured = vehicles
        .iter()
        .map(|vehicle| {
            i64::try_from(vehicle.id.get())
                .map(|vehicle_id| NativeSetupVehicle {
                    vehicle_id,
                    display_name: vehicle.display_name.clone(),
                })
                .map_err(|_| CollectorError::NativeSetupVehicleIdInvalid)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let cursor_key =
        crate::legacy_owner_credentials::load_or_create_cursor_key(data_dir).map_err(|error| {
            CollectorError::Credential(CredentialError::SourceDbCredentialFile(error))
        })?;
    let report = finish_collection(
        store,
        &cursor_key,
        &ManualCollection {
            vehicles,
            snapshots: Vec::new(),
            failures: Vec::new(),
        },
    )
    .await?;
    Ok(NativeSetupBatchReport {
        vehicles: configured,
        snapshots_published: report.snapshots_published,
    })
}

fn select_native_setup_vehicle(
    mut vehicles: Vec<Vehicle>,
    requested_vehicle_id: Option<i64>,
) -> Result<Vehicle, CollectorError> {
    if vehicles.is_empty() {
        return Err(CollectorError::NativeSetupNoVehicles);
    }
    if let Some(requested_vehicle_id) = requested_vehicle_id {
        let requested = u64::try_from(requested_vehicle_id)
            .ok()
            .filter(|id| *id > 0)
            .ok_or(CollectorError::NativeSetupVehicleIdInvalid)?;
        return vehicles
            .into_iter()
            .find(|vehicle| vehicle.id.get() == requested)
            .ok_or(CollectorError::NativeSetupVehicleNotFound(
                requested_vehicle_id,
            ));
    }
    if vehicles.len() != 1 {
        return Err(CollectorError::NativeSetupVehicleSelectionRequired {
            discovered: vehicles.len(),
        });
    }
    Ok(vehicles.pop().expect("one discovered vehicle"))
}

struct TerrainWorker {
    status: watch::Receiver<TerrainStatus>,
    logged_phase: Option<(terrain_worker::TerrainWorkerPhase, Option<&'static str>)>,
    wake: mpsc::Sender<()>,
    initialized: Option<oneshot::Receiver<Result<(), CollectorError>>>,
    start: Option<oneshot::Sender<()>>,
    stop: Option<oneshot::Sender<()>>,
    task: JoinHandle<Result<(), CollectorError>>,
}

impl TerrainWorker {
    async fn wait_until_initialized(&mut self) -> Result<(), CollectorError> {
        self.initialized
            .take()
            .ok_or(CollectorError::TerrainWorkerStartup)?
            .await
            .map_err(|_| CollectorError::TerrainWorkerStartup)?
    }

    fn start(&mut self) -> Result<(), CollectorError> {
        self.start
            .take()
            .ok_or(CollectorError::TerrainWorkerTask)?
            .send(())
            .map_err(|_| CollectorError::TerrainWorkerTask)
    }

    /// C9 R63: keep the last logged phase across cancelled supervisor waits.
    fn log_status_phase(&mut self) {
        let status = self.status.borrow();
        let phase = (status.state.clone(), status.last_error_code);
        if self.logged_phase.as_ref() != Some(&phase) {
            terrain_worker::log_phase(&status);
            self.logged_phase = Some(phase);
        }
    }

    async fn wait_until_exit(&mut self) -> Result<(), CollectorError> {
        self.log_status_phase();
        loop {
            tokio::select! {
                result = &mut self.task => return result.map_err(|_| CollectorError::TerrainWorkerTask)?,
                changed = self.status.changed() => {
                    if changed.is_err() {
                        return (&mut self.task).await.map_err(|_| CollectorError::TerrainWorkerTask)?;
                    }
                    self.log_status_phase();
                }
            }
        }
    }

    async fn shutdown(mut self, already_finished: bool) -> Result<(), CollectorError> {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if already_finished {
            return Ok(());
        }
        self.wait_until_exit().await
    }
}

impl Drop for TerrainWorker {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        self.task.abort();
    }
}
