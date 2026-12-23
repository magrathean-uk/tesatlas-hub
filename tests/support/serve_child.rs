// SPDX-License-Identifier: AGPL-3.0-only

use rustix::process::{Pid, Signal, kill_process};
use std::{
    io,
    process::{Child, ExitStatus},
    time::{Duration, Instant},
};

/// Own the child from spawn, including the part before the first status reply.
pub struct ServeChild(pub Child);

impl ServeChild {
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.0.try_wait()
    }

    pub fn pid(&self) -> Pid {
        Pid::from_raw(self.0.id() as i32).expect("serve PID")
    }

    /// On the normal path exercise the service's graceful shutdown. The
    /// service must still be running, since a silent Hub proves nothing once
    /// it is dead, and must report success. A journey that expects an exit of
    /// its own waits for it with [`Self::try_wait`].
    #[track_caller]
    pub fn stop(mut self, limit: Duration) {
        if let Some(status) = self.try_wait().expect("serve state") {
            panic!("serve ended before it was stopped: {status}");
        }
        kill_process(self.pid(), Signal::TERM).expect("SIGTERM");
        let started = Instant::now();
        let status = loop {
            if let Some(status) = self.try_wait().expect("serve state") {
                break status;
            }
            assert!(started.elapsed() < limit, "serve did not stop on SIGTERM");
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!(status.success(), "serve did not stop cleanly on SIGTERM: {status}");
    }
}

impl Drop for ServeChild {
    fn drop(&mut self) {
        if !matches!(self.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}
