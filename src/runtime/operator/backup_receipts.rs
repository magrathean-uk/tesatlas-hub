// SPDX-License-Identifier: AGPL-3.0-only

//! A manual backup outlives the client's socket. Keep its response in
//! the service which accepted it. Never repeat an operation on lookup.

use serde_json::{Value, json};
use std::collections::{HashSet, VecDeque};
use std::sync::{Mutex, MutexGuard};
use uuid::Uuid;

use super::admission::OperatorRefusal;

const RETAINED: usize = 128;
type Response = Result<Value, OperatorRefusal>;

#[derive(Default)]
struct Book {
    running: HashSet<Uuid>,
    completed: VecDeque<(Uuid, Option<Response>)>,
}

/// Scoped to one operator service, shared by all its socket workers.
/// Requests, password sources and configuration are never cached.
#[derive(Default)]
pub struct BackupReceipts(Mutex<Book>);

impl BackupReceipts {
    fn book(&self) -> MutexGuard<'_, Book> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The operation runs outside the book lock. The backup scheduler
    /// still owns admission, cancellation and exclusion with other runs.
    pub fn run(&self, id: Uuid, operation: impl FnOnce() -> Response) -> Response {
        {
            let mut book = self.book();
            if book.running.contains(&id) || book.completed.iter().any(|(key, _)| *key == id) {
                return Err(OperatorRefusal::new(
                    "backup_request_exists",
                    format!(
                        "request {id} already exists, inspect it with backup-result --request-id {id}"
                    ),
                ));
            }
            if book.running.len() >= RETAINED {
                return Err(OperatorRefusal::new(
                    "backup_requests_full",
                    "too many pending backup requests",
                ));
            }
            book.running.insert(id);
        }
        let mut pending = Pending {
            receipts: self,
            id,
            response: None,
        };
        let result = operation();
        pending.response = Some(result.clone());
        result
    }

    /// A missing receipt can also mean a restarted service or an expired
    /// result. Neither proves that the destination is empty.
    pub fn lookup(&self, id: Uuid) -> Response {
        let book = self.book();
        if book.running.contains(&id) {
            return Ok(json!({"requestId":id,"state":"running"}));
        }
        let Some((_, response)) = book.completed.iter().find(|(key, _)| *key == id) else {
            return Err(OperatorRefusal::new(
                "backup_result_unknown",
                "no retained result for this ID in the running service, check the destination before trying another backup",
            ));
        };
        Ok(match response {
            Some(Ok(report)) => json!({"requestId":id,"state":"completed","report":report}),
            Some(Err(error)) => {
                json!({"requestId":id,"state":"failed","code":error.code,"message":error.message})
            }
            None => json!({"requestId":id,"state":"unconfirmed"}),
        })
    }
}

struct Pending<'a> {
    receipts: &'a BackupReceipts,
    id: Uuid,
    response: Option<Response>,
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        // A worker unwinding cannot claim that the backup failed or
        // leave a permanently running job.
        let mut book = self.receipts.book();
        book.running.remove(&self.id);
        if book.completed.len() == RETAINED {
            book.completed.pop_front();
        }
        book.completed.push_back((self.id, self.response.take()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_receipts_bound_completions_without_evicting_pending_requests() {
        let receipts = BackupReceipts::default();
        let held = Uuid::new_v4();
        let mut ids = vec![];
        let report = receipts
            .run(held, || {
                for _ in 0..=RETAINED {
                    let id = Uuid::new_v4();
                    ids.push(id);
                    receipts.run(id, || Ok(json!(true))).unwrap();
                }
                assert_eq!(receipts.lookup(held).unwrap()["state"], "running");
                assert_eq!(
                    receipts
                        .run(held, || panic!("duplicate work"))
                        .unwrap_err()
                        .code,
                    "backup_request_exists"
                );
                Ok(json!({"files":7}))
            })
            .unwrap();
        assert_eq!(receipts.lookup(held).unwrap()["report"], report);
        assert_eq!(
            receipts.lookup(ids[0]).unwrap_err().code,
            "backup_result_unknown"
        );
        assert_eq!(
            receipts.lookup(ids[1]).unwrap_err().code,
            "backup_result_unknown"
        );
        assert_eq!(receipts.lookup(ids[2]).unwrap()["report"], true);
        assert_eq!(
            BackupReceipts::default().lookup(held).unwrap_err().code,
            "backup_result_unknown"
        );
    }

    #[test]
    fn backup_receipts_do_not_report_success_or_failure_when_a_worker_unwinds() {
        let receipts = BackupReceipts::default();
        let id = Uuid::new_v4();
        let unwind = std::panic::catch_unwind(|| receipts.run(id, || panic!("test worker")));
        assert!(unwind.is_err());
        assert_eq!(receipts.lookup(id).unwrap()["state"], "unconfirmed");
    }
}
