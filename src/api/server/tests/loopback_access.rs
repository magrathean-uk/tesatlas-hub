// SPDX-License-Identifier: AGPL-3.0-only

use super::*;

#[tokio::test]
async fn plain_loopback_server_rejects_missing_bearer_and_wrong_host() {
    let temporary = crate::private_tempdir().expect("temporary plain server root");
    let (admission, store_path) = admitted_server_fixture(&temporary);
    let reservation = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("reserve port");
    let bind = reservation.local_addr().expect("reserved address");
    drop(reservation);
    let config = local_plain_server_config(store_path, bind);
    let local_token_path = config.data_dir.join("secrets/local-api-token");
    let store = HubStore::initialize(&config.data_dir).expect("store");
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
    let server_task = tokio::spawn(async move {
        serve_with_cursor_key(
            store,
            &config,
            Sha256Digest::of_bytes(b"plain local access test"),
            None,
            Some(admission),
            async move {
                let _ = shutdown_rx.await;
            },
        )
        .await
    });

    wait_for_tcp_listener(bind).await;
    let client = reqwest::Client::new();
    let url = format!("http://{bind}/v1/vehicles");
    let absent = client
        .get(&url)
        .send()
        .await
        .expect("request without bearer");
    assert_eq!(absent.status(), StatusCode::UNAUTHORIZED);
    let health = client
        .get(format!("http://{bind}/healthz"))
        .send()
        .await
        .expect("public health probe");
    assert_eq!(health.status(), StatusCode::OK);
    let wrong_host = client
        .get(&url)
        .header(header::HOST, "evil.example")
        .send()
        .await
        .expect("request with wrong host");
    assert_eq!(wrong_host.status(), StatusCode::BAD_REQUEST);
    let duplicate_host = client
        .get(&url)
        .header(header::HOST, bind.to_string())
        .header(header::HOST, "evil.example")
        .send()
        .await
        .expect("request with duplicate Host headers");
    assert_eq!(duplicate_host.status(), StatusCode::BAD_REQUEST);
    let token = fs::read_to_string(&local_token_path).expect("private local bearer file");
    let mode = fs::metadata(&local_token_path)
        .expect("local bearer metadata")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    let authorized = client
        .get(&url)
        .bearer_auth(token.trim_end())
        .send()
        .await
        .expect("request with local bearer");
    assert_eq!(authorized.status(), StatusCode::OK);

    shutdown_tx.send(()).expect("signal shutdown");
    server_task
        .await
        .expect("server task")
        .expect("server shuts down");
}

/// M08-T22: work handed to Serve as its listening hook runs only once the
/// listener accepts connections, so the start's runtime inventory can never
/// delay the opening of the API.
#[tokio::test]
async fn serve_runs_its_listening_hook_only_once_the_listener_accepts() {
    let temporary = crate::private_tempdir().expect("temporary plain server root");
    let (admission, store_path) = admitted_server_fixture(&temporary);
    let reservation = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("reserve port");
    let bind = reservation.local_addr().expect("reserved address");
    drop(reservation);
    let config = local_plain_server_config(store_path, bind);
    let store = HubStore::initialize(&config.data_dir).expect("store");
    let (accepted_tx, accepted_rx) = std::sync::mpsc::channel();
    let on_listening: ListeningHook = Box::new(move || {
        let accepted = TcpStream::connect_timeout(&bind, Duration::from_millis(500)).is_ok();
        accepted_tx.send(accepted).expect("report the hook's connection");
    });
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
    let server_task = tokio::spawn(async move {
        serve_for_admitted_user_at(
            store,
            &config,
            Sha256Digest::of_bytes(b"listening hook test"),
            admission,
            None,
            None,
            Some(on_listening),
            async move {
                let _ = shutdown_rx.await;
            },
        )
        .await
    });
    let accepted = tokio::task::spawn_blocking(move || {
        accepted_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("Serve runs its listening hook")
    })
    .await
    .expect("hook report");
    assert!(accepted, "the hook ran before the listener accepted");
    shutdown_tx.send(()).expect("signal shutdown");
    server_task
        .await
        .expect("server task")
        .expect("server shuts down");
}

/// A start that was cut short after the token file was made, before the token
/// was written, must not stop every later start.
#[test]
fn an_empty_token_file_is_replaced_and_a_damaged_one_is_named() {
    let temporary = crate::private_tempdir().expect("temporary data folder");
    let bind = SocketAddr::from((Ipv4Addr::LOCALHOST, 7_890));
    let secrets = temporary.path().join("secrets");
    let token_path = secrets.join("local-api-token");
    private_test_directory(&secrets);
    fs::write(&token_path, b"").expect("empty token file");
    fs::set_permissions(&token_path, fs::Permissions::from_mode(0o600)).expect("private token file");

    LocalLoopbackAccess::load_or_create(temporary.path(), bind).expect("a new token is made");
    let token = fs::read_to_string(&token_path).expect("token");
    assert_eq!(token.len(), 65);
    assert_eq!(fs::metadata(&token_path).expect("metadata").permissions().mode() & 0o777, 0o600);
    assert_eq!(fs::read_dir(&secrets).expect("secrets").count(), 1, "no temporary file is left");
    LocalLoopbackAccess::load_or_create(temporary.path(), bind).expect("the token is read again");
    assert_eq!(fs::read_to_string(&token_path).expect("token"), token, "and kept");

    fs::write(&token_path, b"not a token").expect("damaged token file");
    let error = LocalLoopbackAccess::load_or_create(temporary.path(), bind)
        .err()
        .expect("a damaged file is refused")
        .to_string();
    assert!(error.contains("secrets/local-api-token"), "{error}");
}

/// A browser never sends the bearer with its preflight, so the loopback bearer
/// check must leave the answer to the CORS layer.
#[tokio::test]
async fn the_loopback_listener_answers_a_preflight_by_its_origin() {
    let temporary = crate::private_tempdir().expect("temporary data folder");
    let bind = SocketAddr::from((Ipv4Addr::LOCALHOST, 7_891));
    let store = HubStore::initialize(temporary.path()).expect("store");
    let access = LocalLoopbackAccess::load_or_create(temporary.path(), bind).expect("local access");
    let mut config = local_plain_server_config(temporary.path().to_owned(), bind);
    config.http.allowed_origins = vec!["http://localhost:5173".to_owned()];
    let app = router_for_state(
        AppState::new(store, false, false, false, None, None, None, None),
        CorsPolicy::for_config(&config),
    )
    .layer(axum::middleware::from_fn_with_state(
        access,
        require_local_loopback_access,
    ));
    let send = |method: &str, origin: &str, preflight: bool| {
        let mut request = Request::builder()
            .method(method)
            .uri("/v1/vehicles")
            .header(header::HOST, bind.to_string())
            .header(header::ORIGIN, origin);
        if preflight {
            request = request
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "authorization");
        }
        let app = app.clone();
        let request = request.body(Body::empty()).unwrap();
        async move { app.oneshot(request).await.expect("response") }
    };

    let allowed = send("OPTIONS", "http://localhost:5173", true).await;
    assert_eq!(allowed.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        allowed.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "http://localhost:5173"
    );
    let refused = send("OPTIONS", "http://other.example", true).await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert!(!refused.headers().contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
    // Only a preflight passes without the bearer.
    for (method, preflight) in [("OPTIONS", false), ("GET", true)] {
        let status = send(method, "http://localhost:5173", preflight).await.status();
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method}");
    }
}
