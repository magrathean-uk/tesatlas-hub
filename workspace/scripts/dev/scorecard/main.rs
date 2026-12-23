//! Native driver for the App's direct sync and Hub admission/apply APIs.
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use curl::easy::{Easy, HttpVersion, List};
use rusqlite::Connection;
use serde_json::{json, Value};
use tesatlas_core::access_window::{AccessTier, AccessWindow};
use tesatlas_core::db::hub::{
    apply, packs,
    pages::{self, PageBinding, PageRequest, PageRoute},
    pairing::{self, HubPairing},
    recent,
    scope::SourceScope,
    sync,
};
use tesatlas_core::db::{
    schema,
    sync::catch_up::{CatchUpOutcome, CatchUpPlan, CatchUpRequest},
};
use tesatlas_core::{CoreError, DbConfig, SyncProgress, SyncProgressCallback, TesatlasCore};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const SCHEMAS: &str = "2.1,2.2";
const BUNDLE_PROFILE: &str = "hub-sync-v1@1.6.0";
const DISCOVERY: &str = "/.well-known/teslatlas-hub";

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn latest(conn: &Connection, car: i32, table: &str) -> Result<Option<i64>> {
    let sql = match table {
        "drive" => "SELECT max(end_date_ms) FROM drives WHERE car_id = ?1 AND end_date_ms > 0",
        "charge" => "SELECT max(end_date_ms) FROM charges WHERE car_id = ?1 AND end_date_ms > 0",
        _ => return Err("unsupported history table".into()),
    };
    Ok(conn.query_row(sql, [car], |row| row.get(0))?)
}

struct Progress;
impl SyncProgressCallback for Progress {
    fn on_progress(&self, _: SyncProgress) -> std::result::Result<(), CoreError> {
        Ok(())
    }
}

fn direct(input: &Value, dir: &Path, phase: &str, car: i32) -> Result<Value> {
    let path = dir.join(if phase == "full" {
        "full.sqlite"
    } else {
        "window.sqlite"
    });
    let cfg = DbConfig {
        host: "127.0.0.1".into(),
        port: input["port"]
            .as_u64()
            .ok_or("missing proxy port")?
            .try_into()?,
        user: "tesatlas_reader".into(),
        password: input["password"]
            .as_str()
            .ok_or("missing reader password")?
            .into(),
        database: "teslamate".into(),
        use_tls: false, // The stock recorder port is inside the WireGuard tunnel.
    };
    let started = Instant::now();
    let core = TesatlasCore::new(cfg, path.to_str().ok_or("invalid mirror path")?.into())?;
    core.set_access_window(AccessWindow::new(AccessTier::FullAccess, 365, 0)?);
    match phase {
        "recent" => {
            core.sync_partial(car, 30, Box::new(Progress))?;
        }
        "window" => {
            core.sync_partial(car, 365, Box::new(Progress))?;
        }
        "full" => {
            core.sync_full(car, Box::new(Progress))?;
        }
        "noop" => {
            let run = core.catch_up(
                CatchUpRequest {
                    car_id: car,
                    reference_ms: 0,
                    window_days: 0,
                },
                Box::new(Progress),
            );
            run.result?;
            if run.report.outcome != CatchUpOutcome::Completed
                || run.report.plan != CatchUpPlan::Incremental
                || run.report.fetched_source_owned_writes != 0
            {
                return Err("direct return was not an unchanged incremental catch-up".into());
            }
        }
        _ => return Err("unknown direct phase".into()),
    }
    let ms = started.elapsed().as_millis();
    let conn = Connection::open(path)?;
    Ok(json!({"ms": ms, "drive_end_ms": latest(&conn, car, "drive")?}))
}

struct Response {
    status: u16,
    etag: Option<String>,
    body: Vec<u8>,
}

struct HubTransport {
    origin: String,
    bearer: String,
    easy: Easy,
    bytes: u64,
    ca: PathBuf,
    key_pin: String,
}

