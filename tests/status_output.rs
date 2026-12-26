// SPDX-License-Identifier: AGPL-3.0-only

//! `status` is one JSON document: the Mac app decodes all it reads from
//! standard output and standard error together. A refused physical head makes
//! the store log at info level while `status` reads it, so `status` writes no
//! log line unless `RUST_LOG` asks for one.

#![cfg(unix)]

use std::{fs, io::Read, os::unix::fs::PermissionsExt, process::Command};

use rusqlite::params;
use tesatlas_hub::{db::HubStore, import::source_db::importer::repair_journey_fixture as journey};
use uuid::Uuid;

#[test]
fn status_of_a_refused_head_is_one_json_document() {
    let base = if cfg!(target_os = "macos") { "/private/tmp".into() } else { std::env::temp_dir() };
    let home = tempfile::TempDir::new_in(base).expect("temporary folder");
    // The raw stage refuses a folder outside the caller's group (macOS `/tmp`).
    std::os::unix::fs::chown(home.path(), None, Some(rustix::process::getegid().as_raw()))
        .expect("group");
    for name in ["data", "stage"] {
        fs::create_dir(home.path().join(name)).expect("folder");
        fs::set_permissions(home.path().join(name), fs::Permissions::from_mode(0o700))
            .expect("private folder");
    }
    let data = home.path().join("data");
    let vehicle = journey::seed_repair_journey(&data, &home.path().join("stage"));
    assert_eq!(journey::current_head(&data, vehicle).map(|head| head.1), Some(true));
    // A committed import whose head is not published yet refuses the head.
    let catalogue = HubStore::initialize(&data).expect("store").open().expect("catalogue");
    // The fixture has a 1.4 head only; `status` lists the cars with a 1.x one.
    catalogue.execute(
        "INSERT INTO sync_manifests(snapshot_id, vehicle_id, head_sequence, manifest_json)
         VALUES (?1, ?2, 0, x'7b7d')",
        params![Uuid::new_v4().to_string(), vehicle.to_string()],
    ).expect("published car");
    catalogue.execute(
        "INSERT INTO hub_metadata(key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![
            format!("physical_v3_import_revision:{vehicle}"),
            serde_json::json!({ "run_id": Uuid::new_v4() }).to_string(),
        ],
    ).expect("unpublished import");
    let config = home.path().join("config.toml");
    fs::write(
        &config,
        format!("data_dir = {data:?}\nbind = '127.0.0.1:18443'\n\n[collector]\ninterval_seconds = 0\n"),
    ).expect("config");
    fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).expect("private config");

    let command = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_tesatlas-hub"));
        command.arg("--config").arg(&config).arg("status").env_clear().env("HOME", home.path());
        command
    };

    // The Mac app reads both streams through one pipe.
    let (mut reader, writer) = std::io::pipe().expect("pipe");
    let mut child = command()
        .stdout(writer.try_clone().expect("pipe"))
        .stderr(writer)
        .spawn()
        .expect("status");
    let mut both = Vec::new();
    reader.read_to_end(&mut both).expect("output");
    assert!(child.wait().expect("status").success());
    let report: serde_json::Value = serde_json::from_slice(&both)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&both)));
    assert_eq!(report["vehicles"][0]["delivery"]["reason"], "head_refused");
    // `get` tells a null revision (an unbound build) from a missing key.
    assert_eq!(report.get("sourceCommit"), Some(&serde_json::json!(tesatlas_hub::source_commit())));

    // Asked for, the log lines go to standard error.
    let output = command().env("RUST_LOG", "info").output().expect("status");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    serde_json::from_slice::<serde_json::Value>(&output.stdout).expect("one JSON document");
    assert!(stderr.contains("physical 1.4 head refused"), "{stderr}");
}
