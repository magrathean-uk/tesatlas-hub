// SPDX-License-Identifier: AGPL-3.0-only

//! Which ends of a connection lose the car. A car can open a new connection
//! before the old one ends, or just after, and then sends only some signals
//! again. What it sent before must survive that.

use std::collections::{BTreeMap, BTreeSet};

use super::decoder::{Envelope, Record};

/// How soon another connection has to open after the last one ended for the
/// car not to be lost.
const RECONNECT_MS: i64 = 30 * 1000;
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
    // `None` is the connection, of unknown name, that a recording began in.
    let mut open = BTreeSet::new();
    let mut ended = BTreeMap::new();
    let mut resumed = BTreeSet::new();
    let mut previous_ms = None;
    if began_inside_a_connection(envelopes) {
        open.insert(None);
    }
    for index in 0..envelopes.len() {
        let at = envelopes[index].timestamp_ms;
        let silent = previous_ms.replace(at).is_some_and(|previous| at - previous > SILENCE_MS);
        // Judged at the first message after the silence, so that no signal of
        // the new connection is taken for one of the old.
        if silent && opens_again(&envelopes[index..], at, &ended) {
            open.clear();
            resumed.insert(at);
        }
        let Record::Connection { online, id } = &envelopes[index].record else {
            continue;
        };
        let (online, id) = (*online, id.clone());
        match (online, id) {
            // One that ends in the millisecond it opens is sorted end first.
            (true, Some(id)) if !ended.contains_key(&id) => {
                open.insert(Some(id));
            }
            (false, Some(id)) => {
                // An end of one never seen to open is that of the first one.
                if !open.remove(&Some(id.clone()))
                    && !ended.contains_key(&id)
                    && !opens_at(&envelopes[index + 1..], at, &id)
                {
                    open.remove(&None);
                }
                ended.insert(id, at);
                if !open.is_empty() || opens_again(&envelopes[index + 1..], at, &ended) {
                    envelopes[index].record = Record::Connection { online: true, id: None };
                }
            }
            (false, None) => open.clear(),
            (true, _) => {}
        }
    }
    resumed
}

/// Whether signals come more than [`RECONNECT_MS`] before the first status. A
/// shorter lead is taken for the start of the connection that the status names,
/// which would otherwise leave one open that never ends.
fn began_inside_a_connection(envelopes: &[Envelope]) -> bool {
    let first_status = envelopes
        .iter()
        .find(|envelope| matches!(envelope.record, Record::Connection { .. }));
    envelopes.first().zip(first_status).is_some_and(|(first, status)| {
        status.timestamp_ms - first.timestamp_ms > RECONNECT_MS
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