impl HubTransport {
    fn request(
        &mut self,
        method: &str,
        path: &str,
        headers: &Value,
        body: Option<&str>,
        maximum: usize,
    ) -> Result<Response> {
        self.easy.reset(); // libcurl keeps the connection cache across easy resets.
        self.easy.url(&format!("{}{path}", self.origin))?;
        self.easy.http_version(HttpVersion::V2TLS)?;
        self.easy.proxy("")?;
        self.easy.cainfo(&self.ca)?;
        self.easy.pinned_public_key(&self.key_pin)?;
        self.easy.connect_timeout(Duration::from_secs(10))?;
        self.easy.timeout(Duration::from_secs(600))?;
        let mut list = List::new();
        list.append(&format!("Authorization: Bearer {}", self.bearer))?;
        for (name, value) in headers.as_object().ok_or("invalid request headers")? {
            list.append(&format!(
                "{name}: {}",
                value.as_str().ok_or("invalid header")?
            ))?;
        }
        if method == "POST" {
            list.append("Content-Type: application/json")?;
            self.easy
                .post_fields_copy(body.ok_or("missing POST body")?.as_bytes())?;
        }
        self.easy.http_headers(list)?;
        let mut received = Vec::new();
        let mut etag = None;
        {
            let mut transfer = self.easy.transfer();
            transfer.header_function(|line| {
                if let Ok(header) = std::str::from_utf8(line) {
                    if let Some((key, value)) = header.split_once(':') {
                        if key.eq_ignore_ascii_case("etag") {
                            etag = Some(value.trim().to_owned());
                        }
                    }
                }
                true
            })?;
            transfer.write_function(|data| {
                if received.len().saturating_add(data.len()) > maximum {
                    return Ok(0);
                }
                received.extend_from_slice(data);
                Ok(data.len())
            })?;
            transfer.perform()?;
        }
        self.bytes += received.len() as u64;
        Ok(Response {
            status: self.easy.response_code()?.try_into()?,
            etag,
            body: received,
        })
    }
}

struct Hub {
    transport: HubTransport,
    conn: Connection,
    scope: SourceScope,
    binding: PageBinding,
    vehicle: String,
    dir: PathBuf,
}

impl Hub {
    fn pages(&mut self) -> Result<usize> {
        let current = PageRequest {
            route: PageRoute::Current,
            root_id: None,
            from_ms: 0,
            to_ms: i64::MAX,
            limit: 1,
            cursor: None,
            if_none_match: None,
            head_identity: None,
            root_revision: None,
        };
        let mut changed = self.page(&current)?;
        let through = now_ms();
        let mut previous = Vec::new();
        for _ in 0..128 {
            let requests = pages::page_requests_json(
                &self.conn,
                &self.scope,
                &self.binding.pairing_id,
                &self.vehicle,
                through,
            )?;
            let paths = requests
                .iter()
                .map(|r| r.path_and_query(&self.vehicle))
                .collect::<std::result::Result<Vec<_>, _>>()?;
            if paths.is_empty() || paths == previous {
                return Ok(changed);
            }
            for request in &requests {
                changed += self.page(request)?;
            }
            previous = paths;
        }
        Err("Hub page round limit reached".into())
    }

    fn page(&mut self, request: &PageRequest) -> Result<usize> {
        let mut headers = json!({"Accept": "application/json"});
        if let Some(etag) = &request.if_none_match {
            headers["If-None-Match"] = json!(etag);
        }
        let response = self.transport.request(
            "GET",
            &request.path_and_query(&self.vehicle)?,
            &headers,
            None,
            pages::MAX_PAGE_BYTES,
        )?;
        let result = apply::apply_page_bytes_v1(
            &self.conn,
            &self.scope,
            &self.binding,
            request,
            response.status,
            response.etag.as_deref(),
            &response.body,
        )?;
        // /current is sampled on every App foreground refresh.
        Ok(if request.route == PageRoute::Current {
            0
        } else {
            result.applied + result.replaced + result.deleted
        })
    }

    fn keys(&mut self) -> Result<()> {
        let keys = self.transport.request("GET", &format!("/v1/vehicles/{}/sync/signing-keys", self.vehicle),
            &json!({"x-teslatlas-sync-profile": "hub-sync-v1@1.4.0", "x-teslatlas-supported-schemas": SCHEMAS}), None, sync::MAX_CONTROL_BYTES)?;
        if keys.status != 200 {
            return Err(format!("signing keys HTTP {}", keys.status).into());
        }
        sync::admit_signing_keys(&self.conn, &self.scope, &self.binding, &keys.body)?;
        Ok(())
    }

    fn control(&mut self) -> Result<(sync::SyncRequest, Response, sync::Control)> {
        let request = sync::sync_request_json(&self.conn, &self.scope, &self.binding)?;
        let response = self.transport.request(
            &request.method,
            &request.path,
            &request.headers,
            request.body.as_deref(),
            sync::MAX_CONTROL_BYTES,
        )?;
        let control = sync::apply_sync_control_bytes_v1(
            &self.conn,
            &self.scope,
            &self.binding,
            response.status,
            request.request_sha256.as_deref(),
            &response.body,
            None,
        )?;
        Ok((request, response, control))
    }

