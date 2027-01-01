// SPDX-License-Identifier: AGPL-3.0-only

// I9 golden replay corpus: a safety net for recorder and import changes.
//
// Every scenario under tests/fixtures/replay/<name>/ is a synthetic source
// database (base.sql, then the scenario's source.sql and its step-N.sql
// changes) and the Hub outputs expected after each step (expected.json): per
// car, the read model's row counts and digest, and the rows and digest of the
// mirror a 1.4 App holds (a client that bootstrapped at the first step and
// followed every head, and a fresh client, which must agree), with the pack
// provenance the head names. The first step is the first import; each later
// step changes the source and runs the history refresh the service runs. The
// always_on scenario then takes the source over and collects as the Hub.
//
// One entry point, replay_corpus, needs a disposable PostgreSQL server, which
// `scripts/test-history-postgres.sh replay_corpus` starts and removes:
// TESATLAS_HUB_W07_TEST_SOURCE (the fixture_reader URL of database
// source_fixture) and TESATLAS_HUB_W07_TEST_SOCKET (the socket directory where
// fixture_owner connects without a password). It recreates source_fixture for
// every scenario. TESATLAS_HUB_REPLAY_BLESS=1 writes expected.json instead of
// comparing (review the diff before committing it).

use std::collections::BTreeMap;
use std::sync::Arc;

use super::*;
use crate::collection::window::{
    EgressGate, ManualClock, ManualProbe, MemoryAnchor, NoHighWater, Phase, WindowConfig,
    WindowController, WindowDeps,
};
use crate::db::hub_ids::HUB_ID_BASE;
use crate::hub_pack::{
    ProjectionCharge, ProjectionChargeSample, ProjectionDrive, ProjectionPosition,
};
use rusqlite::{Connection, params};
use uuid::Uuid;

const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/replay");
const SCHEMA_SQL: &str = include_str!("../../../../fixtures/history-recorder/schema.sql");
const PROFILE_1_4: &str = "hub-sync-v1@1.4.0";
const IMPORTED_AT_MS: i64 = 1_800_000_000_000;
const MINUTE: i64 = 60_000;
/// The always_on take-over: 1 December 2026 12:30 UTC.
const TAKEOVER_MS: i64 = 1_796_128_200_000;
/// Strings the raw_and_provenance scenario plants where the Hub must not read.
const RAW_SENTINEL: &str = "replay-raw-sentinel";

/// The ten replay scenarios of I9 and the always-on recorder scenario, with
/// the cars each imports (each its own vehicle in one store).
const SCENARIOS: &[(&str, &[i64])] = &[
    ("normal_day", &[101]),
    ("outage_replay", &[101]),
    ("rewritten_drives", &[101]),
    ("renumbered_ids", &[101]),
    ("deleted_drive", &[101]),
    ("raw_and_provenance", &[101]),
    ("manual_trip", &[101]),
    ("broken_drive_192_day", &[101]),
    ("open_drive", &[101]),
    ("two_cars", &[101, 202]),
    ("always_on", &[101]),
];

/// Run after every source file: each drive starts and (once closed) ends at
/// its first and last position, as the recorder links them.
const LINK_SQL: &str = "
    UPDATE public.drives AS drive SET
        start_position_id = (SELECT position.id FROM public.positions AS position
                             WHERE position.drive_id = drive.id ORDER BY position.date, position.id LIMIT 1),
        end_position_id = CASE WHEN drive.end_date IS NULL THEN NULL ELSE
                              (SELECT position.id FROM public.positions AS position WHERE position.drive_id = drive.id
                               ORDER BY position.date DESC, position.id DESC LIMIT 1) END";

/// The reader sees the twelve history tables only (reader-role.sql).
const GRANT_SQL: &str = "
    REVOKE ALL ON ALL TABLES IN SCHEMA public FROM fixture_reader;
    GRANT USAGE ON SCHEMA public TO fixture_reader;
    GRANT SELECT ON
        public.schema_migrations, public.settings, public.car_settings, public.cars,
        public.addresses, public.geofences, public.states, public.drives, public.positions,
        public.charging_processes, public.charges, public.updates
    TO fixture_reader";

fn replay_limits() -> SourceDbReadLimits {
    SourceDbReadLimits {
        maximum_rows: 2_000_000,
        maximum_stage_bytes: 2 * 1024 * 1024 * 1024,
        minimum_free_bytes: 0,
        ..SourceDbReadLimits::default()
    }
}

fn replay_request(car: i64) -> SourceDbImportRequest {
    SourceDbImportRequest {
        new_import_source: false,
        source_key: "replay-corpus".into(),
        scope: SourceDbImportScope::Selected(car),
        imported_at_ms: IMPORTED_AT_MS,
    }
}

/// The disposable PostgreSQL server of the harness.
struct Server {
    runtime: tokio::runtime::Runtime,
    source: ReadOnlySource,
    password: SourceDbPassword,
    socket: String,
}

impl Server {
    fn from_env() -> Self {
        let source = ReadOnlySource::parse(
            &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
        )
        .expect("credential-free fixture source")
        .require_history_role();
        assert_eq!(source.user(), Some("fixture_reader"));
        assert_eq!(source.database_name(), "source_fixture");
        Self {
            runtime: tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("runtime"),
            source,
            password: SourceDbPassword::from_bytes(b"fixture-password")
                .expect("synthetic password"),
            socket: std::env::var("TESATLAS_HUB_W07_TEST_SOCKET").expect("fixture owner socket"),
        }
    }

    async fn owner(&self, database: &str) -> tokio_postgres::Client {
        let (client, connection) = tokio_postgres::Config::new()
            .host_path(&self.socket)
            .port(self.source.port())
            .dbname(database)
            .user("fixture_owner")
            .connect(tokio_postgres::NoTls)
            .await
            .expect("disposable fixture owner");
        tokio::spawn(connection);
        client
    }

