// SPDX-License-Identifier: AGPL-3.0-only

//! One explicit Rustls cryptography provider for every Hub TLS path.
//!
//! All Hub TLS paths use AWS-LC with hybrid post-quantum key exchange first.

/// The TLS provider shared by the listener, clients and process default.
pub fn provider() -> rustls::crypto::CryptoProvider {
    let mut provider = rustls::crypto::aws_lc_rs::default_provider();
    provider.kx_groups = vec![
        rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768,
        rustls::crypto::aws_lc_rs::kx_group::X25519,
        rustls::crypto::aws_lc_rs::kx_group::SECP256R1,
        rustls::crypto::aws_lc_rs::kx_group::SECP384R1,
    ];
    provider
}

/// Install the Hub's Rustls provider once for clients that use the process default.
pub fn install_default_provider() {
    static INSTALL: std::sync::Once = std::sync::Once::new();
    INSTALL.call_once(|| {
        let _already_installed = provider().install_default();
    });
}

/// True when the first certificate of `certificate_pem` carries basicConstraints
/// with `cA` set: a LAN certificate an older `lan-tls` made. False for a leaf, an
/// unreadable PEM or a certificate without the extension.
pub fn listener_certificate_is_ca(certificate_pem: &[u8]) -> bool {
    first_pem_certificate(certificate_pem).is_ok_and(|der| der_certificate_is_ca(der.as_ref()))
}

/// The start and end of the first certificate of `certificate_pem` as Unix
/// seconds, or `None` when it cannot be read.
pub fn listener_certificate_validity(certificate_pem: &[u8]) -> Option<(i64, i64)> {
    let der = first_pem_certificate(certificate_pem).ok()?;
    der_certificate_validity(der.as_ref())
}

fn first_pem_certificate(
    certificate_pem: &[u8],
) -> std::io::Result<rustls::pki_types::CertificateDer<'static>> {
    use rustls::pki_types::{CertificateDer, pem::PemObject as _};
    CertificateDer::pem_slice_iter(certificate_pem)
        .next()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "no certificate"))?
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
}

/// One DER element: its tag, its contents and what follows it.
fn der_element(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        let (bytes, rest) = rest.split_at(count);
        (bytes.iter().fold(0usize, |length, byte| (length << 8) | usize::from(*byte)), rest)
    };
    (rest.len() >= length).then(|| (tag, &rest[..length], &rest[length..]))
}

/// An X.509 certificate's notBefore and notAfter as Unix seconds (RFC 5280 4.1.2.5).
fn der_certificate_validity(certificate: &[u8]) -> Option<(i64, i64)> {
    const SEQUENCE: u8 = 0x30;
    let (SEQUENCE, certificate, _) = der_element(certificate)? else { return None };
    let (SEQUENCE, mut fields, _) = der_element(certificate)? else { return None };
    if fields.first() == Some(&0xa0) {
        fields = der_element(fields)?.2; // explicit version
    }
    let (_serial, _, fields) = der_element(fields)?;
    let (_signature, _, fields) = der_element(fields)?;
    let (_issuer, _, fields) = der_element(fields)?;
    let (SEQUENCE, validity, _) = der_element(fields)? else { return None };
    let (tag, not_before, rest) = der_element(validity)?;
    let not_before = der_time(tag, not_before)?;
    let (tag, not_after, _) = der_element(rest)?;
    Some((not_before, der_time(tag, not_after)?))
}

