// SPDX-License-Identifier: AGPL-3.0-only

//! The commands that the pages give, taken from the pages and run by a shell:
//! the fenced block after `<!-- journey: NAME -->`, with `/etc/tesatlas-hub`
//! replaced by the test's folder.

use std::{fs, process::Command};

use super::{BIN, Journey, LAN_IP, Mode, text};

/// A private address that the stand-in machine does not have.
const OTHER_IP: &str = "10.77.0.9";

/// A port that another program of the stand-in machine listens on.
const BUSY_PORT: u16 = 9;

fn page_block(page: &str, name: &str) -> String {
    let marker = format!("<!-- journey: {name} -->");
    let mut lines = page.lines().skip_while(|line| line.trim() != marker).skip(1);
    let fence = lines.next().unwrap_or_else(|| panic!("no block {name}"));
    let indent = fence.len() - fence.trim_start().len();
    assert!(fence.trim_start().starts_with("```"), "no block after {marker}");
    lines
        .take_while(|line| !line.trim_start().starts_with("```"))
        .map(|line| line.get(indent..).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

impl Journey {
    /// Runs `script` as the guide's reader would, with the guide's `hub`.
    fn shell(&self, script: &str) -> std::process::Output {
        let folder = self.tmp.path().to_str().expect("UTF-8");
        let script = format!(
            "set -euo pipefail\nhub() {{ \"$HUB_BIN\" --config \"$HUB_CONFIG\" \"$@\"; }}\n{}",
            script.replace("/etc/tesatlas-hub", folder)
        );
        // The environment of the Hub's own commands, for the `hub` it runs.
        let hub = self.command(&[]);
        let mut shell = Command::new("/bin/bash");
        shell.arg("-c").arg(script).env_clear();
        for (name, value) in hub.get_envs() {
            if let Some(value) = value {
                shell.env(name, value);
            }
        }
        shell.env("HUB_BIN", BIN).env("HUB_CONFIG", self.path("config.toml"));
        let output = self.run_with(shell, b"");
        assert!(output.status.success(), "{}{}", text(&output.stdout), text(&output.stderr));
        output
    }

    /// The renewal of the Debian guide, then the old identity files deleted.
    /// `ip`, `ss` and `systemctl` are stand-ins. The machine has [`LAN_IP`]. A
    /// restarted Hub listens where the configuration says, except on
    /// [`BUSY_PORT`], which another program holds. A failed start leaves the
    /// unit at its start limit, which only `reset-failed` clears.
    pub(super) fn renew_by_the_page(&mut self) {
        let guide = include_str!("../../docs/guides/install-debian.md");
        let renew = page_block(guide, "lan-renew");
        let restart = page_block(guide, "lan-renew-restart");
        let undo = page_block(guide, "lan-renew-undo");
        let port = self.port;
        let folder = self.tmp.path().to_str().expect("UTF-8").to_owned();
        let calls = self.path("systemctl.log");
        let stand_ins = format!(
            r#"ip() {{ printf '2: eth0    inet %s/24 scope global eth0\n' {LAN_IP}; }}
configured() {{ sed -n 's/^bind *= *"\(.*\)"/\1/p' /etc/tesatlas-hub/config.toml; }}
systemctl() {{
  printf '%s\n' "$*" >> '{folder}/systemctl.log'
  case "$1" in
    reset-failed) rm -f '{folder}/start-limit' ;;
    restart)
      rm -f '{folder}/listening'
      [ ! -e '{folder}/start-limit' ] || return 1
      case "$(configured)" in
        *:{BUSY_PORT}) : > '{folder}/start-limit' ;;
        *) configured > '{folder}/listening' ;;
      esac ;;
    show) echo 4242 ;;
    # `Type=simple`: active until the Hub has tried to bind.
    is-active) return 0 ;;
  esac
}}
ss() {{
  [ "$1" = -ltnp ] || return 1
  printf 'LISTEN 0 4096 %s:{BUSY_PORT} 0.0.0.0:* users:(("other",pid=999,fd=3))\n' {LAN_IP}
  [ ! -e '{folder}/listening' ] ||
    printf 'LISTEN 0 4096 %s 0.0.0.0:* users:(("tesatlas-hub",pid=4242,fd=9))\n' "$(cat '{folder}/listening')"
}}
sleep() {{ :; }}
"#
        );
        // Both blocks, as the reader runs them for one choice of address and port.
        let both = |ip: &str, port: u16| {
            self.shell(&format!("{stand_ins}LAN_IP={ip}\nLAN_PORT={port}\n{renew}\n{restart}\n"))
        };
        let restarts = || {
            fs::read_to_string(&calls)
                .unwrap_or_default()
                .lines()
                .filter(|call| call.starts_with("restart "))
                .count()
        };
        let configuration = || fs::read_to_string(self.path("config.toml")).expect("configuration");
        let original = configuration();
        let restarted = |output: &std::process::Output| {
            assert!(text(&output.stdout).contains("Restarted: the Hub listens"), "{}", text(&output.stderr));
        };
        let not_listening = |output: &std::process::Output| {
            assert!(!text(&output.stdout).contains("Restarted"), "{}", text(&output.stdout));
            assert!(text(&output.stderr).contains("does not listen"), "{}", text(&output.stderr));
        };

        // An address this machine does not have restarts nothing.
        let output = both(OTHER_IP, port);
        assert!(text(&output.stderr).contains("this machine has no address"), "{}", text(&output.stderr));
        assert_eq!(restarts(), 0);
        restarted(&both(LAN_IP, port));

        // Another program listens on the chosen port; then the copy goes back.
        not_listening(&both(LAN_IP, BUSY_PORT));
        self.shell(&format!("{stand_ins}{undo}\n"));
        assert_eq!(configuration(), original, "the copy of before the renewal");

        // A retry after a failed start, on port 443, whose URL names no port.
        not_listening(&both(LAN_IP, BUSY_PORT));
        restarted(&both(LAN_IP, 443));
        let configured = configuration();
        assert!(configured.contains(&format!("bind = \"{LAN_IP}:443\"")), "{configured}");
        assert!(configured.contains(&format!("public_url = \"https://{LAN_IP}/\"")), "{configured}");

        restarted(&both(LAN_IP, port));
        assert_eq!(restarts(), 6, "the copy put back included");

        // The owner's port stays, in the configuration as in the identity.
        let configured = fs::read_to_string(self.path("config.toml")).expect("configuration");
        assert!(configured.contains(&format!("bind = \"{LAN_IP}:{port}\"")), "{configured}");
        let made = self.answer(&self.run(&["lan-tls", "--listen-ip", LAN_IP, "--port", &port.to_string(), "--identity-only"]));
        assert_eq!(made["status"], "existing", "{made}");
        let field = |name: &str| made[name].as_str().expect("lan-tls field").to_owned();
        let renewed = (field("certificatePath"), field("privateKeyPath"), field("tlsPin"));
        let old = self.identity.replace(renewed).expect("identity");
        assert_ne!(old.2, field("tlsPin"), "a certificate of its own");
        fs::remove_file(old.0).expect("old certificate");
        fs::remove_file(old.1).expect("old key");
        // The test serves on loopback, now with the renewed identity.
        self.configure(Mode::Records);
    }

    /// The configuration step of "Go back", from the copy of step 4.
    #[cfg(not(target_os = "macos"))]
    pub(super) fn go_back_by_the_page(&self) {
        let page = include_str!("../../docs/operations/switch-to-recording.md");
        let block = page_block(page, "go-back-config");
        let before = fs::read(self.path("config.history-only.toml")).expect("copy of step 4");
        // A second run must not replace what the first one kept.
        self.shell(&block);
        self.shell(&block);
        let kept = fs::read(self.path("config.history-only.toml.before-go-back")).expect("kept copy");
        assert_eq!(kept, before);
        let configured = fs::read_to_string(self.path("config.toml")).expect("configuration");
        let (certificate, key, _) = self.identity.as_ref().expect("identity");
        assert!(configured.contains("mode = \"history-only\""), "{configured}");
        assert!(configured.contains(certificate.as_str()) && configured.contains(key.as_str()), "{configured}");
    }
}
