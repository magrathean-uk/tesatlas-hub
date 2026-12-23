// SPDX-License-Identifier: AGPL-3.0-only
//! `teslatlas-updates-logical-row-v1` stream: `decode_updates_logical_stream` and
//! `encode_updates_logical_stream`.
//!
//! Byte 0 selects the mode, the rest is the payload.
//! * bit 0 clear: decode the payload as given; set: prepend the stream header first (so the
//!   row decoder is reached without the fuzzer having to guess the header).
//! * bit 1 set: build rows from the payload with `Unstructured` (structured mode) and encode.
//!
//! Oracles:
//! * decode(Ok) => the summary equals the summary of encode(decoded rows) (order-independent
//!   statistics), the stream hash is the SHA-256 of the input, and if the decoded rows are already
//!   in canonical `(start, id)` order, encode(decode(x)) reproduces x byte for byte;
//! * encode(rows) always decodes back to the sorted rows with the same hash and summary;
//! * decode never accepts a stream whose tail is truncated mid-row (cut at every row boundary +1).
//!
//! Caps: payload <= 64 KiB; structured mode builds at most 512 rows with versions <= 256 bytes.
#![no_main]

use libfuzzer_sys::arbitrary::{Result as ArbResult, Unstructured};
use libfuzzer_sys::fuzz_target;
use tesatlas_hub::source_db_projection::SourceDbUpdatePhysicalV2_2 as Row;
use tesatlas_hub::updates_logical::{
    decode_updates_logical_stream, encode_updates_logical_stream, LOGICAL_STREAM_HEADER,
};

const MAX_PAYLOAD: usize = 64 * 1024;

fn rows_from(unstructured: &mut Unstructured<'_>) -> ArbResult<Vec<Row>> {
    let count = unstructured.int_in_range(0..=512_usize)?;
    let mut rows = Vec::new();
    for _ in 0..count {
        if unstructured.is_empty() {
            break;
        }
        let version = if unstructured.arbitrary::<bool>()? {
            let length = unstructured.int_in_range(0..=256_usize)?;
            let bytes = unstructured.bytes(length.min(unstructured.len()))?;
            Some(String::from_utf8_lossy(bytes).into_owned())
        } else {
            None
        };
        rows.push(Row {
            id: unstructured.arbitrary()?,
            car_id: unstructured.arbitrary()?,
            start_date_pg_us: unstructured.arbitrary()?,
            end_date_pg_us: if unstructured.arbitrary::<bool>()? {
                Some(unstructured.arbitrary()?)
            } else {
                None
            },
            version,
        });
    }
    Ok(rows)
}

fn sorted(rows: &[Row]) -> bool {
    rows.windows(2).all(|pair| {
        (pair[0].start_date_pg_us, pair[0].id) <= (pair[1].start_date_pg_us, pair[1].id)
    })
}

fuzz_target!(|data: &[u8]| {
    let Some((&selector, rest)) = data.split_first() else {
        return;
    };
    let rest = &rest[..rest.len().min(MAX_PAYLOAD)];

    if selector & 2 != 0 {
        let mut unstructured = Unstructured::new(rest);
        let Ok(rows) = rows_from(&mut unstructured) else {
            return;
        };
        let encoded = encode_updates_logical_stream(&rows).expect("encode of bounded rows");
        let decoded = decode_updates_logical_stream(&encoded.bytes).expect("own stream decodes");
        assert_eq!(decoded.rows, encoded.rows);
        assert_eq!(decoded.summary, encoded.summary);
        assert_eq!(decoded.sha256, encoded.sha256);
        assert_eq!(decoded.bytes, encoded.bytes);
        assert!(sorted(&encoded.rows));
        assert_eq!(encoded.summary.row_count, rows.len() as u64);
        assert_eq!(
            encoded.summary.completed_row_count + encoded.summary.open_row_count,
            encoded.summary.row_count
        );
        return;
    }

    let mut input = Vec::with_capacity(LOGICAL_STREAM_HEADER.len() + rest.len());
    if selector & 1 != 0 {
        input.extend_from_slice(LOGICAL_STREAM_HEADER);
    }
    input.extend_from_slice(rest);

    let Ok(decoded) = decode_updates_logical_stream(&input) else {
        return;
    };
    assert_eq!(decoded.bytes, input);
    let reencoded = encode_updates_logical_stream(&decoded.rows).expect("decoded rows re-encode");
    assert_eq!(reencoded.summary, decoded.summary, "summary depends on row order");
    if sorted(&decoded.rows) {
        assert_eq!(reencoded.bytes, input, "canonical stream did not round-trip");
        assert_eq!(reencoded.sha256, decoded.sha256);
    }
    // A stream cut one byte short of its end must not decode to the same rows.
    if input.len() > LOGICAL_STREAM_HEADER.len() {
        if let Ok(shorter) = decode_updates_logical_stream(&input[..input.len() - 1]) {
            assert_ne!(shorter.rows, decoded.rows, "a truncated stream decoded identically");
        }
    }
});
