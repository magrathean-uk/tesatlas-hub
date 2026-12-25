// SPDX-License-Identifier: AGPL-3.0-only

//! The loopback token endpoint of a journey's token refresh. Compiled only with
//! the test-only `journey-doubles` feature. A login that the take-over copied
//! is refreshed at the collector's first request, at Tesla's pinned endpoint,
//! so a journey that records with such a login needs its own in that place.
//! Everything else about the refresh is unchanged: the fence, the check of the
//! answer's issuer and the stored pair.

use std::sync::OnceLock;

use reqwest::Client;
use url::{Host, Url};

static DOUBLE: OnceLock<Url> = OnceLock::new();

/// Installs the double for this process. Anything but a loopback `http` URL is
/// refused.
#[doc(hidden)]
pub fn install_journey_token_double(value: &str) -> Result<(), &'static str> {
    let url = loopback(value)?;
    DOUBLE.get_or_init(|| url);
    Ok(())
}

fn loopback(value: &str) -> Result<Url, &'static str> {
    const REFUSED: &str = "the journey token double must be a loopback http URL";
    let url = Url::parse(value).map_err(|_| REFUSED)?;
    let local = match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    };
    if url.scheme() == "http" && local { Ok(url) } else { Err(REFUSED) }
}

/// Where a refresh is really sent, and with which client.
pub(crate) fn redirect(client: Client, endpoint: Url) -> (Client, Url) {
    redirected(DOUBLE.get(), client, endpoint)
}

/// The auth client that may send plain `http`, for the double alone.
fn redirected(double: Option<&Url>, client: Client, endpoint: Url) -> (Client, Url) {
    match double {
        // The double's URL is loopback; a build of the client cannot fail here
        // without failing for the collector's own client first.
        Some(double) => (
            super::wire::build_auth_client(true).unwrap_or(client),
            double.clone(),
        ),
        None => (client, endpoint),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journey_token_double_takes_the_place_of_the_refresh_endpoint_only_when_installed() {
        let tesla = Url::parse("https://auth.tesla.com/oauth2/v3/token").expect("URL");
        crate::crypto::install_default_provider();
        let client = super::super::wire::build_auth_client(false).expect("client");
        assert_eq!(redirected(None, client.clone(), tesla.clone()).1, tesla);
        let double = loopback("http://127.0.0.1:9/oauth2/v3/token").expect("loopback");
        assert_eq!(redirected(Some(&double), client, tesla).1, double);
    }

    #[test]
    fn journey_token_double_refuses_anything_but_loopback_http() {
        for value in ["https://127.0.0.1:9/", "http://localhost:9/", "http://192.168.1.2/", "http://auth.tesla.com/", "text"] {
            assert!(loopback(value).is_err(), "{value}");
        }
    }
}