    fn bootstrap(&mut self) -> Result<&'static str> {
        eprintln!("phase: signing_keys");
        self.keys()?;
        eprintln!("phase: signed_manifest");
        let (_, response, control) = self.control()?;
        let sync::Control::Snapshot(manifest) = control else {
            return Err("VPS did not publish a bootstrap snapshot".into());
        };
        eprintln!("phase: pack_stage");
        let stage_dir = self.dir.join("stage");
        std::fs::create_dir(&stage_dir)?;
        let stage = packs::begin_stage(
            &self.conn,
            &self.scope,
            &self.binding,
            &stage_dir,
            &response.body,
            None,
        )?;
        let discovery = self.transport.request(
            "GET",
            DISCOVERY,
            &json!({"x-teslatlas-sync-profile": BUNDLE_PROFILE}),
            None,
            65536,
        )?;
        let capabilities: Value = serde_json::from_slice(&discovery.body)?;
        if discovery.status == 200
            && capabilities["capabilities"]
                .as_array()
                .is_some_and(|items| items.iter().any(|v| v == "sync.pack_bundle"))
        {
            let size = stage
                .chunks
                .iter()
                .map(|c| c.pack.compressed_bytes as usize + 44)
                .sum();
            let path = format!(
                "/v1/vehicles/{}/sync/bundle?manifest_id={}&from_chunk=0",
                self.vehicle, manifest.head.manifest_id
            );
            let bundle = self.transport.request(
                "GET",
                &path,
                &json!({"x-teslatlas-sync-profile": BUNDLE_PROFILE}),
                None,
                size,
            )?;
            if bundle.status != 200 || bundle.body.len() != size {
                return Err("Hub bundle refused or incomplete".into());
            }
            eprintln!("phase: bundle_apply");
            self.apply_bundle(&stage, &bundle.body)?;
            return Ok("bundle");
        }

        eprintln!("phase: pack_apply");
        let mut activated = false;
        for chunk in &stage.chunks {
            let pack = &chunk.pack;
            let path = format!("/v1/packs/sha256/{}.sqlite.zst", pack.sha256);
            let response = self.transport.request(
                "GET",
                &path,
                &json!({}),
                None,
                pack.compressed_bytes as usize,
            )?;
            if response.status != 200 || response.body.len() as u64 != pack.compressed_bytes {
                return Err("Hub pack refused or incomplete".into());
            }
            activated = packs::apply_pack_bytes_v1(
                &self.conn,
                &self.scope,
                &self.binding,
                &stage.stage_token,
                chunk.chunk_index as usize,
                &response.body,
            )?
            .activated;
        }
        if !activated {
            return Err("Hub packs did not activate".into());
        }
        Ok("packs")
    }

    fn apply_bundle(&self, stage: &packs::StageReceipt, mut body: &[u8]) -> Result<()> {
        let mut activated = false;
        for batch in stage.chunks.chunks(packs::MAX_BATCH_CHUNKS) {
            let mut payloads = Vec::new();
            for chunk in batch {
                let (header, rest) = body.split_at(44);
                let length = chunk.pack.compressed_bytes as usize;
                if header[..4] != chunk.chunk_index.to_be_bytes()
                    || header[4..12] != chunk.pack.compressed_bytes.to_be_bytes()
                    || header[12..44]
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect::<String>()
                        != chunk.pack.sha256
                {
                    return Err("bundle framing differs from signed manifest".into());
                }
                let (pack, rest) = rest.split_at(length);
                payloads.push(pack);
                body = rest;
            }
            activated = packs::apply_packs_batch_v1(
                &self.conn,
                &self.scope,
                &self.binding,
                &stage.stage_token,
                batch[0].chunk_index as usize,
                &payloads,
            )?
            .activated;
        }
        if !activated {
            return Err("Hub bundle did not activate".into());
        }
        Ok(())
    }
}

