// SPDX-License-Identifier: AGPL-3.0-only

//! When the listener's certificate ends. Phones pin that certificate and lose
//! the Hub when it ends, and a new one means pairing them again, so `status`
//! shows the date and, with the doctor, warns ahead of it; `recording-check`
//! names it in one fixed word. None of them makes the service unhealthy.

use sha2::{Digest as _, Sha256};

use crate::config::{HubConfig, TlsListenerConfig, history_lan_public_url};

const DAY_MS: i64 = 24 * 60 * 60 * 1_000;

/// How long before the end the warnings start.
const WARNING_DAYS: i64 = 30;

/// The data folder of the Debian package and of the Docker images, whose
/// configuration the Hub user cannot or should not rewrite.
const PACKAGED_DATA_DIR: &str = "/var/lib/tesatlas-hub";

/// The end of the configured certificate in epoch milliseconds, or `None`
/// without `[tls]` or when the certificate cannot be read.
pub fn certificate_end_ms(config: &HubConfig) -> Option<i64> {
    config.tls.as_ref().and_then(validity_ms).map(|(_, end)| end)
}

fn validity_ms(tls: &TlsListenerConfig) -> Option<(i64, i64)> {
    let pem = crate::server::read_tls_identity_file(
        &tls.certificate_path,
        crate::server::MAX_TLS_CERTIFICATE_CHAIN_BYTES,
        false,
    )
    .ok()?;
    let (start, end) = crate::crypto::listener_certificate_validity(&pem)?;
    Some((start.checked_mul(1_000)?, end.checked_mul(1_000)?))
}

#[derive(Clone, Copy)]
enum State {
    NotYetValid,
    Ended,
    EndsInDays(i64),
}

/// What there is to say about the certificate at `now_ms`, if anything.
fn state(tls: &TlsListenerConfig, now_ms: i64) -> Option<State> {
    let (start, end) = validity_ms(tls)?;
    let left = end.saturating_sub(now_ms);
    if left < 0 {
        Some(State::Ended)
    } else if start > now_ms {
        Some(State::NotYetValid)
    } else if left <= WARNING_DAYS * DAY_MS {
        Some(State::EndsInDays(left.saturating_add(DAY_MS - 1) / DAY_MS))
    } else {
        None
    }
}

/// The fixed word `recording-check` prints.
pub(crate) fn certificate_word(config: &HubConfig, now_ms: i64) -> Option<&'static str> {
    Some(match state(config.tls.as_ref()?, now_ms)? {
        State::NotYetValid => "not_yet_valid",
        State::Ended => "ended",
        State::EndsInDays(_) => "ends_soon",
    })
}

/// The words of `status` and the doctor: from [`WARNING_DAYS`] days before the
/// end, or while the certificate is not yet valid, else `None`.
pub fn certificate_warning(config: &HubConfig, now_ms: i64) -> Option<String> {
    warning_for(config, now_ms, cfg!(target_os = "macos"))
}

fn warning_for(config: &HubConfig, now_ms: i64, mac_hub: bool) -> Option<String> {
    let tls = config.tls.as_ref()?;
    let when = match state(tls, now_ms)? {
        State::NotYetValid => "is not valid yet (check this machine's clock first)".to_owned(),
        State::Ended => "has ended".to_owned(),
        State::EndsInDays(days) => format!("ends in {days} days"),
    };
    Some(format!(
        "the TLS certificate {when}. Phones pin it. {}",
        advice(config, tls, mac_hub, has_receipt(config, tls))
    ))
}

/// What `lan-tls --listen-ip` records beside the files it writes.
#[derive(serde::Deserialize)]
struct Receipt {
    certificate_path: std::path::PathBuf,
    certificate_sha256: String,
    private_key_path: std::path::PathBuf,
}

/// Whether the configured files are still the ones `lan-tls --listen-ip` wrote.
/// The file name alone does not show it: an owner can install a certificate of
/// their own under it.
fn has_receipt(config: &HubConfig, tls: &TlsListenerConfig) -> bool {
    let read = |path: &std::path::Path, maximum, private| {
        crate::server::read_tls_identity_file(path, maximum, private).ok()
    };
    let Some(id) = tls
        .certificate_path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix("lan-tls-")?.strip_suffix("-certificate.pem"))
    else {
        return false;
    };
    let path = config.data_dir.join("tls").join(format!("lan-tls-{id}.receipt.json"));
    let Some(receipt) =
        read(&path, 8192, true).and_then(|bytes| serde_json::from_slice::<Receipt>(&bytes).ok())
    else {
        return false;
    };
    receipt.certificate_path == tls.certificate_path
        && receipt.private_key_path == tls.private_key_path
        && read(&tls.certificate_path, crate::server::MAX_TLS_CERTIFICATE_CHAIN_BYTES, false)
            .is_some_and(|pem| hex::encode(Sha256::digest(&*pem)) == receipt.certificate_sha256)
}

/// How this Hub's certificate is renewed. `lan-tls --listen-ip` is named only
/// for an identity it made (`receipted`) and would leave in place: elsewhere
/// `--renew` would replace the owner's listener and certificate.
fn advice(config: &HubConfig, tls: &TlsListenerConfig, mac_hub: bool, receipted: bool) -> String {
    const OWN: &str = "Renew it the way you made it, restart the Hub and pair every phone again.";
    const NONE: &str = "lan-tls has no renewal command for this certificate yet: see Private LAN listener in docs/guides/configuration.md.";

    // Both `lan-tls` forms keep their files in the data folder under one prefix.
    let lan_tls = tls.certificate_path.parent() == Some(config.data_dir.join("tls").as_path())
        && tls
            .certificate_path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("lan-tls-") && name.ends_with("-certificate.pem"));
    if !lan_tls {
        return OWN.to_owned();
    }
    // `--host`: the Mac's Bonjour name.
    if url::Url::parse(&tls.public_url)
        .ok()
        .and_then(|url| url.host_str().map(|host| host.ends_with(".local")))
        == Some(true)
    {
        return NONE.to_owned();
    }
    // `--host` writes no receipt, so this comes after it.
    if !receipted {
        return OWN.to_owned();
    }
    let std::net::IpAddr::V4(ip) = config.bind.ip() else {
        return OWN.to_owned();
    };
    let port = config.bind.port();
    if !ip.is_private() || tls.public_url != history_lan_public_url(ip, port) {
        return OWN.to_owned();
    }
    // A Mac Hub that records is refused `--listen-ip`.
    if mac_hub && !config.is_history_only() {
        return NONE.to_owned();
    }
    let command = format!("lan-tls --listen-ip {ip} --port {port} --renew");
    if config.data_dir == std::path::Path::new(PACKAGED_DATA_DIR) {
        format!(
            "Renew it with `{command} --identity-only`, put the printed values in the configuration as docs/guides/install-debian.md shows (Docker: install-docker.md), restart the Hub and pair every phone again."
        )
    } else {
        format!("Renew it with `{command}`, restart the Hub and pair every phone again.")
    }
}

#[cfg(all(test, unix))]
#[path = "certificate_end_tests.rs"]
mod tests;
