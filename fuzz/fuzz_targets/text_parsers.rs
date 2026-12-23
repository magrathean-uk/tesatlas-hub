// SPDX-License-Identifier: AGPL-3.0-only
//! Text-shaped wire parsers of the Hub, one selector byte each (byte 0 modulo 6):
//! 0 `parse_updates_copy_sql` on the raw payload, 1 the same inside a valid COPY envelope (so the
//! row grammar is reached), 2 `copy_fields`, 3 `parse_pg_timestamp_us`, 4 Tesla stream
//! `parse_data_update` (`data:update` frames), 5 HTTP `Range` header `parse_single_range`.
//!
//! Oracles beyond "no panic":
//! * a COPY fixture that parses must encode into a logical stream and decode back to the same rows
//!   (sorted), tying the SQL grammar to the logical-row codec;
//! * `copy_fields` always yields at least one field for a line it accepts;
//! * a resolved byte range satisfies start <= end < complete_length and len() == end - start + 1;
//! * `Content-Range` text of a resolved range re-parses (as `bytes=start-end`) to the same range.
//!
//! Caps: payload <= 64 KiB; no allocation depends on a declared number (the parsers split
//! the input; range numbers are u64 and never allocate).
#![no_main]

use libfuzzer_sys::fuzz_target;
use tesatlas_hub::http_range::parse_single_range;
use tesatlas_hub::tesla_stream::parse_data_update;
use tesatlas_hub::updates_delivery::{copy_fields, parse_pg_timestamp_us, parse_updates_copy_sql};
use tesatlas_hub::updates_logical::{decode_updates_logical_stream, encode_updates_logical_stream};

const MAX_PAYLOAD: usize = 64 * 1024;

const ENVELOPE_HEAD: &[u8] = b"BEGIN;\n\nCOPY cars (id) FROM stdin WITH (FORMAT csv, NULL '\\N');\n-32768\n\\.\n\nCOPY updates (id, car_id, start_date, end_date, version) FROM stdin WITH (FORMAT csv, NULL '\\N');\n";
const ENVELOPE_TAIL: &[u8] = b"\n\\.\n\nCOMMIT;\n";

fn u64_of(bytes: &[u8]) -> u64 {
    let mut raw = [0_u8; 8];
    for (slot, byte) in raw.iter_mut().zip(bytes) {
        *slot = *byte;
    }
    u64::from_le_bytes(raw)
}

fuzz_target!(|data: &[u8]| {
    let Some((&selector, rest)) = data.split_first() else {
        return;
    };
    let rest = &rest[..rest.len().min(MAX_PAYLOAD)];
    match selector % 6 {
        0 | 1 => {
            let mut input = Vec::new();
            if selector % 6 == 1 {
                input.extend_from_slice(ENVELOPE_HEAD);
                input.extend_from_slice(rest);
                input.extend_from_slice(ENVELOPE_TAIL);
            } else {
                input.extend_from_slice(rest);
            }
            if let Ok(parsed) = parse_updates_copy_sql(&input) {
                let encoded =
                    encode_updates_logical_stream(&parsed.rows).expect("parsed rows encode");
                let decoded =
                    decode_updates_logical_stream(&encoded.bytes).expect("own stream decodes");
                assert_eq!(decoded.rows, encoded.rows);
                assert_eq!(encoded.summary.row_count, parsed.rows.len() as u64);
            }
        }
        2 => {
            if let Ok(fields) = copy_fields(rest) {
                assert!(!fields.is_empty());
            }
        }
        3 => {
            let _ = parse_pg_timestamp_us(rest);
        }
        4 => {
            if let Ok(text) = std::str::from_utf8(rest) {
                let _ = parse_data_update(text);
            }
        }
        _ => {
            // Range header: first 8 bytes choose the representation length, the rest is the header.
            let (length_bytes, header) = rest.split_at(rest.len().min(8));
            let complete = u64_of(length_bytes);
            let header = std::str::from_utf8(header).ok();
            if let Ok(range) = parse_single_range(header, complete) {
                assert!(range.start <= range.end, "inverted range");
                assert!(range.end < range.complete_length, "range past the end");
                assert_eq!(range.complete_length, complete);
                assert_eq!(range.len(), range.end - range.start + 1);
                let again = parse_single_range(
                    Some(&format!("bytes={}-{}", range.start, range.end)),
                    complete,
                )
                .expect("a resolved range re-parses in explicit form");
                assert_eq!((again.start, again.end), (range.start, range.end));
            }
        }
    }
});