fn hub(input: &Value, dir: &Path) -> Result<Value> {
    let started = Instant::now();
    eprintln!("phase: hub_mirror");
    let pairing: HubPairing = serde_json::from_value(input["pairing"].clone())?;
    let [grant] = pairing.vehicle_grants.as_slice() else {
        return Err("expected one Hub vehicle".into());
    };
    let car = grant.local_car_id;
    let scope = SourceScope::new(&pairing.source_identity(), car)?;
    let path = scope.mirror_path(dir);
    let conn = Connection::open(&path)?;
    conn.execute_batch(
        "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
         PRAGMA cache_size=-64000; PRAGMA temp_store=MEMORY; PRAGMA mmap_size=268435456;",
    )?;
    schema::create_schema(&conn)?;
    schema::run_migrations(&conn)?;
    pairing::record_pairing_claiming_mirror(&conn, &pairing, Some(&path))?;
    let binding = PageBinding {
        pairing_id: pairing.pairing_id.clone(),
        route_vehicle_id: grant.vehicle_id.clone(),
        origin: pairing.origin.clone(),
        tls_leaf_sha256: pairing.tls_leaf_sha256.clone(),
    };
    // Apply CA and key-pinning after every Easy reset (see request).
    let mut hub = Hub {
        transport: HubTransport {
            origin: pairing.origin,
            bearer: input["bearer"].as_str().ok_or("missing bearer")?.into(),
            easy: Easy::new(),
            bytes: 0,
            ca: dir.join("hub-leaf.pem"),
            key_pin: input["key_pin"]
                .as_str()
                .ok_or("missing server key pin")?
                .into(),
        },
        conn,
        scope,
        binding,
        vehicle: grant.vehicle_id.clone(),
        dir: dir.into(),
    };
    eprintln!("phase: apply_vehicles");
    let vehicles = PageRequest {
        route: PageRoute::Vehicles,
        root_id: None,
        from_ms: 0,
        to_ms: i64::MAX,
        limit: 1,
        cursor: None,
        if_none_match: None,
        head_identity: None,
        root_revision: None,
    };
    apply::apply_page_bytes_v1(
        &hub.conn,
        &hub.scope,
        &hub.binding,
        &vehicles,
        200,
        None,
        input["vehicles_document"]
            .as_str()
            .ok_or("missing vehicles document")?
            .as_bytes(),
    )?;
    eprintln!("phase: recent_pages");
    recent::open_recent_window(
        &hub.conn,
        &hub.scope,
        &hub.binding.pairing_id,
        &hub.vehicle,
        now_ms(),
    )?;
    hub.pages()?;
    if latest(&hub.conn, car, "drive")?.is_none() || latest(&hub.conn, car, "charge")?.is_none() {
        return Err("Hub recent window did not produce both history lists".into());
    }
    let first = started.elapsed().as_millis();
    let mode = hub.bootstrap()?;
    eprintln!("phase: full_tail");
    hub.pages()?;
    let full = started.elapsed().as_millis();
    let full_bytes = hub.transport.bytes;
    eprintln!("phase: noop_return");
    let mut noops = Vec::new();
    for _ in 0..3 {
        let started = Instant::now();
        let before = hub.transport.bytes;
        hub.keys()?;
        let (request, _, control) = hub.control()?;
        if !matches!(control, sync::Control::NoOp) || request.profile_upgrade || hub.pages()? != 0 {
            return Err("Hub return was not a signed no-op with unchanged history".into());
        }
        noops.push((started.elapsed().as_millis(), hub.transport.bytes - before));
    }
    noops.sort_unstable();
    Ok(
        json!({"first_ms": first, "full_ms": full, "full_bytes": full_bytes,
        "noop_ms": noops[1].0, "noop_bytes": noops[1].1,
        "drive_end_ms": latest(&hub.conn, car, "drive")?, "pack_transport": mode}),
    )
}

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let mut raw = String::new();
    io::stdin().read_to_string(&mut raw)?;
    let input: Value = serde_json::from_str(&raw)?;
    let dir = Path::new(&args[2]);
    let output = match args[1].as_str() {
        "hub" => hub(&input, dir)?,
        phase => direct(&input, dir, phase, args[3].parse()?)?,
    };
    println!("{output}");
    Ok(())
}

fn main() -> Result<()> {
    run().map_err(|error| {
        if let Some(error) = error.downcast_ref::<curl::Error>() {
            eprintln!("error_code: curl_{}", error.code());
        } else if let Some(error) = error.downcast_ref::<sync::SyncError>() {
            eprintln!(
                "error_code: {}",
                format!("{error:?}").split(['(', ' ', '{']).next().unwrap()
            );
        } else if let Some(error) = error.downcast_ref::<pages::PageError>() {
            eprintln!(
                "error_code: {}",
                format!("{error:?}").split(['(', ' ', '{']).next().unwrap()
            );
        } else if error.is::<rusqlite::Error>() {
            eprintln!("error_code: sqlite");
        }
        error
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_closed_history_from_the_real_app_schema() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        schema::create_schema(&conn)?;
        schema::run_migrations(&conn)?;
        conn.execute_batch(
            "INSERT INTO drives(id,car_id,start_date_ms,end_date_ms) VALUES (1,1,10,20),(2,2,10,90);
             INSERT INTO charges(id,car_id,start_date_ms,end_date_ms)
             VALUES (1,1,10,30),(2,1,50,NULL),(3,2,10,100);",
        )?;
        assert_eq!(latest(&conn, 1, "drive")?, Some(20));
        assert_eq!(latest(&conn, 1, "charge")?, Some(30));
        Ok(())
    }
}
