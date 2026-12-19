// SPDX-License-Identifier: AGPL-3.0-only

//! Cancelling a pending invitation, listing pending invitations without their
//! secrets, the 24 hour invitation lifetime cap, and a rejected source
//! certificate surfacing as TLS guidance.

use tesatlas_hub::db::{HubStore, PairingScope, StoreError};
use uuid::Uuid;

use super::write_test_identity;
use crate::{
    Cli, Command, ControlCommand, MAX_PAIRING_EXPIRY_SECONDS, PairingCommandError,
    PairingCommandInput, execute_pairing_at, pair_with_configured_tls, PairingRequest, paired_devices_json_at,
    revoke_pairing_json,
};

struct Fixture {
    _temporary: tempfile::TempDir,
    store: HubStore,
    certificate: std::path::PathBuf,
    private_key: std::path::PathBuf,
}

fn fixture() -> Fixture {
    let temporary = tempfile::tempdir().expect("temporary root");
    let store = HubStore::initialize(temporary.path().join("hub")).expect("Hub store");
    let certificate = temporary.path().join("leaf.pem");
    let private_key = temporary.path().join("private-key.pem");
    write_test_identity(&certificate, &private_key);
    Fixture {
        _temporary: temporary,
        store,
        certificate,
        private_key,
    }
}

impl Fixture {
    async fn invite(
        &self,
        label: &str,
        expires_in_seconds: u64,
        created_at_ms: i64,
    ) -> Result<serde_json::Value, PairingCommandError> {
        let mut output = zeroize::Zeroizing::new(Vec::new());
        execute_pairing_at(
            &self.store,
            PairingCommandInput {
                label,
                expires_in_seconds,
                json: true,
                qr: false,
                qr_columns: usize::MAX,
                public_url: "https://hub.example/",
                certificate_path: &self.certificate,
                private_key_path: &self.private_key,
                created_at_ms,
                scope: PairingScope::AllVehicles,
            },
            &mut *output,
        )
        .await?;
        Ok(serde_json::from_slice(&output).expect("pairing JSON"))
    }
}

fn id_of(invitation: &serde_json::Value) -> Uuid {
    Uuid::parse_str(invitation["pairingId"].as_str().expect("pairing id")).expect("uuid")
}

#[tokio::test]
async fn a_revoked_invitation_can_no_longer_be_claimed_and_leaves_the_listing() {
    let fixture = fixture();
    let invitation = fixture.invite("phone", 900, 1_000).await.expect("invite");
    let (id, secret) = (id_of(&invitation), invitation["secret"].as_str().unwrap());

    let output = revoke_pairing_json(&fixture.store, id).expect("revoke the pending invitation");
    let output: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(output["status"], "revoked");
    assert_eq!(output["pairingId"], id.to_string());

    assert!(matches!(
        fixture.store.claim_pairing(id, secret, "late phone", 1_500),
        Err(StoreError::PairingRejected)
    ));
    let listing: serde_json::Value =
        serde_json::from_str(&paired_devices_json_at(&fixture.store, 1_500).unwrap()).unwrap();
    assert_eq!(listing, serde_json::json!([]));

    // The id is gone: a second revoke and a never-issued id are refused, not
    // reported as success.
    for unknown in [id, Uuid::new_v4()] {
        let error = revoke_pairing_json(&fixture.store, unknown).expect_err("not pending");
        assert!(error.to_string().contains("no pending pairing"), "{error}");
    }
}

#[tokio::test]
async fn a_claimed_invitation_cannot_be_revoked_as_pending() {
    let fixture = fixture();
    let invitation = fixture.invite("phone", 900, 1_000).await.expect("invite");
    let id = id_of(&invitation);
    fixture
        .store
        .claim_pairing(id, invitation["secret"].as_str().unwrap(), "phone", 1_500)
        .expect("claim");
    assert!(revoke_pairing_json(&fixture.store, id).is_err());
}

#[tokio::test]
async fn pending_invitations_are_listed_marked_pending_and_without_secrets() {
    let fixture = fixture();
    let live = fixture.invite("live phone", 900, 1_000).await.expect("live");
    let expired = fixture.invite("old phone", 10, 1_000).await.expect("expired");
    let claimed = fixture.invite("claimed", 900, 1_000).await.expect("claimed");
    fixture
        .store
        .claim_pairing(id_of(&claimed), claimed["secret"].as_str().unwrap(), "paired", 1_100)
        .expect("claim");

    // 20 s on: `expired` ran out, `claimed` is a device now, `live` is pending.
    let text = paired_devices_json_at(&fixture.store, 21_000).expect("listing");
    let listing: serde_json::Value = serde_json::from_str(&text).unwrap();
    let entries = listing.as_array().expect("array");
    assert_eq!(entries.len(), 2, "{text}");
    assert_eq!(entries[0]["display_name"], "paired");
    assert!(entries[0].get("status").is_none(), "devices keep their shape");
    assert_eq!(entries[1]["status"], "pending");
    assert_eq!(entries[1]["pairing_id"], id_of(&live).to_string());
    assert_eq!(entries[1]["label"], "live phone");
    assert_eq!(entries[1]["all_vehicles"], true);
    assert_eq!(entries[1]["expires_at_ms"], 901_000);
    assert!(entries[1].get("device_id").is_none());
    for hidden in [live["secret"].as_str().unwrap(), expired["secret"].as_str().unwrap()] {
        assert!(!text.contains(hidden), "the listing must not show a secret");
    }
    for member in entries[1].as_object().unwrap().keys() {
        assert!(
            !member.contains("secret") && !member.contains("sha256") && !member.contains("digest"),
            "{member}"
        );
    }
}