    /// A new source_fixture database holding the scenario's source.
    fn load(&self, scenario: &str) {
        self.runtime.block_on(async {
            let admin = self.owner("postgres").await;
            admin
                .batch_execute("DROP DATABASE IF EXISTS source_fixture WITH (FORCE)")
                .await
                .expect("old source database dropped");
            admin
                .batch_execute("CREATE DATABASE source_fixture")
                .await
                .expect("fresh source database");
            let owner = self.owner("source_fixture").await;
            owner
                .batch_execute(SCHEMA_SQL)
                .await
                .expect("source schema");
            for file in ["base.sql".to_owned(), format!("{scenario}/source.sql")] {
                let sql =
                    std::fs::read_to_string(format!("{CORPUS}/{file}")).expect("scenario source");
                apply(&owner, &file, &sql).await;
            }
            owner.batch_execute(GRANT_SQL).await.expect("reader grants");
        });
    }

    /// Applies one step file of the scenario to the source.
    fn change(&self, file: &str) {
        let sql = std::fs::read_to_string(format!("{CORPUS}/{file}")).expect("scenario step");
        self.runtime.block_on(async {
            let owner = self.owner("source_fixture").await;
            apply(&owner, file, &sql).await;
        });
    }
}

async fn apply(owner: &tokio_postgres::Client, file: &str, sql: &str) {
    owner
        .batch_execute(&format!("BEGIN; {sql}; {LINK_SQL}; COMMIT;"))
        .await
        .unwrap_or_else(|error| panic!("{file}: {error:?}"));
}

/// A string with every UUID replaced, so digests do not depend on the
/// identifiers a fresh store generates.
fn without_uuids(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if rest.len() >= 36 && rest.is_char_boundary(36) && Uuid::parse_str(&rest[..36]).is_ok() {
            out.push_str("<uuid>");
            rest = &rest[36..];
        } else {
            let next = rest.chars().next().expect("non-empty");
            out.push(next);
            rest = &rest[next.len_utf8()..];
        }
    }
    out
}

fn normalised(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::String(text) => serde_json::Value::String(without_uuids(text)),
        serde_json::Value::Array(items) => items.iter().map(normalised).collect(),
        serde_json::Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), normalised(value)))
            .collect(),
        other => other.clone(),
    }
}

fn digest(value: &serde_json::Value) -> String {
    Sha256Digest::of_bytes(&serde_json::to_vec(value).expect("canonical json")).to_string()
}

/// The read model the public JSON API serves, with the totals of the drive
/// routes it serves positions from.
fn replay_read_model(store: &HubStore, vehicle: Uuid) -> serde_json::Value {
    let history = store.materialised_history(vehicle).expect("read model");
    let (route_drives, route_positions) = store.drive_route_totals(vehicle).expect("drive routes");
    normalised(&serde_json::json!({
        "route_drives": route_drives,
        "route_positions": route_positions,
        "car": history.car,
        "drives": history.drives,
        "positions": history.positions,
        "charges": history.charges,
        "charge_samples": history.charge_samples,
        "states": history.states,
        "updates": history.updates,
    }))
}

fn read_model_outputs(model: &serde_json::Value) -> serde_json::Value {
    let count = |kind: &str| model[kind].as_array().map_or(0, Vec::len);
    serde_json::json!({
        "drives": count("drives"),
        "positions": count("positions"),
        "charges": count("charges"),
        "charge_samples": count("charge_samples"),
        "states": count("states"),
        "updates": count("updates"),
        "route_drives": model["route_drives"],
        "route_positions": model["route_positions"],
        "sha256": digest(model),
    })
}

/// The source tables a physical pack carries, as the App mirrors them.
const PACK_TABLES: &[&str] = &[
    "global_settings",
    "car_settings",
    "cars",
    "drives",
    "positions",
    "charging_processes",
    "charges",
    "addresses",
    "geofences",
    "states",
    "updates",
];

/// What a 1.4 client holds of one vehicle: every pack row by table and id,
/// after the removals.
#[derive(Debug, Default, Clone, PartialEq)]
struct ReplayMirror {
    rows: BTreeMap<&'static str, BTreeMap<i64, serde_json::Value>>,
}

impl ReplayMirror {
    fn apply(&mut self, bytes: &[u8]) {
        let sqlite = zstd::stream::decode_all(bytes).expect("pack bytes");
        let temporary = crate::private_tempdir().expect("inspection");
        let file = temporary.path().join("pack.sqlite");
        std::fs::write(&file, sqlite).expect("inspection copy");
        let connection = Connection::open(&file).expect("pack database");
        let present = |table: &str| -> bool {
            connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                    [table],
                    |row| row.get(0),
                )
                .expect("schema")
        };
        for table in PACK_TABLES {
            if !present(table) {
                continue;
            }
            let mut statement = connection
                .prepare(&format!("SELECT * FROM {table}"))
                .expect("rows");
            let names: Vec<String> = statement.column_names().map(str::to_owned).collect();
            let rows = statement
                .query_map([], |row| {
                    let mut object = serde_json::Map::new();
                    for (index, name) in names.iter().enumerate() {
                        let value = match row.get_ref(index)? {
                            rusqlite::types::ValueRef::Null => serde_json::Value::Null,
                            rusqlite::types::ValueRef::Integer(value) => value.into(),
                            rusqlite::types::ValueRef::Real(value) => value.into(),
                            rusqlite::types::ValueRef::Text(text) => {
                                String::from_utf8_lossy(text).into_owned().into()
                            }
                            rusqlite::types::ValueRef::Blob(bytes) => bytes
                                .iter()
                                .map(|byte| format!("{byte:02x}"))
                                .collect::<String>()
                                .into(),
                        };
                        object.insert(name.clone(), value);
                    }
                    Ok(serde_json::Value::Object(object))
                })
                .expect("rows")
                .collect::<Result<Vec<_>, _>>()
                .expect("rows");
            let held = self.rows.entry(table).or_default();
            for row in rows {
                held.insert(row["id"].as_i64().expect("row id"), normalised(&row));
            }
        }
        if present("tombstones") {
            let mut statement = connection
                .prepare("SELECT table_name, entity_id FROM tombstones")
                .expect("tombstones");
            let removed: Vec<(String, i64)> = statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .expect("tombstones")
                .collect::<Result<_, _>>()
                .expect("tombstones");
            for (table, id) in removed {
                if let Some(held) = self.rows.get_mut(table.as_str()) {
                    held.remove(&id);
                }
            }
        }
    }

    fn outputs(&self) -> serde_json::Value {
        let rows = serde_json::to_value(&self.rows).expect("mirror json");
        let count = |table: &str| self.rows.get(table).map_or(0, BTreeMap::len);
        serde_json::json!({
            "drives": count("drives"),
            "positions": count("positions"),
            "charging_processes": count("charging_processes"),
            "charges": count("charges"),
            "states": count("states"),
            "updates": count("updates"),
            "addresses": count("addresses"),
            "geofences": count("geofences"),
            "sha256": digest(&rows),
        })
    }
}

