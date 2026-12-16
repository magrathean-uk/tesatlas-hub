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

    /// On the normal path exercise the service's graceful shutdown.
    pub fn stop(mut self, limit: Duration) {
        if self.try_wait().expect("serve state").is_some() {
            return;
        }
        let _ = kill_process(self.pid(), Signal::TERM);
        let started = Instant::now();
        while self.try_wait().expect("serve state").is_none() {
            assert!(started.elapsed() < limit, "serve did not stop on SIGTERM");
            std::thread::sleep(Duration::from_millis(100));
        }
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
