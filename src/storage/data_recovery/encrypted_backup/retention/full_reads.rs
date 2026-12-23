// SPDX-License-Identifier: AGPL-3.0-only

//! When each kept archive was last read in full, so that a daily run does not
//! read every one of them again.
//!
//! The record lies in the Hub's own data folder, never in the destination. It
//! holds file numbers, sizes and times, and no name or path. Losing it costs
//! one more full read of each archive and nothing else.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::Stamp;
use crate::collection::window::ledger;

const RECORD_FILE: &str = "backup-archive-reads.json";
const RECORD_VERSION: u32 = 1;
/// A disk can lose data without changing the file's times, so an unchanged
/// archive is read again after 30 days.
const REREAD_AFTER_MS: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Serialize, Deserialize)]
struct FullRead {
    stamp: Stamp,
    read_at_ms: i64,
}

#[derive(Default, Serialize, Deserialize)]
struct Record {
    version: u32,
    reads: Vec<FullRead>,
}

/// The record as one run uses it; `now_ms` is the run's time.
pub(super) struct FullReads {
    path: PathBuf,
    now_ms: i64,
    reads: Vec<FullRead>,
}

impl FullReads {
    /// A missing or damaged record is an empty one.
    pub(super) fn load(live_data: &Path, now_ms: i64) -> Self {
        let path = live_data.join(RECORD_FILE);
        let record = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Record>(&bytes).ok())
            .filter(|record| record.version == RECORD_VERSION)
            .unwrap_or_default();
        Self {
            path,
            now_ms,
            reads: record.reads,
        }
    }

    /// Whether exactly this file was read in full not long ago. A time ahead
    /// of the run comes from a wrong clock and does not count.
    pub(super) fn recent(&self, stamp: &Stamp) -> bool {
        self.reads.iter().any(|read| {
            read.stamp == *stamp
                && (0..REREAD_AFTER_MS).contains(&self.now_ms.saturating_sub(read.read_at_ms))
        })
    }

    /// The file was read in full now.
    pub(super) fn note(&mut self, stamp: Stamp) {
        self.reads.retain(|read| read.stamp != stamp);
        self.reads.push(FullRead {
            stamp,
            read_at_ms: self.now_ms,
        });
    }

    /// Forget the archives that are gone or have changed.
    pub(super) fn keep_only(&mut self, present: impl Fn(&Stamp) -> bool) {
        self.reads.retain(|read| present(&read.stamp));
    }

    pub(super) fn save(self) {
        let record = Record {
            version: RECORD_VERSION,
            reads: self.reads,
        };
        let saved = serde_json::to_vec(&record)
            .is_ok_and(|bytes| ledger::write_atomic(&self.path, &bytes).is_ok());
        if !saved {
            tracing::warn!(
                "the record of checked backups could not be written; the next backup reads them in full"
            );
        }
    }
}
