// SPDX-License-Identifier: AGPL-3.0-only

//! The transport of the Owner API data client. It negotiates its protocol,
//! offering `h2` first; the token request has a stricter client of its own
//! (`legacy_auth`).

use reqwest::{Client, ClientBuilder};
use url::Url;

/// The builder for requests to `base`. Tesla's own hosts need TLS 1.3, like
/// the login that the requests carry; another provider's URL is left as it is.
pub(super) fn builder(base: &Url) -> ClientBuilder {
    let builder = Client::builder();
    if crate::config::is_tesla_owner_api(base.as_str()) {
        builder.tls_version_min(reqwest::tls::Version::TLS_1_3)
    } else {
        builder
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::legacy_auth::tls_stub::{Alpn, Script, Stub, Version};

    async fn requests_to_a_stub(base: &str, version: Version) -> (Vec<Vec<String>>, usize) {
        let stub = Stub::spawn(
            Alpn::H2,
            version,
            Script::Answer {
                status: 200,
                body: b"{}".to_vec(),
            },
        );
        let client = builder(&Url::parse(base).unwrap())
            .timeout(Duration::from_secs(5))
            .add_root_certificate(stub.certificate.clone())
            .build()
            .unwrap();
        let _ = client.get(stub.url.clone()).send().await;
        stub.seen(|seen| (seen.offered.clone(), seen.requests)).await
    }

    #[tokio::test]
    async fn login_h2_the_data_client_offers_h2_first_and_tls13() {
        for base in [
            "https://owner-api.teslamotors.com/",
            "https://provider.example.test/",
        ] {
            let (offered, requests) = requests_to_a_stub(base, Version::Tls13).await;
            assert_eq!(offered, [["h2", "http/1.1"]], "{base}");
            assert_eq!(requests, 1, "{base}");
        }
    }

    /// Tesla's own hosts get TLS 1.3 or nothing; a provider's URL is left as
    /// it was.
    #[tokio::test]
    async fn login_h2_the_data_client_requires_tls13_of_tesla_hosts_only() {
        for base in [
            "https://owner-api.teslamotors.com/",
            "https://OWNER-API.VN.CLOUD.TESLA.CN:443",
        ] {
            assert_eq!(requests_to_a_stub(base, Version::Tls12).await.1, 0, "{base}");
        }
        let provider = requests_to_a_stub("https://provider.example.test/", Version::Tls12).await;
        assert_eq!(provider.1, 1);
    }
}
