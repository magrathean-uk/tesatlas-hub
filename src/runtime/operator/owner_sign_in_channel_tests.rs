// SPDX-License-Identifier: AGPL-3.0-only

// `setup begin` and `setup complete` on the operator channel.

/// Both are gated as `setup` is: refused `window_closed` outside an Open
/// window before the backend is asked, and the returned address, which holds
/// the code, is neither printed nor readable as text on the wire.
#[test]
fn owner_sign_in_operator_channel_needs_an_open_window() {
    let rig = Rig::new();
    std::fs::create_dir_all(rig.data()).expect("data dir");
    let _server = rig.serve();
    rig.forward(&OperatorRequest::WindowTrust { document: encoded(&rig.trust) }).expect("trust");
    let text = "tesla://auth/callback?code=synthetic-code-0002&state=synthetic-state";
    let complete = OperatorRequest::OwnerSignInComplete {
        input: FleetSignInInput(text.to_owned()), vehicle_id: Some(7), all_vehicles: false,
    };
    assert!(!format!("{complete:?}").contains("synthetic-code-0002"));
    assert!(!serde_json::to_string(&complete).expect("wire").contains("synthetic-code-0002"));
    for request in [&OperatorRequest::OwnerSignInBegin, &complete] {
        assert_eq!(rig.forward(request).unwrap_err().code, "window_closed");
    }
    assert!(rig.calls.all().is_empty(), "nothing reached the backend");
    rig.forward(&OperatorRequest::WindowOpen { grant: encoded(&rig.grant(3_600)) }).expect("open");
    for request in [&OperatorRequest::OwnerSignInBegin, &complete] {
        rig.forward(request).expect("forwarded inside the window");
    }
    assert_eq!(rig.calls.all(), vec!["owner_begin".to_owned(), format!("owner_complete:{}:Some(7):false", text.len())]);
}
