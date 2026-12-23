// SPDX-License-Identifier: AGPL-3.0-only

//! Publication independent of collection (G2-6 6A S9): which Serve start runs the
//! publication task. Every store here is a temporary synthetic one.

use std::{
    net::{Ipv4Addr, SocketAddr, TcpListener},
    time::Duration,
};

use super::super::serve_for_admitted_user;
use super::{admitted_server_fixture, local_plain_server_config, wait_for_tcp_listener};
use crate::{
    db::HubStore,
    protocol::{CursorKey, Sha256Digest},
};

const VIN: &str = "5YJ3E1EA7KF000001";
const T0: i64 = 1_800_000_000_000;

fn free_bind() -> SocketAddr {
    let reservation = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("reserve port");
    let bind = reservation.local_addr().expect("reserved address");
    drop(reservation);
    bind
}

#[tokio::test]
async fn collectorless_serve_drains_the_outbox_at_start() {
    let temporary = crate::private_tempdir().expect("temporary Hub");
    let (admission, data) = admitted_server_fixture(&temporary);
    let store = HubStore::initialize(&data).expect("store");
    let key =
        crate::legacy_owner_credentials::load_or_create_cursor_key(&data).expect("cursor key");
    let vehicle_id = crate::collector::v2_base_with_pending_work(&store, &key, 9, VIN, None, T0);
    crate::collector::add_pending_observation(&store, 9, VIN, T0 + 60_000, "P", 0);
    let pending = |store: &HubStore| -> i64 {
        store
            .open()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM sync_mutations WHERE vehicle_id = ?1 AND published = 0",
                [vehicle_id.to_string()],
                |row| row.get(0),
            )
            .unwrap()
    };
    assert!(pending(&store) > 0, "derived work is waiting");
    store.instrumentation().reset();

    let bind = free_bind();
    let config = local_plain_server_config(data.clone(), bind);
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
    let serving = store.clone();
    let server = tokio::spawn(async move {
        serve_for_admitted_user(
            serving,
            &config,
            Sha256Digest::of_bytes(b"collector-less publication test"),
            admission,
            None,
            async move {
                let _ = shutdown_rx.await;
            },
        )
        .await
    });
    wait_for_tcp_listener(bind).await;
    tokio::time::timeout(Duration::from_secs(30), async {
        while pending(&store) > 0 {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("the pending work is published after the Hub starts listening");
    assert_eq!(
        store.instrumentation().snapshot().publication_task_starts,
        1
    );

    shutdown_tx.send(()).expect("signal shutdown");
    server.await.expect("server task").expect("server shutdown");
    let counts = store.instrumentation().snapshot();
    assert_eq!(counts.publication_task_starts, 1);
    assert_eq!(
        counts.publication_task_exits, 1,
        "the task was joined with the server"
    );
}

#[tokio::test]
async fn serve_with_a_collector_supplied_key_starts_no_publication_task() {
    let temporary = crate::private_tempdir().expect("temporary Hub");
    let (admission, data) = admitted_server_fixture(&temporary);
    let store = HubStore::initialize(&data).expect("store");
    let key = CursorKey::from_bytes([77; 32]);
    store.instrumentation().reset();
    let bind = free_bind();
    let config = local_plain_server_config(data.clone(), bind);
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
    let serving = store.clone();
    let server = tokio::spawn(async move {
        serve_for_admitted_user(
            serving,
            &config,
            Sha256Digest::of_bytes(b"collector-owned replay test"),
            admission,
            Some(key),
            async move {
                let _ = shutdown_rx.await;
            },
        )
        .await
    });
    wait_for_tcp_listener(bind).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        store.instrumentation().snapshot().publication_task_starts,
        0
    );
    shutdown_tx.send(()).expect("signal shutdown");
    server.await.expect("server task").expect("server shutdown");
    assert_eq!(
        store.instrumentation().snapshot().publication_task_starts,
        0
    );
}