#[test]
fn revoke_pairing_parses_one_invitation_id_without_vehicle_selection() {
    let cli = Cli::try_parse_from([
        "tesatlas-hub",
        "control",
        "revoke-pairing",
        "00000000-0000-4000-8000-000000000001",
    ])
    .expect("revoke-pairing CLI");
    assert!(matches!(
        cli.command,
        Command::Control {
            command: ControlCommand::RevokePairing { .. },
            ..
        }
    ));
    assert!(Cli::try_parse_from(["tesatlas-hub", "control", "revoke-pairing"]).is_err());
}

#[tokio::test]
async fn an_invitation_may_live_exactly_24_hours_and_no_longer() {
    assert_eq!(MAX_PAIRING_EXPIRY_SECONDS, 86_400);
    let fixture = fixture();
    let accepted = fixture
        .invite("at the cap", MAX_PAIRING_EXPIRY_SECONDS, 1_000)
        .await
        .expect("24 hours is accepted");
    assert_eq!(accepted["expiresAtMs"], 1_000 + 86_400_000);

    for seconds in [MAX_PAIRING_EXPIRY_SECONDS + 1, u64::MAX] {
        let error = fixture
            .invite("too long", seconds, 1_000)
            .await
            .expect_err("above 24 hours is refused");
        assert!(matches!(error, PairingCommandError::ExpiryTooLong), "{error:?}");
        let message = error.to_string();
        assert!(message.contains("86400") && message.contains("24 hours"), "{message}");
    }
    // Only the accepted invitation was stored.
    assert_eq!(fixture.store.list_pending_pairings(2_000).unwrap().len(), 1);
}

#[tokio::test]
async fn the_cap_is_refused_before_the_missing_tls_configuration() {
    let fixture = fixture();
    let error = pair_with_configured_tls(
        &fixture.store,
        None,
        PairingRequest {
            label: "phone",
            expires_in_seconds: MAX_PAIRING_EXPIRY_SECONDS + 1,
            format: crate::PairingFormat::Json,
            qr_columns: usize::MAX,
            scope: PairingScope::AllVehicles,
        },
        &mut Vec::new(),
    )
    .await
    .expect_err("refused");
    assert!(error.to_string().contains("24 hours"), "{error}");
}

/// A PostgreSQL stand-in that offers TLS and then presents a self-signed
/// certificate no trust store knows, as a Debian or Ubuntu "snakeoil"
/// certificate does. It serves one connection.
#[cfg(unix)]
fn snakeoil_postgres() -> (u16, std::thread::JoinHandle<()>) {
    use std::io::{Read, Write};
    use std::sync::Arc;

    let rcgen::CertifiedKey { cert, signing_key } =
        rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()]).expect("certificate");
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(
        rustls::pki_types::PrivatePkcs8KeyDer::from(signing_key.serialize_der()),
    );
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .expect("protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert.der().clone()], key)
    .expect("server identity");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listener");
    let port = listener.local_addr().expect("address").port();
    let server = std::thread::spawn(move || {
        let (mut tcp, _) = listener.accept().expect("accept");
        let mut request = [0_u8; 8];
        tcp.read_exact(&mut request).expect("SSLRequest");
        tcp.write_all(b"S").expect("offer TLS");
        let mut connection = rustls::ServerConnection::new(Arc::new(config)).expect("session");
        // The client refuses the certificate, so this ends in an error.
        let _ = connection.complete_io(&mut tcp);
    });
    (port, server)
}

#[cfg(unix)]
#[tokio::test]
async fn a_rejected_source_certificate_is_named_in_the_source_check_guidance() {
    use std::time::Duration;
    use tesatlas_hub::{
        credentials::SourceDbPassword, source_db_connection::ReadOnlySource,
        source_db_reader::{SourceDbReadLimits, check_source_history_compatibility},
    };

    let (port, server) = snakeoil_postgres();
    let source = ReadOnlySource::parse(&format!(
        "postgresql://reader@127.0.0.1:{port}/sourcedb?sslmode=verify-full"
    ))
    .expect("source URL");
    let password = SourceDbPassword::from_bytes(b"fixture-password").expect("password");
    let limits = SourceDbReadLimits {
        connect_timeout: Duration::from_secs(5),
        ..SourceDbReadLimits::default()
    };
    let error = check_source_history_compatibility(&source, &password, 1, limits)
        .await
        .expect_err("the certificate is not trusted");
    server.join().expect("server thread");

    assert!(error.is_tls_certificate_rejection(), "{error:?}");
    // The refresh and migrate errors say it too.
    let shown = error.to_string();
    assert!(shown.contains("certificate"), "{shown}");
    assert!(shown.contains("Choose how the Hub reaches the database"), "{shown}");

    let (status, reason, _, guidance) = crate::source_check_failure_details(&error);
    assert_eq!((status, reason), ("unavailable", "source_unavailable"));
    assert!(guidance.contains("certificate"), "{guidance}");
    assert!(guidance.contains("Choose how the Hub reaches the database"), "{guidance}");
    // Other unavailable causes keep the general hint.
    let general = crate::source_check_failure_details(&tesatlas_hub::source_db_reader::SourceDbReaderError::ConnectTimedOut).3;
    assert!(!general.contains("certificate was rejected"), "{general}");
}