/// The wall clock: pairing tokens are checked against it.
fn now_ms() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock");
    i64::try_from(now.as_millis()).expect("clock")
}

/// A paired 1.4 client's connection to the router.
pub(super) struct App {
    pub(super) app: axum::Router,
    pub(super) bearer: String,
}

impl App {
    pub(super) fn pair(store: &HubStore, cursor_key: &CursorKey) -> Self {
        let invitation = store
            .create_pairing("replay corpus", 0, i64::MAX)
            .expect("pairing");
        let access = store
            .claim_pairing(
                invitation.pairing_id,
                invitation.secret(),
                "replay client",
                now_ms(),
            )
            .expect("claim");
        Self {
            app: crate::server::paired_router(store.clone(), cursor_key),
            bearer: access.access_token.as_bearer().to_owned(),
        }
    }

    fn call(
        &self,
        runtime: &tokio::runtime::Runtime,
        uri: &str,
        body: Option<serde_json::Value>,
    ) -> (u16, Vec<u8>) {
        use http_body_util::BodyExt;
        use tower::ServiceExt;
        let mut request = axum::http::Request::builder()
            .uri(uri)
            .header(
                axum::http::header::AUTHORIZATION,
                format!("Bearer {}", self.bearer),
            )
            .header(crate::server::SYNC_PROFILE_HEADER, PROFILE_1_4)
            .header(crate::server::SUPPORTED_SCHEMAS_HEADER, "2.1,2.2");
        let body = match body {
            Some(value) => {
                request = request
                    .method("POST")
                    .header(axum::http::header::CONTENT_TYPE, "application/json");
                axum::body::Body::from(serde_json::to_vec(&value).expect("request json"))
            }
            None => axum::body::Body::empty(),
        };
        runtime.block_on(async {
            let response = self
                .app
                .clone()
                .oneshot(request.body(body).expect("request"))
                .await
                .expect("response");
            let status = response.status().as_u16();
            let bytes = response
                .into_body()
                .collect()
                .await
                .expect("body")
                .to_bytes()
                .to_vec();
            (status, bytes)
        })
    }

    fn pack(&self, runtime: &tokio::runtime::Runtime, chunk: &serde_json::Value) -> Vec<u8> {
        let digest = chunk["pack"]["sha256"].as_str().expect("pack digest");
        let (status, bytes) = self.call(
            runtime,
            &format!("/v1/packs/sha256/{digest}.sqlite.zst"),
            None,
        );
        assert_eq!(status, 200, "pack {digest} is served");
        assert_eq!(Sha256Digest::of_bytes(&bytes).to_string(), digest);
        bytes
    }
}

/// A 1.4 client of one vehicle: bootstrap by manifest and packs, then
/// changes-since from the head it holds.
struct ReplayClient {
    mirror: ReplayMirror,
    held: crate::db::PendingPhysicalV3Admission,
}

impl ReplayClient {
    fn bootstrap(
        runtime: &tokio::runtime::Runtime,
        app: &App,
        store: &HubStore,
        vehicle: Uuid,
    ) -> Result<Self, String> {
        let (status, raw) = app.call(
            runtime,
            &format!("/v1/vehicles/{vehicle}/sync/manifest"),
            None,
        );
        if status != 200 {
            return Err(format!("manifest {status}"));
        }
        let manifest: serde_json::Value = serde_json::from_slice(&raw).expect("manifest");
        assert_eq!(
            manifest["schema_version"], "2.2",
            "the 1.4 client gets the physical head"
        );
        let held = store
            .pending_physical_v3_admission_for_vehicle(vehicle)
            .expect("head")
            .expect("served head");
        assert_eq!(manifest["receipt_id"], held.receipt_id);
        let mut mirror = ReplayMirror::default();
        for chunk in manifest["chunks"].as_array().expect("chunks") {
            mirror.apply(&app.pack(runtime, chunk));
        }
        Ok(Self { mirror, held })
    }

    /// One changes-since; returns the kind of answer or the refusal.
    fn sync(
        &mut self,
        runtime: &tokio::runtime::Runtime,
        app: &App,
        store: &HubStore,
        cursor_key: &CursorKey,
    ) -> String {
        let held = &self.held;
        let signed = crate::manifest_signing::ManifestSigning::from_cursor_key(cursor_key)
            .signed_physical_manifest_document(held)
            .expect("signed head");
        let (status, raw) = app.call(
            runtime,
            &format!("/v1/vehicles/{}/sync/changes-since", held.vehicle_id),
            Some(serde_json::json!({
                "base_receipt_id": held.receipt_id, "base_manifest_schema": "2.2",
                "from_sequence": held.head_sequence,
                "schema_version_range": {"minimum": "2.2", "maximum": "2.2"},
                "base_manifest_id": held.snapshot_id.to_string(),
                "base_manifest_sha256": Sha256Digest::of_bytes(&signed).to_string(),
                "source": {
                    "installation_id": held.installation_id, "account_id": held.account_id,
                    "vehicle_id": held.vehicle_id, "generation": held.manifest.generation,
                    "selected_car_id": held.selected_car_id,
                },
                "accepted_changed_set_formats": ["teslatlas-physical-v3-delta-v1"],
            })),
        );
        let answer: serde_json::Value = serde_json::from_slice(&raw).unwrap_or_default();
        let vehicle = held.vehicle_id;
        let current = || {
            store
                .pending_physical_v3_admission_for_vehicle(vehicle)
                .expect("head")
                .expect("served head")
        };
        match (status, answer["kind"].as_str()) {
            (200, Some("no_op")) => "no_op".to_owned(),
            (200, Some("physical_changed_set")) => {
                let target = current();
                assert_eq!(answer["target"]["receipt_id"], target.receipt_id);
                for chunk in answer["chunks"].as_array().expect("chunks") {
                    self.mirror.apply(&app.pack(runtime, chunk));
                }
                self.held = target;
                "physical_changed_set".to_owned()
            }
            (409, Some("rebase_required")) => {
                let target = current();
                let mut mirror = ReplayMirror::default();
                for chunk in answer["replacement"]["chunks"].as_array().expect("chunks") {
                    mirror.apply(&app.pack(runtime, chunk));
                }
                self.mirror = mirror;
                self.held = target;
                "rebase_required".to_owned()
            }
            (status, _) => format!("{status} {}", answer["code"]),
        }
    }
}

