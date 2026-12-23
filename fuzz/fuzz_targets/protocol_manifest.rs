// SPDX-License-Identifier: AGPL-3.0-only
//! Sync protocol JSON envelopes: `SyncManifest`, `LineageManifestV2`, `TransportPack`,
//! `OpaqueCursor`, `Sha256Digest`.
//!
//! First byte selects the decoder, the rest is the payload. Oracles beyond "no panic":
//! * a value that parses must serialise and reparse to an equal value;
//! * validation (default and schema-2.2 limits) is deterministic and never panics;
//! * a cursor that issues must verify under the same key and return the same claims;
//! * a cursor that verifies must have been issued by the same key (re-issue is identical);
//! * `Sha256Digest` display/parse is the identity on a parsed digest.
//!
//! Caps: payload is cut to 64 KiB (campaign max_len); no allocation depends on a declared length
//! (serde builds vectors from parsed elements), so one input is bounded by its own size.
#![no_main]

use libfuzzer_sys::fuzz_target;
use std::str::FromStr;
use tesatlas_hub::protocol::{
    CursorClaims, CursorKey, LineageManifestV2, OpaqueCursor, ProtocolLimits, ProtocolVersion,
    SchemaVersion, Sha256Digest, SyncManifest, TransportPack,
};
use uuid::Uuid;

const MAX_PAYLOAD: usize = 64 * 1024;

fn key() -> CursorKey {
    CursorKey::from_bytes([0x5a; 32])
}

fn roundtrip<T>(value: &T)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let encoded = serde_json::to_vec(value).expect("a parsed value serialises");
    let again: T = serde_json::from_slice(&encoded).expect("serialised JSON reparses");
    assert_eq!(&again, value, "serialise/reparse changed the value");
}

fn u64_at(data: &[u8], at: usize) -> u64 {
    let mut raw = [0_u8; 8];
    for (slot, byte) in raw.iter_mut().zip(data.iter().skip(at)) {
        *slot = *byte;
    }
    u64::from_le_bytes(raw)
}

fn u128_at(data: &[u8], at: usize) -> u128 {
    let mut raw = [0_u8; 16];
    for (slot, byte) in raw.iter_mut().zip(data.iter().skip(at)) {
        *slot = *byte;
    }
    u128::from_le_bytes(raw)
}

fuzz_target!(|data: &[u8]| {
    let Some((&selector, rest)) = data.split_first() else {
        return;
    };
    let rest = &rest[..rest.len().min(MAX_PAYLOAD)];
    let limits = [
        ProtocolLimits::default(),
        ProtocolLimits::hub_sync_v1_1_3_schema_2_2(),
    ];
    match selector % 5 {
        0 => {
            if let Ok(manifest) = serde_json::from_slice::<SyncManifest>(rest) {
                roundtrip(&manifest);
                for limit in limits {
                    let first = manifest.validate_with_limits(limit).is_ok();
                    assert_eq!(first, manifest.validate_with_limits(limit).is_ok());
                }
                let _ = manifest.validate();
                let _ = manifest.validate_terminal_cursor(&key());
                for chunk in &manifest.chunks {
                    let _ = chunk.etag();
                }
            }
        }
        1 => {
            if let Ok(manifest) = serde_json::from_slice::<LineageManifestV2>(rest) {
                roundtrip(&manifest);
                for limit in limits {
                    let _ = manifest.validate_with_limits(limit);
                }
                let _ = manifest.validate();
            }
        }
        2 => {
            if let Ok(pack) = serde_json::from_slice::<TransportPack>(rest) {
                roundtrip(&pack);
                for limit in limits {
                    let _ = pack.validate(limit);
                }
                assert_eq!(
                    TransportPack::canonical_relative_path(pack.sha256),
                    format!("/v1/packs/sha256/{}.sqlite.zst", pack.sha256)
                );
            }
        }
        3 => {
            // Wire form first: a JSON string holding a cursor.
            if let Ok(cursor) = serde_json::from_slice::<OpaqueCursor>(rest) {
                roundtrip(&cursor);
                let _ = cursor.validate_shape();
                if let Ok(claims) = cursor.verify(&key()) {
                    let reissued = OpaqueCursor::issue(&key(), claims)
                        .expect("claims that verified must issue again");
                    assert_eq!(reissued, cursor, "a verified cursor is not canonical");
                }
            }
            // Claims form: arbitrary claims must issue iff they validate, and then verify back.
            let claims = CursorClaims {
                protocol: ProtocolVersion {
                    major: if selector & 0x08 == 0 { 1 } else { u64_at(rest, 0) as u16 },
                    minor: if selector & 0x10 == 0 { 0 } else { u64_at(rest, 2) as u16 },
                },
                schema: SchemaVersion {
                    major: if selector & 0x20 == 0 { 2 } else { u64_at(rest, 4) as u16 },
                    minor: if selector & 0x40 == 0 { 1 } else { u64_at(rest, 6) as u16 },
                },
                installation_id: Uuid::from_u128(u128_at(rest, 8)),
                account_id: Uuid::from_u128(u128_at(rest, 24)),
                vehicle_id: Uuid::from_u128(u128_at(rest, 40)),
                generation: u64_at(rest, 56),
                sequence: u64_at(rest, 64),
            };
            match OpaqueCursor::issue(&key(), claims) {
                Ok(cursor) => {
                    assert!(claims.validate().is_ok());
                    assert_eq!(cursor.verify(&key()).expect("issued cursor verifies"), claims);
                    assert!(
                        cursor
                            .verify(&CursorKey::from_bytes([0xa5; 32]))
                            .is_err(),
                        "a cursor verified under the wrong key"
                    );
                    roundtrip(&cursor);
                }
                Err(_) => assert!(claims.validate().is_err()),
            }
        }
        _ => {
            if let Ok(text) = std::str::from_utf8(rest) {
                if let Ok(digest) = Sha256Digest::from_str(text) {
                    assert_eq!(digest.to_string(), text, "digest text is not canonical");
                    assert!(digest.matches(&[]) == (digest == Sha256Digest::of_bytes(&[])));
                }
            }
            if let Ok(digest) = serde_json::from_slice::<Sha256Digest>(rest) {
                roundtrip(&digest);
            }
        }
    }
});
