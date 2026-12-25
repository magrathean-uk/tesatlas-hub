// SPDX-License-Identifier: AGPL-3.0-only

//! What an import run by hand must find free before it creates anything.

use crate::runtime::history_rebuild::{RebuildSizing, rebuild_space_need};

/// What a first import into a history-only Hub writes to the data volume per
/// source row at its peak. It commits history and phone packs together, so it
/// never holds a published history beside a new one, and can publish its
/// first head one pack at a time.
pub const FIRST_HISTORY_IMPORT_BYTES_PER_SOURCE_ROW: u64 = 1_350;

/// What an unchanged repeat into a history-only Hub writes beside the history
/// it keeps, per source row at its peak: 11.8 GB at 12.35 million rows.
pub const REPEAT_HISTORY_IMPORT_BYTES_PER_SOURCE_ROW: u64 = 1_000;

/// What even a small first import needs free to publish.
const MINIMUM_IMPORT_BYTES: u64 = 1 << 30;

/// The two figures of one import's start check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportSpaceNeed {
    /// With fewer free bytes the import is refused.
    pub refuse_below_bytes: u64,
    /// With fewer free bytes it can still run short, so it warns.
    pub full_bytes: u64,
}

/// The start figures of an import of `rows`. `history_only` is the Hub's
/// configuration and `repeat` whether this source and car already have a
/// committed history.
pub fn import_space_need(
    rows: u64,
    history_only: bool,
    repeat: bool,
    minimum_free_bytes: u64,
) -> ImportSpaceNeed {
    let least = |bytes_per_row: u64| {
        rows.saturating_mul(bytes_per_row)
            .saturating_add(minimum_free_bytes)
            .max(MINIMUM_IMPORT_BYTES)
    };
    let first = least(FIRST_HISTORY_IMPORT_BYTES_PER_SOURCE_ROW);
    let rebuild = rebuild_space_need(RebuildSizing::SourceRows(rows), minimum_free_bytes)
        .required_bytes()
        .max(MINIMUM_IMPORT_BYTES);
    // Only a history-only Hub builds the new head before it commits, so only
    // there does running short cost time and no history.
    let (refuse_below_bytes, full_bytes) = match (history_only, repeat) {
        (true, false) => (first, first),
        (true, true) => (least(REPEAT_HISTORY_IMPORT_BYTES_PER_SOURCE_ROW), rebuild.max(first)),
        (false, _) => (rebuild, rebuild),
    };
    ImportSpaceNeed { refuse_below_bytes, full_bytes }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLOOR: u64 = 512 << 20;

    #[test]
    fn the_figures_follow_the_history_and_the_configuration() {
        // Rows, history-only, repeat, refused below, warned below.
        let table = [
            (12_490_000, true, false, 17_398_370_912, 17_398_370_912),
            (12_490_000, true, true, 13_026_870_912, 35_446_221_824),
            (12_490_000, false, false, 35_446_221_824, 35_446_221_824),
            (12_490_000, false, true, 35_446_221_824, 35_446_221_824),
            (1_300_000, true, false, 2_291_870_912, 2_291_870_912),
            (1_300_000, true, true, 1_836_870_912, 4_651_341_824),
            (1_300_000, false, false, 4_651_341_824, 4_651_341_824),
            (1_300_000, false, true, 4_651_341_824, 4_651_341_824),
        ];
        for (rows, history_only, repeat, refuse, full) in table {
            assert_eq!(
                import_space_need(rows, history_only, repeat, FLOOR),
                ImportSpaceNeed { refuse_below_bytes: refuse, full_bytes: full },
                "{rows} rows, history-only {history_only}, repeat {repeat}"
            );
        }
    }

    /// A small first import still needs 1 GiB to publish.
    #[test]
    fn a_small_history_is_never_asked_for_less_than_one_gibibyte() {
        for rows in [0, 1, 1_000, 390_000] {
            let need = import_space_need(rows, true, false, FLOOR);
            assert_eq!(need.refuse_below_bytes, 1 << 30, "{rows}");
            assert_eq!(need.full_bytes, 1 << 30, "{rows}");
        }
    }
}
