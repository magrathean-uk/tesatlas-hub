// SPDX-License-Identifier: AGPL-3.0-only

//! The other recorder's database: a throwaway PostgreSQL server of the test's
//! own with the synthetic data of `fixtures/history-recorder` and the reader
//! role of the Debian guide. The server tools are the ones
//! `scripts/test-history-postgres.sh` finds; they refuse to run as `root`.

use std::{
    fs,
    io::Write as _,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const PASSWORD: &str = "switch-journey-reader-0001";

pub struct Recorder {
    tools: PathBuf,
    root: tempfile::TempDir,
    port: u16,
}

impl Recorder {
    pub fn start() -> Self {
        let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
        let found = Command::new("bash")
            .arg(repository.join("scripts/test-history-postgres.sh"))
            .arg("--find-postgres")
            .output()
            .expect("bash");
        assert!(found.status.success(), "{}", String::from_utf8_lossy(&found.stderr));
        let tools = PathBuf::from(String::from_utf8_lossy(&found.stdout).trim());
        // Short: the server's socket path is bounded.
        let root = tempfile::TempDir::new_in("/tmp").expect("temp dir");
        let port = TcpListener::bind("127.0.0.1:0").expect("free port").local_addr().expect("address").port();
        let recorder = Self { tools, root, port };
        let data = recorder.root.path().join("data");
        recorder.tool("initdb", |command| {
            command
                .arg("-D")
                .arg(&data)
                .args(["--username=fixture_owner", "--auth-local=trust", "--auth-host=reject", "--encoding=UTF8", "--locale=C"]);
        });
        fs::write(
            data.join("pg_hba.conf"),
            "local all fixture_owner trust\nhost recorder tesatlas_reader 127.0.0.1/32 scram-sha-256\n",
        )
        .expect("pg_hba.conf");
        let socket = recorder.root.path().to_str().expect("UTF-8").to_owned();
        recorder.tool("pg_ctl", |command| {
            command.arg("-D").arg(&data).arg("-l").arg(recorder.root.path().join("server.log")).args(["-w", "-o"]);
            command.arg(format!(
                "-h 127.0.0.1 -p {port} -k {socket} -c unix_socket_permissions=0700 -c timezone=UTC -c fsync=off"
            ));
            command.arg("start");
        });
        recorder.psql("postgres", "CREATE DATABASE recorder;");
        for file in ["schema.sql", "two-car.sql", "reader-role.sql"] {
            recorder.load(file);
        }
        recorder.psql("recorder", &format!("ALTER ROLE tesatlas_reader PASSWORD '{PASSWORD}';"));
        recorder
    }

    fn tool(&self, name: &str, arguments: impl FnOnce(&mut Command)) {
        let mut command = Command::new(self.tools.join(name));
        arguments(&mut command);
        // To files, not pipes: the server that `pg_ctl` leaves running would
        // hold a pipe open.
        let log = self.root.path().join(format!("{name}.log"));
        let output = || fs::OpenOptions::new().create(true).append(true).open(&log).expect("log");
        let status = command.stdin(Stdio::null()).stdout(output()).stderr(output()).status().expect(name);
        assert!(status.success(), "{name}: {}", fs::read_to_string(&log).unwrap_or_default());
    }

    pub fn load(&self, fixture: &str) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/history-recorder").join(fixture);
        self.psql("recorder", &fs::read_to_string(path).expect(fixture));
    }

    /// Runs `sql` as the database owner.
    pub fn psql(&self, database: &str, sql: &str) {
        let mut child = Command::new(self.tools.join("psql"))
            .args(["-X", "-q", "-v", "ON_ERROR_STOP=1", "-U", "fixture_owner", "-d", database, "-h"])
            .arg(self.root.path())
            .args(["-p", &self.port.to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("psql");
        child.stdin.take().expect("stdin").write_all(sql.as_bytes()).expect("SQL");
        let output = child.wait_with_output().expect("psql");
        assert!(output.status.success(), "psql: {}", String::from_utf8_lossy(&output.stderr));
    }

    /// The password-free URL of the reader.
    pub fn url(&self) -> String {
        format!("postgresql://tesatlas_reader@127.0.0.1:{}/recorder", self.port)
    }

    pub fn password(&self) -> &'static str {
        PASSWORD
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = Command::new(self.tools.join("pg_ctl"))
            .arg("-D")
            .arg(self.root.path().join("data"))
            .args(["-m", "immediate", "-w", "stop"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}