/// One scenario's Hub: a store, its cars' vehicles and their App clients.
struct ReplayHub {
    root: tempfile::TempDir,
    store: HubStore,
    cursor_key: CursorKey,
    app: Option<App>,
    vehicles: BTreeMap<i64, Uuid>,
    clients: BTreeMap<i64, ReplayClient>,
    /// The summary of each car's first import, reported with its outputs.
    summaries: BTreeMap<i64, serde_json::Value>,
}

impl ReplayHub {
    fn new() -> Self {
        let root = crate::private_tempdir().expect("replay data root");
        let store = HubStore::initialize(root.path().join("hub")).expect("fresh store");
        let cursor_key = CursorKey::from_bytes([191; 32]);
        Self {
            root,
            store,
            cursor_key,
            app: None,
            vehicles: BTreeMap::new(),
            clients: BTreeMap::new(),
            summaries: BTreeMap::new(),
        }
    }

    fn data(&self) -> std::path::PathBuf {
        self.root.path().join("hub")
    }

    /// The first import of a car, or the history refresh of a later step.
    fn import_or_refresh(&mut self, server: &Server, car: i64) -> String {
        let request = replay_request(car);
        let result = match self.vehicles.get(&car) {
            None => server
                .runtime
                .block_on(
                    import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
                        &self.store,
                        &server.source,
                        &server.password,
                        &self.cursor_key,
                        &request,
                        replay_limits(),
                        Default::default(),
                    ),
                )
                .map(|report| {
                    self.vehicles.insert(car, report.import.vehicle_id);
                    self.summaries.insert(car, report.summary.to_json());
                    "imported".to_owned()
                }),
            Some(vehicle) => server
                .runtime
                .block_on(refresh_selected_history(
                    &self.store,
                    &server.source,
                    &server.password,
                    &self.cursor_key,
                    &request,
                    *vehicle,
                    replay_limits(),
                    tokio_util::sync::CancellationToken::new(),
                ))
                .map(|report| {
                    if report.skipped {
                        "refresh skipped"
                    } else {
                        "refreshed"
                    }
                    .to_owned()
                }),
        };
        result.unwrap_or_else(|error| format!("refused: {}", without_uuids(&error.to_string())))
    }

    /// The outputs of a car after a step: the read model, the clients'
    /// mirrors and, when asked, whether the read model equals a fresh import
    /// of the source.
    fn outputs(
        &mut self,
        server: &Server,
        car: i64,
        outcome: &str,
        fresh: bool,
    ) -> serde_json::Value {
        let Some(vehicle) = self.vehicles.get(&car).copied() else {
            return serde_json::json!({ "outcome": outcome });
        };
        let model = replay_read_model(&self.store, vehicle);
        // The App pairs once the Hub holds the scenario's vehicles.
        let app = self
            .app
            .get_or_insert_with(|| App::pair(&self.store, &self.cursor_key));
        let existing = match self.clients.get_mut(&car) {
            Some(client) => client.sync(&server.runtime, app, &self.store, &self.cursor_key),
            None => match ReplayClient::bootstrap(&server.runtime, app, &self.store, vehicle) {
                Ok(client) => {
                    self.clients.insert(car, client);
                    "bootstrap".to_owned()
                }
                Err(refused) => refused,
            },
        };
        let fresh_client = ReplayClient::bootstrap(&server.runtime, app, &self.store, vehicle);
        // The head a fresh client is served: where its rows came from.
        let head = fresh_client.as_ref().ok().map(|client| {
            let manifest = serde_json::to_value(&client.held.manifest).expect("manifest json");
            let fields = [
                "protocol",
                "schema",
                "mode",
                "generation",
                "base_sequence",
                "head_sequence",
                "chunk_count",
                "total_rows",
            ];
            normalised(
                &fields
                    .iter()
                    .map(|field| ((*field).to_owned(), manifest[*field].clone()))
                    .collect(),
            )
        });
        let mirror = match (&fresh_client, self.clients.get(&car)) {
            (Ok(fresh_client), Some(client)) => {
                assert_eq!(
                    client.mirror.rows, fresh_client.mirror.rows,
                    "car {car}: the existing client's mirror differs from a fresh client's"
                );
                fresh_client.mirror.outputs()
            }
            (Ok(fresh_client), None) => fresh_client.mirror.outputs(),
            (Err(refused), _) => serde_json::Value::String(refused.clone()),
        };
        let mut outputs = serde_json::json!({
            "outcome": outcome,
            "read_model": read_model_outputs(&model),
            "existing_client": existing,
            "mirror": mirror,
            "head": head,
        });
        if let Some(summary) = self.summaries.remove(&car) {
            outputs["import_summary"] = summary;
        }
        if fresh {
            outputs["equals_fresh_import"] = fresh_import_equals(server, car, &model).into();
        }
        let mirror_text = self
            .clients
            .get(&car)
            .map(|client| format!("{:?}", client.mirror))
            .unwrap_or_default();
        assert!(
            !model.to_string().contains(RAW_SENTINEL) && !mirror_text.contains(RAW_SENTINEL),
            "car {car}: a raw source value reached the Hub"
        );
        outputs
    }
}