/// A DER UTCTime (`YYMMDDHHMMSSZ`) or GeneralizedTime (`YYYYMMDDHHMMSSZ`) as Unix seconds.
fn der_time(tag: u8, value: &[u8]) -> Option<i64> {
    let digits = value.strip_suffix(b"Z")?;
    if !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let number = |range: std::ops::Range<usize>| {
        digits.get(range)?.iter().try_fold(0i64, |n, d| Some(n * 10 + i64::from(d - b'0')))
    };
    let (year, rest) = match (tag, digits.len()) {
        (0x17, 12) => {
            let year = number(0..2)?;
            (if year >= 50 { 1900 + year } else { 2000 + year }, 2)
        }
        (0x18, 14) => (number(0..4)?, 4),
        _ => return None,
    };
    let field = |index: usize| number(rest + 2 * index..rest + 2 * index + 2);
    let (month, day, hour, minute, second) = (field(0)?, field(1)?, field(2)?, field(3)?, field(4)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    // Days from the civil date (H. Hinnant's algorithm).
    let shifted = if month <= 2 { year - 1 } else { year };
    let era = shifted.div_euclid(400);
    let year_of_era = shifted - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

/// Whether an X.509 certificate's basicConstraints sets `cA` (RFC 5280 4.2.1.9).
fn der_certificate_is_ca(certificate: &[u8]) -> bool {
    const SEQUENCE: u8 = 0x30;
    const BASIC_CONSTRAINTS: [u8; 3] = [0x55, 0x1d, 0x13];
    let found = || -> Option<bool> {
        let (SEQUENCE, certificate, _) = der_element(certificate)? else { return None };
        let (SEQUENCE, mut fields, _) = der_element(certificate)? else { return None };
        while !fields.is_empty() {
            let (tag, field, rest) = der_element(fields)?;
            fields = rest;
            if tag != 0xa3 {
                continue;
            }
            let (SEQUENCE, mut extensions, _) = der_element(field)? else { return None };
            while !extensions.is_empty() {
                let (SEQUENCE, extension, rest) = der_element(extensions)? else { return None };
                extensions = rest;
                let (0x06, oid, rest) = der_element(extension)? else { return None };
                if oid != BASIC_CONSTRAINTS {
                    continue;
                }
                // An optional `critical` BOOLEAN precedes the OCTET STRING value.
                let (tag, value, after) = der_element(rest)?;
                let (tag, value) = if tag == 0x01 {
                    let (tag, value, _) = der_element(after)?;
                    (tag, value)
                } else {
                    (tag, value)
                };
                if tag != 0x04 {
                    return None;
                }
                let (SEQUENCE, constraints, _) = der_element(value)? else { return None };
                if constraints.is_empty() {
                    return Some(false);
                }
                let (tag, ca, _) = der_element(constraints)?;
                return Some(tag == 0x01 && ca.iter().any(|byte| *byte != 0));
            }
            return Some(false);
        }
        Some(false)
    };
    found().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::install_default_provider;

    fn self_signed(is_ca: rcgen::IsCa) -> String {
        let key = rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(vec!["hub.test.local".to_owned()]).unwrap();
        params.is_ca = is_ca;
        params.self_signed(&key).unwrap().pem()
    }

    #[test]
    fn only_a_ca_style_listener_certificate_is_reported_as_one() {
        use super::listener_certificate_is_ca;
        assert!(listener_certificate_is_ca(
            self_signed(rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained)).as_bytes()
        ));
        assert!(listener_certificate_is_ca(
            self_signed(rcgen::IsCa::Ca(rcgen::BasicConstraints::Constrained(0))).as_bytes()
        ));
        assert!(!listener_certificate_is_ca(self_signed(rcgen::IsCa::ExplicitNoCa).as_bytes()));
        assert!(!listener_certificate_is_ca(self_signed(rcgen::IsCa::NoCa).as_bytes()));
        assert!(!listener_certificate_is_ca(b"not a certificate"));
    }

    #[test]
    fn the_listener_certificate_validity_is_read_from_both_time_forms() {
        let now = rustls::pki_types::UnixTime::now();
        let seconds = i64::try_from(now.as_secs()).unwrap();
        let read = |not_before: i64, not_after: i64| {
            let at = |time| time::OffsetDateTime::from_unix_timestamp(time).unwrap();
            let key = rcgen::KeyPair::generate().unwrap();
            let mut params =
                rcgen::CertificateParams::new(vec!["hub.test.local".to_owned()]).unwrap();
            params.not_before = at(not_before);
            params.not_after = at(not_after);
            let pem = params.self_signed(&key).unwrap().pem();
            super::listener_certificate_validity(pem.as_bytes())
        };
        let (start, end) = (seconds - 3_600, seconds + 3_600);
        assert_eq!(read(start, end), Some((start, end)));
        // GeneralizedTime (2050 and later) and UTCTime both decode.
        assert_eq!(read(start, 2_556_143_999), Some((start, 2_556_143_999)));
        assert_eq!(super::listener_certificate_validity(b"not a certificate"), None);
        assert_eq!(
            super::der_time(0x17, b"491231235959Z"),
            Some(2_524_607_999)
        );
        assert_eq!(super::der_time(0x18, b"19700101000000Z"), Some(0));
    }

    #[test]
    fn provider_prefers_hybrid_with_classical_fallbacks() {
        let provider = super::provider();
        let groups: Vec<_> = provider.kx_groups.iter().map(|group| group.name()).collect();
        assert_eq!(
            groups,
            [
                rustls::NamedGroup::X25519MLKEM768,
                rustls::NamedGroup::X25519,
                rustls::NamedGroup::secp256r1,
                rustls::NamedGroup::secp384r1,
            ]
        );
    }

    #[test]
    fn aws_lc_provider_is_available_to_tls_callers() {
        install_default_provider();
        let provider = rustls::crypto::CryptoProvider::get_default().expect("installed provider");
        let _config = rustls::ClientConfig::builder_with_provider(std::sync::Arc::clone(provider))
            .with_safe_default_protocol_versions()
            .expect("default protocol versions")
            .with_root_certificates(rustls::RootCertStore::empty())
            .with_no_client_auth();
    }
}
