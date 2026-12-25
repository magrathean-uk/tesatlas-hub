// SPDX-License-Identifier: AGPL-3.0-only

// A failed publication of a supervised run names the class of its error, and
// never its text. Synthetic data only.

#[derive(Clone, Default)]
struct FailureLog(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for FailureLog {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("log").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_failed_supervised_replay_logs_the_error_class() {
    let mut bed = TickBed::owner();
    let car = bed.collect_gate_published_car().await;
    bed.collect_gate_pending_change(car, false);
    drain_mark_outbox(&bed.store, car);
    bed.store
        .open()
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER deny_delta BEFORE INSERT ON sync_deltas
             BEGIN SELECT RAISE(ABORT, 'publication storage unavailable'); END;",
        )
        .unwrap();
    let guard = RunWriteGuard::new(AdmissionFence::default(), None);
    let log = FailureLog::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    // A second dispatcher keeps a call site that another test reached first enabled.
    let _anchor = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _capture = tracing::subscriber::set_default(subscriber);
    tracing::callsite::rebuild_interest_cache();

    replay_export_outbox_guarded(&bed.store, &bed.cursor_key, &[], bed.wall(), false, Some(&guard))
        .await
        .expect("the run goes on");

    let text = String::from_utf8(log.0.lock().expect("log").clone()).expect("UTF-8");
    let line = text.lines().find(|line| line.contains("export replay failed")).expect(&text);
    assert!(line.contains("error_class="), "{line}");
    assert!(!line.contains("storage unavailable"), "{line}");
}
