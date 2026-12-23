// SPDX-License-Identifier: AGPL-3.0-only
//! `TransportPack::verify_reader`: streaming zstd + SHA-256 + SQLite header verification.
//!
//! Byte 0 is a selector, byte 1.. is the body.
//! * Raw mode (selector bit 0 clear): the body is taken as the compressed object. The pack
//!   descriptor is built to match it (SHA-256 and compressed size computed, uncompressed size
//!   taken from bytes 1..5 of the body), so the hash gate passes and the decoder, size gates and
//!   SQLite header check are reached. The body is arbitrary, usually invalid zstd.
//! * Built mode (bit 0 set): the body becomes a SQLite-like page image with a header patched to be
//!   valid for the chosen schema, is zstd-compressed by the harness and verified. Oracles: the
//!   honest object must verify and report exact sizes; flipping any one compressed byte, or
//!   truncating, or appending a byte, must be rejected.
//!
//! Caps (one input stays far under 1 s): descriptor limits are 64 KiB compressed, 1 MiB expanded,
//! expansion ratio 64; built pages are at most 64 KiB; the reader never yields more than the
//! declared compressed size. Known unbounded point, deliberately not capped by the harness: the
//! zstd decoder accepts a frame window of up to 128 MiB before the Hub's 1 MiB expanded gate
//! applies, so the campaign sets rss_mb to 2560 for this target.
#![no_main]

use libfuzzer_sys::fuzz_target;
use std::io::Cursor;
use tesatlas_hub::protocol::{
    PackCompression, PackFormat, ProtocolLimits, SchemaVersion, SequenceRange, Sha256Digest,
    TransportPack, MirrorTable,
};
use uuid::Uuid;

const MAX_BODY: usize = 64 * 1024;

fn limits() -> ProtocolLimits {
    ProtocolLimits {
        max_chunks: 512,
        max_relative_path_bytes: 256,
        max_compressed_pack_bytes: 64 * 1024,
        max_uncompressed_pack_bytes: 1024 * 1024,
        max_expansion_ratio: 64,
        max_rows_per_pack: 1_000_000,
        max_tables_per_pack: 8,
    }
}

fn schema_for(selector: u8) -> (SchemaVersion, PackFormat, MirrorTable) {
    match (selector >> 1) % 4 {
        0 => (
            SchemaVersion { major: 1, minor: 0 },
            PackFormat::SqliteTransport,
            MirrorTable::Vehicle,
        ),
        1 => (
            SchemaVersion { major: 2, minor: 0 },
            PackFormat::HubProjectionSqlite,
            MirrorTable::Car,
        ),
        2 => (
            SchemaVersion { major: 2, minor: 1 },
            PackFormat::HubProjectionSqlite,
            MirrorTable::Drive,
        ),
        _ => (
            SchemaVersion { major: 2, minor: 2 },
            PackFormat::HubProjectionSqlite,
            MirrorTable::Update,
        ),
    }
}

fn descriptor(
    selector: u8,
    compressed: &[u8],
    uncompressed_bytes: u64,
) -> TransportPack {
    let (schema, format, table) = schema_for(selector);
    let sha256 = Sha256Digest::of_bytes(compressed);
    TransportPack {
        pack_id: Uuid::from_u128(1),
        snapshot_id: Uuid::from_u128(2),
        ordinal: 0,
        schema,
        format,
        compression: PackCompression::Zstd,
        relative_path: TransportPack::canonical_relative_path(sha256),
        sha256,
        compressed_bytes: compressed.len() as u64,
        uncompressed_bytes,
        row_count: 1,
        sequence: SequenceRange { from_exclusive: 0, to_inclusive: 1 },
        tables: vec![table],
    }
}

/// Patch the first 100 bytes into a header `validate_sqlite_header` accepts for `schema`.
fn patch_header(page: &mut [u8], schema: SchemaVersion, page_size_code: u16, application_id: u32) {
    page[..16].copy_from_slice(b"SQLite format 3\0");
    page[16..18].copy_from_slice(&page_size_code.to_be_bytes());
    page[18] = 1;
    page[19] = 1;
    page[21] = 64;
    page[22] = 32;
    page[23] = 32;
    page[44..48].copy_from_slice(&4_u32.to_be_bytes());
    page[56..60].copy_from_slice(&1_u32.to_be_bytes());
    let user_version = (u32::from(schema.major) << 16) | u32::from(schema.minor);
    page[60..64].copy_from_slice(&user_version.to_be_bytes());
    page[68..72].copy_from_slice(&application_id.to_be_bytes());
}

fuzz_target!(|data: &[u8]| {
    let Some((&selector, body)) = data.split_first() else {
        return;
    };
    let body = &body[..body.len().min(MAX_BODY)];

    if selector & 1 == 0 {
        // Raw mode.
        if body.len() < 4 {
            return;
        }
        let declared = u64::from(u32::from_le_bytes([body[0], body[1], body[2], body[3]]));
        let compressed = &body[4..];
        if compressed.is_empty() {
            return;
        }
        let pack = descriptor(selector, compressed, declared);
        let _ = pack.verify_reader(Cursor::new(compressed), limits());
        // A reader that is shorter or longer than declared must never succeed.
        let mut longer = compressed.to_vec();
        longer.push(0);
        assert!(pack.verify_reader(Cursor::new(longer), limits()).is_err());
        return;
    }

    // Built mode.
    let (schema, _, _) = schema_for(selector);
    let application_id = if schema.major == 1 { 0x5453_5031 } else { 0x5448_5031 };
    let page_size: usize = match (selector >> 3) % 3 {
        0 => 512,
        1 => 4096,
        _ => 16384,
    };
    let pages = 1 + (body.len() / page_size).min(3);
    let mut image = vec![0_u8; pages * page_size];
    let copy = body.len().min(image.len());
    image[..copy].copy_from_slice(&body[..copy]);
    patch_header(&mut image, schema, page_size as u16, application_id);

    let level = [1, 3, 9][((selector >> 5) % 3) as usize];
    let compressed = zstd::bulk::compress(&image, level).expect("compress");
    if compressed.len() as u64 > limits().max_compressed_pack_bytes
        || image.len() as u64 > compressed.len() as u64 * 64
    {
        return; // outside the honest envelope (descriptor would be refused by validate)
    }
    let pack = descriptor(selector, &compressed, image.len() as u64);
    let verified = pack
        .verify_reader(Cursor::new(&compressed), limits())
        .expect("an honest, well-formed pack must verify");
    assert_eq!(verified.uncompressed_bytes, image.len() as u64);
    assert_eq!(verified.compressed_bytes, compressed.len() as u64);
    assert_eq!(verified.sha256, pack.sha256);

    // Single-byte corruption is always caught by the digest.
    let index = (selector as usize).wrapping_mul(131) % compressed.len();
    let mut flipped = compressed.clone();
    flipped[index] ^= 0x40;
    assert!(
        pack.verify_reader(Cursor::new(&flipped), limits()).is_err(),
        "corrupted pack verified"
    );
    // Truncation.
    assert!(
        pack.verify_reader(Cursor::new(&compressed[..compressed.len() - 1]), limits())
            .is_err()
    );
    // Wrong declared expanded size.
    let mut wrong = pack.clone();
    wrong.uncompressed_bytes += 1;
    assert!(wrong
        .verify_reader(Cursor::new(&compressed), limits())
        .is_err());
});
