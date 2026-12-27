// SPDX-License-Identifier: AGPL-3.0-only

//! The rolling input of a replay whose envelopes come in time order: an
//! in-memory summary, or the settled part of an export. It holds only what a
//! later envelope can still change or has yet to settle.

use std::collections::BTreeSet;

use rusqlite::Transaction;

use super::{
    Envelope, HubStore, ReplayError, ReplayReport, ReplayWriter, SettledReplayError, connections,
};
use crate::lifecycle::ChargeLog;

/// How far the newest time advances before more is settled and written, so that
/// what is held is not searched for every envelope.
const PUMP_MS: i64 = 10 * 1000;

/// The caller has validated every envelope it gives and that they name one car.
/// It commits `transaction` after [`Ordered::finish`] or
/// [`Ordered::finish_settled`], or not at all.
pub(super) struct Ordered<'a, 'db> {
    transaction: &'a Transaction<'db>,
    /// Absent for an in-memory replay.
    store: Option<&'a HubStore>,
    /// What has not been written, in time order.
    pending: Vec<Envelope>,
    /// How many at the start of `pending` have their connections settled.
    settled: usize,
    resumed: BTreeSet<i64>,
    settler: connections::Settler,
    writer: Option<ReplayWriter<'a, 'db>>,
    /// To be said only after the commit, and only of what is kept.
    charges: ChargeLog,
    /// The newest time when more was last settled, at first the earliest time.
    pumped_ms: Option<i64>,
}

impl<'a, 'db> Ordered<'a, 'db> {
    pub(super) fn new(transaction: &'a Transaction<'db>, store: Option<&'a HubStore>) -> Self {
        Self {
            transaction,
            store,
            pending: Vec::new(),
            settled: 0,
            resumed: BTreeSet::new(),
            settler: connections::Settler::default(),
            writer: None,
            charges: ChargeLog::default(),
            pumped_ms: None,
        }
    }

    /// Take the next envelope the parser kept. A time before that of the one
    /// before it is [`SettledReplayError::Order`].
    pub(super) fn push(&mut self, envelope: Envelope) -> Result<(), SettledReplayError> {
        let newest_ms = envelope.timestamp_ms;
        if self.pending.last().is_some_and(|last| newest_ms < last.timestamp_ms) {
            return Err(SettledReplayError::Order);
        }
        self.pending.push(envelope);
        let pumped_ms = *self.pumped_ms.get_or_insert(newest_ms);
        if newest_ms.saturating_sub(pumped_ms) >= PUMP_MS {
            self.pumped_ms = Some(newest_ms);
            self.pump(newest_ms)?;
        }
        Ok(())
    }

    /// Settle and write what is still held, as the end of the recording.
    pub(super) fn finish(mut self) -> Result<ReplayReport, ReplayError> {
        if !self.pending.is_empty() {
            self.settle(self.pending.len() - self.settled);
            self.write(None)?;
        }
        self.close().map(|(report, _)| report)
    }

    /// Write only what is settled by the newest time taken, as the end of an
    /// export that is still growing. The rest is dropped unwritten.
    pub(super) fn finish_settled(mut self) -> Result<(ReplayReport, ChargeLog), ReplayError> {
        if let Some(newest_ms) = self.pending.last().map(|last| last.timestamp_ms) {
            self.pump(newest_ms)?;
        }
        self.close()
    }

    fn close(self) -> Result<(ReplayReport, ChargeLog), ReplayError> {
        let report = match self.writer {
            Some(writer) => writer.finish()?,
            None => ReplayReport::default(),
        };
        Ok((report, self.charges))
    }

    /// Settle and write what no envelope from `newest_ms` on can change. Every
    /// time before `newest_ms` is complete.
    fn pump(&mut self, newest_ms: i64) -> Result<(), ReplayError> {
        let before_ms = newest_ms.saturating_sub(connections::RECONNECT_MS);
        let count = self.pending[self.settled..]
            .partition_point(|envelope| envelope.timestamp_ms < before_ms);
        self.settle(count);

        // What is settled from this time on is only read ahead.
        let limit_ms = newest_ms.saturating_sub(super::SETTLE_MS);
        let submitted = self.pending[..self.settled]
            .partition_point(|envelope| envelope.timestamp_ms < limit_ms);
        if submitted > 0 {
            self.write(Some(limit_ms))?;
            self.pending.drain(..submitted);
            self.settled -= submitted;
            self.resumed = self.resumed.split_off(&limit_ms);
        }
        Ok(())
    }

    /// Order the next `count` envelopes, which end with a whole time, and settle
    /// their connections with all that follow them to read ahead.
    fn settle(&mut self, count: usize) {
        let unsettled = &mut self.pending[self.settled..];
        super::order(&mut unsettled[..count]);
        self.resumed.extend(self.settler.settle_prefix(unsettled, count));
        self.settled += count;
    }

    /// Give the writer all that is settled, to write what is before `limit_ms`.
    /// Something must be settled.
    fn write(&mut self, limit_ms: Option<i64>) -> Result<(), ReplayError> {
        let writer = match &mut self.writer {
            Some(writer) => writer,
            none => none.insert(ReplayWriter::new(
                self.transaction,
                self.store,
                &self.pending[0],
            )?),
        };
        writer.write(&self.pending[..self.settled], &self.resumed, limit_ms, &mut self.charges)
    }
}
