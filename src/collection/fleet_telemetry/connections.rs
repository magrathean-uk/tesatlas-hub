// SPDX-License-Identifier: AGPL-3.0-only

//! Which ends of a connection lose the car. A car can open a new connection
//! before the old one ends, or just after, and then sends only some signals
//! again. What it sent before must survive that.

use std::collections::{BTreeMap, BTreeSet};

use super::decoder::{Envelope, Record};

/// How soon another connection has to open after the last one ended for the
/// car not to be lost.
pub(super) const RECONNECT_MS: i64 = 30 * 1000;
/// A connection that was open before this long without any message is taken to
/// have ended without a report.
const SILENCE_MS: i64 = 10 * 60 * 1000;

/// Turn every end of a connection that does not lose the car into a report that
/// it is online, which changes nothing. `envelopes` are sorted by time. A
/// status without a connection ID is left as it is.
///
/// The times returned are those at which the car is back after a long silence:
/// what it stated before is no longer known there, also when no end of its
/// connection was ever reported.
pub(super) fn settle(envelopes: &mut [Envelope]) -> BTreeSet<i64> {
    let count = envelopes.len();
    Settler::default().settle_prefix(envelopes, count)
}

/// What [`settle`] carries from one part of a recording to the next.
#[derive(Default)]
pub(super) struct Settler {
    /// `None` is the connection, of unknown name, that a recording began in.
    open: BTreeSet<Option<String>>,
    ended: BTreeMap<String, i64>,
    previous_ms: Option<i64>,
}

impl Settler {
    /// [`settle`] for the first `count` envelopes of those not yet processed,
    /// sorted by time and ending with a whole timestamp. The rest are only
    /// read, and reach [`RECONNECT_MS`] past that prefix or to the end.
    pub(super) fn settle_prefix(
        &mut self,
        envelopes: &mut [Envelope],
        count: usize,
    ) -> BTreeSet<i64> {
        let mut resumed = BTreeSet::new();
        if count > 0 && self.previous_ms.is_none() && began_inside_a_connection(envelopes) {
            self.open.insert(None);
        }
        for index in 0..count {
            let at = envelopes[index].timestamp_ms;
            let silent =
                self.previous_ms.replace(at).is_some_and(|previous| at - previous > SILENCE_MS);
            // Judged at the first message after the silence, so that no signal
            // of the new connection is taken for one of the old.
            if silent && opens_again(&envelopes[index..], at, &self.ended) {
                self.open.clear();
                resumed.insert(at);
            }
            let Record::Connection { online, id } = &envelopes[index].record else {
                continue;
            };
            let (online, id) = (*online, id.clone());
            match (online, id) {
                // One that ends in the millisecond it opens is sorted end first.
                (true, Some(id)) if !self.ended.contains_key(&id) => {
                    self.open.insert(Some(id));
                }
                (false, Some(id)) => {
                    // An end of one never seen to open is that of the first one.
                    if !self.open.remove(&Some(id.clone()))
                        && !self.ended.contains_key(&id)
                        && !opens_at(&envelopes[index + 1..], at, &id)
                    {
                        self.open.remove(&None);
                    }
                    self.ended.insert(id, at);
                    if !self.open.is_empty()
                        || opens_again(&envelopes[index + 1..], at, &self.ended)
                    {
                        envelopes[index].record = Record::Connection { online: true, id: None };
                    }
                }
                (false, None) => self.open.clear(),
                (true, _) => {}
            }
        }
        resumed
    }
}

/// Whether signals come more than [`RECONNECT_MS`] before the first status. A
/// shorter lead is taken for the start of the connection that the status names,
/// which would otherwise leave one open that never ends. Where no status is in
/// reach, any later one is further off than that.
fn began_inside_a_connection(envelopes: &[Envelope]) -> bool {
    let first_status = envelopes
        .iter()
        .find(|envelope| matches!(envelope.record, Record::Connection { .. }));
    envelopes.first().is_some_and(|first| {
        first_status
            .is_none_or(|status| status.timestamp_ms - first.timestamp_ms > RECONNECT_MS)
    })
}

fn opens_at(later: &[Envelope], at: i64, wanted: &str) -> bool {
    later.iter().take_while(|envelope| envelope.timestamp_ms == at).any(|envelope| {
        matches!(&envelope.record, Record::Connection { online: true, id: Some(id) }
            if id == wanted)
    })
}

fn opens_again(later: &[Envelope], ended_ms: i64, ended: &BTreeMap<String, i64>) -> bool {
    later
        .iter()
        .take_while(|envelope| envelope.timestamp_ms - ended_ms <= RECONNECT_MS)
        .any(|envelope| {
            matches!(&envelope.record, Record::Connection { online: true, id }
                if !id.as_ref().is_some_and(|id| ended.contains_key(id)))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A time, and the status sent then, `None` for signals.
    type Sent = (i64, Option<(bool, &'static str)>);

    fn envelopes(sent: &[Sent]) -> Vec<Envelope> {
        sent.iter()
            .map(|&(timestamp_ms, status)| Envelope {
                vin: String::new(),
                txid: String::new(),
                timestamp_ms,
                received_at_ms: timestamp_ms,
                record: status.map_or_else(
                    || Record::Signals(Vec::new()),
                    |(online, id)| Record::Connection { online, id: Some(id.to_owned()) },
                ),
            })
            .collect()
    }

    fn online(envelopes: &[Envelope]) -> Vec<Option<bool>> {
        envelopes
            .iter()
            .map(|envelope| match envelope.record {
                Record::Connection { online, .. } => Some(online),
                Record::Signals(_) => None,
            })
            .collect()
    }

    /// Settles whole and in two parts, the first seeing `seen` envelopes.
    fn assert_split(sent: &[Sent], count: usize, seen: usize, expected: &[Option<bool>]) {
        let mut whole = envelopes(sent);
        settle(&mut whole);
        assert_eq!(online(&whole), expected);
        let mut split = envelopes(sent);
        let mut settler = Settler::default();
        settler.settle_prefix(&mut split[..seen], count);
        let rest = &mut split[count..];
        let left = rest.len();
        settler.settle_prefix(rest, left);
        assert_eq!(online(&split), expected);
    }

    #[test]
    fn ordered_links_keep_the_first_connection_before_a_late_status() {
        assert_split(
            &[(0, None), (40_000, Some((true, "b"))), (50_000, Some((false, "b")))],
            1,
            1,
            &[None, Some(true), Some(true)],
        );
    }

    #[test]
    fn ordered_links_remember_an_end_at_the_time_of_its_opening() {
        assert_split(
            &[
                (0, Some((true, "a"))),
                (1_000, Some((false, "b"))),
                (1_000, Some((true, "b"))),
                (2_000, Some((false, "a"))),
            ],
            3,
            4,
            &[Some(true), Some(true), Some(true), Some(false)],
        );
    }
}