/// Whether a fresh store's first import of the current source gives the
/// same read model (its materialised rows: a first import stores no drive
/// routes, a refresh does).
fn fresh_import_equals(server: &Server, car: i64, model: &serde_json::Value) -> bool {
    let root = crate::private_tempdir().expect("fresh import root");
    let store = HubStore::initialize(root.path().join("hub")).expect("fresh store");
    let report = server
        .runtime
        .block_on(
            import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
                &store,
                &server.source,
                &server.password,
                &CursorKey::from_bytes([192; 32]),
                &replay_request(car),
                replay_limits(),
                Default::default(),
            ),
        )
        .expect("fresh import of the same source");
    let rows = |model: &serde_json::Value| {
        let mut rows = model.clone();
        let object = rows.as_object_mut().expect("read model");
        object.remove("route_drives");
        object.remove("route_positions");
        rows
    };
    rows(&replay_read_model(&store, report.import.vehicle_id)) == rows(model)
}

/// The steps of a scenario: source.sql, then step-1.sql, step-2.sql and on.
fn scenario_steps(name: &str) -> Vec<String> {
    let mut steps = vec![format!("{name}/source.sql")];
    for number in 1.. {
        let step = format!("{name}/step-{number}.sql");
        if !std::path::Path::new(&format!("{CORPUS}/{step}")).is_file() {
            break;
        }
        steps.push(step);
    }
    steps
}

