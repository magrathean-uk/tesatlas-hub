// SPDX-License-Identifier: AGPL-3.0-only

//! The sign-in client's transport: HTTP/2 over TLS 1.3 or nothing sent, one
//! POST whatever the server does, and the class of each HTTP/2 failure (R33,
//! R45 rows 1 and 6). Every server is the loopback stub of `tls_stub`.

use std::time::Duration;

use super::*;
use crate::legacy_auth::tls_stub::{
    Alpn, CANCEL, Cut, INTERNAL_ERROR, NO_ERROR, REFUSED_STREAM, Script, Stub, Version,
};

const BODY: &str = r#"{"access_token":"AT1","refresh_token":"refresh-1","expires_in":28800}"#;

fn client_for(stub: &Stub, total: Duration) -> Client {
    auth_client_builder_with_timeouts(false, Duration::from_secs(5), total)
        .add_root_certificate(stub.certificate.clone())
        .build()
        .expect("auth client")
}

async fn outcome(stub: &Stub) -> Exchange {
    let client = client_for(stub, Duration::from_secs(10));
    exchange(&client, stub.url.clone(), "refresh-0").await
}

fn ok() -> Script {
    Script::Answer {
        status: 200,
        body: BODY.into(),
    }
}

fn name(outcome: &Exchange) -> &'static str {
    match outcome {
        Exchange::WindowClosedBeforeSend => "window",
        Exchange::NotSent => "not sent",
        Exchange::ConnectTimedOut => "connect timeout",
        Exchange::Unknown => "unknown",
        Exchange::Answer(RawAnswer {
            body: AnswerBody::TooLarge,
            ..
        }) => "too large",
        Exchange::Answer(_) => "answer",
    }
}

#[tokio::test]
async fn login_h2_is_offered_alone_and_one_post_is_answered() {
    let stub = Stub::spawn(Alpn::H2, Version::Tls13, ok());
    let Exchange::Answer(answer) = outcome(&stub).await else {
        panic!("no answer");
    };
    assert_eq!(answer.status, StatusCode::OK);
    assert!(matches!(answer.body, AnswerBody::Complete(body) if body.as_slice() == BODY.as_bytes()));
    stub.seen(|seen| {
        assert_eq!(seen.offered, [["h2"]]);
        assert_eq!((seen.connections, seen.requests), (1, 1));
    })
    .await;
}

/// The token stays usable: nothing inside TLS reaches a server that cannot do
/// both TLS 1.3 and HTTP/2, and the attempt is classed as not sent.
#[tokio::test]
async fn login_h2_sends_nothing_to_a_server_without_tls13_and_h2() {
    for (label, alpn, version) in [
        ("http/1.1 only", Alpn::Http11, Version::Tls13),
        ("TLS 1.2 only", Alpn::H2, Version::Tls12),
        ("ALPN ignored", Alpn::Ignored, Version::Tls13),
    ] {
        let stub = Stub::spawn(alpn, version, ok());
        assert_eq!(name(&outcome(&stub).await), "not sent", "{label}");
        stub.seen(|seen| {
            assert_eq!(seen.application_bytes, 0, "{label}");
            assert_eq!(seen.connections, 1, "{label}");
        })
        .await;
    }
}

/// No automatic retry, at any layer: a code or refresh token goes out once.
#[tokio::test]
async fn login_h2_never_sends_a_request_again() {
    for (label, script) in [
        ("REFUSED_STREAM", Script::Reset(REFUSED_STREAM)),
        ("GOAWAY after the request", Script::GoAway(NO_ERROR)),
        ("GOAWAY with an error", Script::GoAway(INTERNAL_ERROR)),
        ("reset after the body", Script::Reset(INTERNAL_ERROR)),
        ("CANCEL after the body", Script::Reset(CANCEL)),
        ("NO_ERROR reset after the body", Script::Reset(NO_ERROR)),
        ("connection closed", Script::Close),
    ] {
        let stub = Stub::spawn(Alpn::H2, Version::Tls13, script);
        assert_eq!(name(&outcome(&stub).await), "unknown", "{label}");
        stub.seen(|seen| assert_eq!((seen.connections, seen.requests), (1, 1), "{label}"))
            .await;
    }
}

/// GOAWAY as the connection opens races the request, so none or one POST goes
/// out; nothing proves which, so the outcome stays unknown.
#[tokio::test]
async fn login_h2_goaway_before_the_request_is_not_followed_by_another() {
    let stub = Stub::spawn(Alpn::H2, Version::Tls13, Script::GoAwayFirst);
    let client = client_for(&stub, Duration::from_secs(2));
    let outcome = exchange(&client, stub.url.clone(), "refresh-0").await;
    assert_eq!(name(&outcome), "unknown");
    stub.seen(|seen| {
        assert_eq!(seen.connections, 1);
        assert!(seen.requests <= 1, "{}", seen.requests);
    })
    .await;
}

/// A part of a body is never taken for the whole of it.
#[tokio::test]
async fn login_h2_an_answer_cut_in_the_middle_is_unknown() {
    for (label, cut) in [
        ("reset", Cut::Reset(INTERNAL_ERROR)),
        ("CANCEL", Cut::Reset(CANCEL)),
        ("NO_ERROR reset", Cut::Reset(NO_ERROR)),
        ("GOAWAY", Cut::GoAway(NO_ERROR)),
        ("closed", Cut::Close),
    ] {
        let stub = Stub::spawn(Alpn::H2, Version::Tls13, Script::Partial(cut));
        assert_eq!(name(&outcome(&stub).await), "unknown", "{label}");
        stub.seen(|seen| assert_eq!((seen.connections, seen.requests), (1, 1), "{label}"))
            .await;
    }
}

#[tokio::test]
async fn login_h2_an_oversize_answer_and_a_silent_server_keep_their_classes() {
    let large = Script::Answer {
        status: 200,
        body: vec![b' '; MAX_TOKEN_RESPONSE_BYTES + 1],
    };
    let stub = Stub::spawn(Alpn::H2, Version::Tls13, large);
    assert_eq!(name(&outcome(&stub).await), "too large");

    let stub = Stub::spawn(Alpn::H2, Version::Tls13, Script::Silent);
    let client = client_for(&stub, Duration::from_millis(500));
    let outcome = exchange(&client, stub.url.clone(), "refresh-0").await;
    assert_eq!(name(&outcome), "unknown");
    stub.seen(|seen| assert_eq!((seen.connections, seen.requests), (1, 1)))
        .await;
}

/// The loopback doubles of the tests stay on plain HTTP/1.1, and the Fleet
/// code exchange keeps the client it had.
#[tokio::test]
async fn login_h2_leaves_the_fleet_sign_in_client_on_http11() {
    let stub = Stub::spawn(Alpn::Http11, Version::Tls12, ok());
    let client = fleet_sign_in_client_builder(false)
        .add_root_certificate(stub.certificate.clone())
        .build()
        .unwrap();
    let _ = client.post(stub.url.clone()).timeout(Duration::from_secs(1)).send().await;
    stub.seen(|seen| {
        assert_eq!(seen.offered, [["http/1.1"]]);
        assert!(seen.application_bytes > 0);
    })
    .await;
}