/// Independently enumerate closed parents and their children from fixture
/// PostgreSQL. The replay goldens cannot authorise a partial or mixed mirror.
fn verify_closed_history(server: &Server, hub: &ReplayHub, car: i64) {
    let mirror = &hub.clients[&car].mirror;
    server.runtime.block_on(async {
        let source = server.owner("source_fixture").await;
        for (table, sql) in [
            ("drives", "SELECT id::bigint FROM drives WHERE car_id = $1::bigint AND end_date IS NOT NULL ORDER BY 1"),
            ("positions", "SELECT p.id::bigint FROM positions p JOIN drives d ON d.id = p.drive_id
                WHERE d.car_id = $1::bigint AND d.end_date IS NOT NULL ORDER BY 1"),
            ("charging_processes", "SELECT id::bigint FROM charging_processes
                WHERE car_id = $1::bigint AND end_date IS NOT NULL ORDER BY 1"),
            ("charges", "SELECT c.id::bigint FROM charges c JOIN charging_processes p ON p.id = c.charging_process_id
                WHERE p.car_id = $1::bigint AND p.end_date IS NOT NULL ORDER BY 1"),
        ] {
            let expected: Vec<i64> = source.query(sql, &[&car]).await.unwrap()
                .iter().map(|row| row.get(0)).collect();
            let actual: Vec<i64> = mirror.rows.get(table).into_iter()
                .flat_map(|rows| rows.keys().copied()).collect();
            assert_eq!(actual, expected, "closed {table} for car {car}");
        }
    });
}

/// One import-and-refresh scenario: every step's outputs per car.
fn replay_scenario(server: &Server, name: &str, cars: &[i64]) -> Vec<serde_json::Value> {
    let mut hub = ReplayHub::new();
    let mut steps = Vec::new();
    for (index, step) in scenario_steps(name).iter().enumerate() {
        if index == 0 {
            server.load(name);
        } else {
            server.change(step);
        }
        let outcomes: Vec<String> = cars
            .iter()
            .map(|car| hub.import_or_refresh(server, *car))
            .collect();
        let mut per_car = serde_json::Map::new();
        for (car, outcome) in cars.iter().zip(&outcomes) {
            per_car.insert(car.to_string(), hub.outputs(server, *car, outcome, true));
            if matches!(name, "open_drive" | "two_cars") {
                verify_closed_history(server, &hub, *car);
            }
        }
        steps.push(serde_json::json!({ "step": step, "cars": per_car }));
    }
    steps
}

/// One row the collector stores.
enum HubRow {
    Drive(ProjectionDrive),
    Position(ProjectionPosition),
    Charge(ProjectionCharge),
    Sample(ProjectionChargeSample),
}

/// Hub rows as the collector stores and journals them, then published as
/// live sync.
fn collect(hub: &ReplayHub, gate: &PublicationGate, vehicle: Uuid, car: i64, rows: &[HubRow]) {
    let key = vehicle.to_string();
    let mut connection = hub.store.open().expect("catalogue");
    let transaction = connection.transaction().expect("transaction");
    for row in rows {
        let (entity, id, json) = match row {
            HubRow::Drive(drive) => {
                let json = serde_json::to_string(drive).expect("drive json");
                transaction
                    .execute(
                        "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json) VALUES (?1, ?2, ?3, ?4)",
                        params![key, drive.id, car, json],
                    )
                    .expect("Hub drive");
                ("drive", drive.id, json)
            }
            HubRow::Position(position) => {
                let json = serde_json::to_string(position).expect("position json");
                transaction
                    .execute(
                        "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![key, position.id, position.drive_id, car, json],
                    )
                    .expect("Hub position");
                ("position", position.id, json)
            }
            HubRow::Charge(charge) => {
                let json = serde_json::to_string(charge).expect("charge json");
                transaction
                    .execute(
                        "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json) VALUES (?1, ?2, ?3, ?4)",
                        params![key, charge.id, car, json],
                    )
                    .expect("Hub charge");
                ("charge", charge.id, json)
            }
            HubRow::Sample(sample) => {
                let json = serde_json::to_string(sample).expect("sample json");
                transaction
                    .execute(
                        "INSERT INTO materialised_charge_samples(vehicle_id, sample_id, charge_id, sample_json)
                         VALUES (?1, ?2, ?3, ?4)",
                        params![key, sample.id, sample.charge_process_id, json],
                    )
                    .expect("Hub sample");
                ("charge_sample", sample.id, json)
            }
        };
        let revision: i64 = transaction
            .query_row(
                "INSERT INTO sync_mutation_sequences(vehicle_id, next_revision) VALUES (?1, 2)
                 ON CONFLICT(vehicle_id) DO UPDATE SET next_revision = next_revision + 1
                 RETURNING next_revision - 1",
                params![key],
                |row| row.get(0),
            )
            .expect("revision");
        transaction
            .execute(
                "INSERT INTO sync_mutations(vehicle_id, revision, entity, entity_id, car_id,
                    operation, payload_json, published, claimed_until_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'upsert', ?6, 0, 0)",
                params![key, revision, entity, id, car, json],
            )
            .expect("mutation");
    }
    transaction.commit().expect("commit");
    publish_sync_mutations_ahead_of_packs(&hub.store, gate, &hub.cursor_key, vehicle)
        .expect("live sync of the Hub's collection");
}

fn step_outputs(step: &str, car: i64, outputs: serde_json::Value) -> serde_json::Value {
    let mut cars = serde_json::Map::new();
    cars.insert(car.to_string(), outputs);
    serde_json::json!({ "step": step, "cars": cars })
}

/// The always-on recorder scenario: the first import of a source with drive
/// 1102 open, the take-over at 12:30, the Hub closing the inherited drive and
/// collecting a drive and a charge of its own, the seal and the handback
/// publication; a later source refresh is refused while the Hub records.
fn replay_always_on(server: &Server) -> Vec<serde_json::Value> {
    const CAR: i64 = 101;
    let mut hub = ReplayHub::new();
    let mut steps = Vec::new();
    server.load("always_on");
    let outcome = hub.import_or_refresh(server, CAR);
    steps.push(step_outputs(
        "always_on/source.sql",
        CAR,
        hub.outputs(server, CAR, &outcome, true),
    ));
    verify_closed_history(server, &hub, CAR);
    let vehicle = hub.vehicles[&CAR];

    let data = hub.data();
    let clock = Arc::new(ManualClock::new(TAKEOVER_MS / 1000));
    let controller = WindowController::start_always_on(
        WindowConfig {
            dir: data.join("window"),
            claim_path: data.join("claim/host-claim.lock"),
            host_id: "replay-always-on".to_owned(),
        },
        WindowDeps {
            clock: clock.clone(),
            anchor: Arc::new(MemoryAnchor::new()),
            probe: Arc::new(ManualProbe::new(0.0)),
            gate: EgressGate::new(clock.clone()),
            handback: Arc::new(NoHighWater),
        },
    );
    assert_eq!(controller.tick(), Ok(Phase::Open));
    let gate = hub
        .store
        .try_acquire_publication_gate()
        .expect("publication gate");

    // The collector closes inherited drive 1102 at 12:34; its new positions
    // have Hub ids.
    let record = hub
        .store
        .load_lifecycle_state(vehicle)
        .expect("lifecycle")
        .expect("lifecycle state");
    let state = crate::lifecycle::OpenSessionState::decode(&record.open_session_json)
        .expect("open sessions");
    assert_eq!(
        state.open_drive.as_ref().map(|drive| drive.id),
        Some(1102),
        "drive 1102 is open at the take-over"
    );
    let closed_at = TAKEOVER_MS + 4 * MINUTE;
    let mut closed =
        crate::lifecycle::force_close_open_sessions(state, CAR, closed_at).expect("close");
    assert_eq!(
        closed.delta.drives.len(),
        1,
        "the lifecycle closes the inherited drive"
    );
    closed.delta.drives[0].end_date_ms = closed_at;
    hub.store
        .commit_lifecycle_delta(&crate::db::LifecycleCommit {
            vehicle_id: vehicle,
            car_id: CAR,
            open_session_json: &closed.state.encode().expect("open sessions"),
            last_observation_id: closed.state.last_observation_id,
            quarantined: false,
            updated_at_ms: closed_at,
            delta: &closed.delta,
        })
        .expect("inherited drive closed");

    // Templates from the imported rows; the Hub's own rows get Hub ids.
    let history = hub.store.materialised_history(vehicle).expect("read model");
    let drive = history
        .drives
        .iter()
        .find(|drive| drive.id == 1101)
        .expect("drive 1101")
        .clone();
    let position: ProjectionPosition = serde_json::from_value(serde_json::json!({
        "id": 0, "drive_id": null, "car_id": CAR, "date_ms": 0, "latitude": -38.4, "longitude": -14.6,
        "speed": 48, "power": 15.0, "battery_level": 70, "odometer": 160.0,
    }))
    .expect("Hub position template");
    let charge = history
        .charges
        .iter()
        .find(|charge| charge.id == 1201)
        .expect("charge 1201")
        .clone();
    let sample = history
        .charge_samples
        .iter()
        .find(|sample| sample.id == 120106)
        .expect("sample")
        .clone();
    let at = |id: i64, drive_id: i64, minutes: i64| {
        let mut row = position.clone();
        row.id = id;
        row.drive_id = Some(drive_id);
        row.date_ms = TAKEOVER_MS + minutes * MINUTE;
        HubRow::Position(row)
    };
    let hub_drive = HUB_ID_BASE + 10;
    let hub_charge = HUB_ID_BASE + 20;
    let mut rows = vec![at(HUB_ID_BASE + 1, 1102, 2), at(HUB_ID_BASE + 2, 1102, 4)];
    let mut own_drive = drive;
    own_drive.id = hub_drive;
    own_drive.start_date_ms = TAKEOVER_MS + 60 * MINUTE;
    own_drive.end_date_ms = TAKEOVER_MS + 80 * MINUTE;
    rows.push(HubRow::Drive(own_drive));
    rows.extend([
        at(hub_drive + 1, hub_drive, 60),
        at(hub_drive + 2, hub_drive, 70),
        at(hub_drive + 3, hub_drive, 80),
    ]);
    let mut own_charge = charge;
    own_charge.id = hub_charge;
    own_charge.start_date_ms = TAKEOVER_MS + 90 * MINUTE;
    own_charge.end_date_ms = Some(TAKEOVER_MS + 150 * MINUTE);
    rows.push(HubRow::Charge(own_charge));
    for (offset, minutes) in [(1, 90), (2, 120), (3, 150)] {
        let mut row = sample.clone();
        row.id = hub_charge + offset;
        row.charge_process_id = hub_charge;
        row.timestamp_ms = TAKEOVER_MS + minutes * MINUTE;
        rows.push(HubRow::Sample(row));
    }
    collect(&hub, &gate, vehicle, CAR, &rows);

    // The next check seals what was collected and the handback publishes it.
    clock.advance(3 * 60 * 60);
    assert_eq!(controller.tick(), Ok(Phase::Open));
    assert!(
        controller.take_coverage_sealed(),
        "the collection is sealed"
    );
    let published = publish_physical_after_handback(&hub.store, &hub.cursor_key, &gate)
        .expect("handback publication");
    assert_eq!(published.len(), 1, "one vehicle with a kept stage");
    drop(gate);
    let outcome = format!("handback {:?}", published[0].1);
    steps.push(step_outputs(
        "take-over, collection and seal",
        CAR,
        hub.outputs(server, CAR, &outcome, false),
    ));

    // The source is history only up to the take-over.
    let outcome = hub.import_or_refresh(server, CAR);
    assert!(
        outcome.starts_with("refused"),
        "a recording Hub refreshed from the source"
    );
    steps.push(step_outputs(
        "source refresh while recording",
        CAR,
        hub.outputs(server, CAR, &outcome, false),
    ));
    drop(controller);
    steps
}

/// The first path that differs. Replay values can contain source diagnostics
/// and must stay out of test output, including on failure.
fn first_difference(
    expected: &serde_json::Value,
    actual: &serde_json::Value,
    at: &str,
) -> Option<String> {
    use serde_json::Value;
    match (expected, actual) {
        (Value::Object(left), Value::Object(right)) => {
            let keys: std::collections::BTreeSet<&String> =
                left.keys().chain(right.keys()).collect();
            keys.into_iter().find_map(|key| {
                let path = format!("{at}/{key}");
                match (left.get(key), right.get(key)) {
                    (Some(left), Some(right)) => first_difference(left, right, &path),
                    _ => Some(path),
                }
            })
        }
        (Value::Array(left), Value::Array(right)) if left.len() == right.len() => left
            .iter()
            .zip(right)
            .enumerate()
            .find_map(|(index, (left, right))| {
                first_difference(left, right, &format!("{at}/{index}"))
            }),
        _ if expected == actual => None,
        _ => Some(at.to_owned()),
    }
}

#[test]
fn replay_difference_reports_only_the_path() {
    let expected = serde_json::json!({"steps": [{"outcome": "imported"}]});
    for step in [
        serde_json::json!({"outcome": "refused: private diagnostic"}),
        serde_json::json!({}),
    ] {
        let changed = serde_json::json!({"steps": [step]});
        for (left, right) in [(&expected, &changed), (&changed, &expected)] {
            assert!(
                first_difference(left, right, "").as_deref() == Some("/steps/0/outcome"),
                "report the differing path without either value"
            );
        }
    }
    assert!(first_difference(&expected, &expected, "").is_none());
}

/// Both nullable capacity values and the shared drive-end/charge position
/// survive import, an unchanged refresh and a store reopen.
#[test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
fn recorder_v4_6_shared_boundary_survives_refresh_and_reopen() {
    let server = Server::from_env();
    server.runtime.block_on(async {
        let owner = server.owner("source_fixture").await;
        owner.batch_execute(
            "UPDATE public.car_settings SET usable_kwh_new = CASE id WHEN 101 THEN 75.25 ELSE NULL END
             WHERE id IN (101, 202)",
        ).await.expect("set synthetic v4.6 capacities");
        let rows = owner.query(
            "SELECT c.id::bigint, s.usable_kwh_new::text, d.end_position_id::bigint, p.position_id::bigint
             FROM public.cars c JOIN public.car_settings s ON s.id = c.settings_id
             JOIN public.drives d ON d.car_id = c.id AND d.end_date IS NOT NULL
             JOIN public.charging_processes p ON p.car_id = c.id AND p.end_date IS NOT NULL
             WHERE c.id IN (101, 202) ORDER BY c.id", &[],
        ).await.expect("fixture relationships");
        assert_eq!(rows.len(), 2);
        for (row, car, capacity, position) in [
            (&rows[0], 101_i64, Some("75.25"), 1302_i64),
            (&rows[1], 202_i64, None, 2302_i64),
        ] {
            assert_eq!(row.get::<_, i64>(0), car);
            assert_eq!(row.get::<_, Option<String>>(1).as_deref(), capacity);
            assert_eq!(row.get::<_, i64>(2), position);
            assert_eq!(row.get::<_, i64>(3), position);
        }
        let migration = owner.query_one(
            "SELECT count(*) FROM public.schema_migrations WHERE version = 20261208120000", &[],
        ).await.expect("v4.6 migration");
        assert_eq!(migration.get::<_, i64>(0), 1);
    });

    let mut hub = ReplayHub::new();
    // An invitation grants only the vehicles active when it is claimed.
    for car in [101, 202] {
        assert_eq!(hub.import_or_refresh(&server, car), "imported");
    }
    let mut mirrors = BTreeMap::new();
    for (car, drive, first, last, charge, sample) in [
        (101_i64, 1101_i64, 1301_i64, 1302_i64, 1201_i64, 1401_i64),
        (202, 2101, 2301, 2302, 2201, 2401),
    ] {
        assert_eq!(hub.outputs(&server, car, "imported", false)["existing_client"], "bootstrap");
        verify_closed_history(&server, &hub, car);
        let vehicle = hub.vehicles[&car];
        let before = replay_read_model(&hub.store, vehicle);
        for (kind, count) in [("drives", 1), ("positions", 0), ("charges", 1), ("charge_samples", 2)] {
            assert_eq!(before[kind].as_array().expect("read model rows").len(), count, "car {car}: {kind}");
        }
        assert_eq!((before["route_drives"].as_u64(), before["route_positions"].as_u64()), (Some(0), Some(0)));
        let mirror = hub.clients[&car].mirror.clone();
        for (table, expected) in [
            ("cars", vec![car]), ("car_settings", vec![car]), ("drives", vec![drive]),
            ("positions", vec![first, last]), ("charging_processes", vec![charge]),
            ("charges", vec![sample, sample + 1]),
        ] {
            let ids: Vec<i64> = mirror.rows.get(table).into_iter().flat_map(|rows| rows.keys().copied()).collect();
            assert_eq!(ids, expected, "car {car}: {table}");
        }
        assert_eq!(mirror.rows["cars"][&car]["settings_id"].as_i64(), Some(car));
        // Capacity belongs to the history basis, not the published 2.2 rows.
        assert!(mirror.rows["car_settings"][&car].get("usable_kwh_new").is_none());
        assert_eq!(mirror.rows["car_settings"][&car]["suspend_min"].as_i64(), Some(21));
        assert_eq!(mirror.rows["car_settings"][&car]["enabled"].as_i64(), Some(1));
        let mirrored_drive = &mirror.rows["drives"][&drive];
        let mirrored_charge = &mirror.rows["charging_processes"][&charge];
        assert_eq!(mirrored_drive["car_id"].as_i64(), Some(car));
        assert_eq!(mirrored_drive["start_position_id"].as_i64(), Some(first));
        assert_eq!(mirrored_drive["end_position_id"].as_i64(), Some(last));
        assert_eq!(mirrored_charge["car_id"].as_i64(), Some(car));
        assert_eq!(mirrored_charge["position_id"].as_i64(), Some(last));
        for id in [first, last] {
            assert_eq!(mirror.rows["positions"][&id]["car_id"].as_i64(), Some(car));
            assert_eq!(mirror.rows["positions"][&id]["drive_id"].as_i64(), Some(drive));
        }
        for id in [sample, sample + 1] {
            assert_eq!(mirror.rows["charges"][&id]["charging_process_id"].as_i64(), Some(charge));
        }
        assert_eq!(hub.import_or_refresh(&server, car), "refresh skipped");
        assert_eq!(hub.outputs(&server, car, "refresh skipped", false)["existing_client"], "no_op");
        verify_closed_history(&server, &hub, car);
        assert_eq!(hub.clients[&car].mirror, mirror);
        let after = replay_read_model(&hub.store, vehicle);
        let mut expected = before.clone();
        expected["route_drives"] = 1.into();
        expected["route_positions"] = 2.into();
        assert_eq!(after, expected, "car {car}: only the route was backfilled");
        let route = hub.store.public_drive_positions_page(vehicle, drive, 0, i64::MAX, None, 10)
            .expect("backfilled route").into_iter().map(|row| row.position).collect::<Vec<_>>();
        assert_eq!(route.iter().map(|row| row.id).collect::<Vec<_>>(), vec![first, last]);
        let route = serde_json::to_value(route).expect("route json");

        hub.store = HubStore::open_existing(hub.data()).expect("reopen Hub store");
        assert_eq!(hub.import_or_refresh(&server, car), "refresh skipped");
        assert_eq!(hub.outputs(&server, car, "refresh skipped", false)["existing_client"], "no_op");
        verify_closed_history(&server, &hub, car);
        assert_eq!(hub.clients[&car].mirror, mirror);
        assert_eq!(replay_read_model(&hub.store, vehicle), after);
        let reopened: Vec<_> = hub.store.public_drive_positions_page(vehicle, drive, 0, i64::MAX, None, 10)
            .expect("reopened route").into_iter().map(|row| row.position).collect();
        assert_eq!(serde_json::to_value(reopened).expect("route json"), route);
        mirrors.insert(car, mirror);
    }
    for (car, mirror) in mirrors {
        assert_eq!(hub.outputs(&server, car, "unchanged", false)["existing_client"], "no_op");
        assert_eq!(hub.clients[&car].mirror, mirror, "car {car}: another car changed the mirror");
    }
}

/// I9: the golden replay corpus. Each scenario's outputs equal its
/// expected.json; TESATLAS_HUB_REPLAY_BLESS=1 writes them instead.
#[test]
#[ignore = "needs the disposable PostgreSQL fixture server (TESATLAS_HUB_W07_TEST_SOURCE and _SOCKET)"]
fn replay_corpus() {
    let server = Server::from_env();
    let bless = std::env::var_os("TESATLAS_HUB_REPLAY_BLESS").is_some();
    let mut on_disk: Vec<String> = std::fs::read_dir(CORPUS)
        .expect("corpus")
        .map(|entry| entry.expect("corpus entry"))
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    on_disk.sort();
    let mut listed: Vec<String> = SCENARIOS
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .collect();
    listed.sort();
    assert_eq!(on_disk, listed, "every scenario directory is replayed");

    let mut failures = Vec::new();
    for (name, cars) in SCENARIOS {
        // A Mac refuses always-on recording, so its gate never opens there.
        if *name == "always_on" && cfg!(target_os = "macos") {
            println!("replay {name} is not run: it needs always-on recording, which macOS refuses");
            continue;
        }
        let steps = if *name == "always_on" {
            replay_always_on(&server)
        } else {
            replay_scenario(&server, name, cars)
        };
        for step in &steps {
            for car in step["cars"].as_object().expect("cars").keys() {
                println!(
                    "replay {name} [{}] car {car}",
                    step["step"].as_str().unwrap_or_default(),
                );
            }
        }
        let actual = serde_json::json!({ "scenario": name, "steps": steps });
        let path = format!("{CORPUS}/{name}/expected.json");
        if bless {
            let text = serde_json::to_string_pretty(&actual).expect("expected json") + "\n";
            std::fs::write(&path, &text).expect("expected outputs written");
            println!("REPLAY-EXPECTED {name} written");
            continue;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let expected: serde_json::Value =
                    serde_json::from_str(&text).expect("expected outputs");
                if let Some(difference) = first_difference(&expected, &actual, "") {
                    failures.push(format!("{name}: replay differs at {difference}"));
                }
            }
            Err(error) => failures.push(format!("{name}: no expected outputs ({error})")),
        }
    }
    assert!(
        failures.is_empty(),
        "replay corpus differs from its expected outputs:\n{}",
        failures.join("\n")
    );
}
