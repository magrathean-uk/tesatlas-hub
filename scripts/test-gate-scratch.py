#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Exercise the real gate loop with stub commands: results, skips, kept logs and a failed scratch write."""

from pathlib import Path
import resource
import shutil
import signal
import subprocess
import tempfile


def no_regular_file_writes():
    # mktemp still succeeds. Writing the command list must fail with EFBIG.
    signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
    resource.setrlimit(resource.RLIMIT_FSIZE, (0, 0))


def main():
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        scripts = root / "hub" / "scripts"
        tools = root / "bin"
        sdk = root / "hub" / "sdk-typescript"
        node = root / "toolchains" / "node-pinned" / "v1.2.3" / "bin"
        for path in (scripts, tools, sdk, node, root / "hub" / "protocol"):
            path.mkdir(parents=True)
        gate = scripts / "gate.sh"
        shutil.copyfile(Path(__file__).with_name("gate.sh"), gate)
        (sdk / ".node-version").write_text("1.2.3\n")
        (scripts / "build-env.sh").write_text(":\n")
        # `nice` stands for every check: the test suite reports counts, and one check can be made to fail.
        stubs = {
            scripts / "with-heavy-build-lock.sh": 'echo "locked $*"', tools / "uptime": "exit 0",
            node / "node": "exit 0", node / "npm": "exit 0",
            tools / "docker": "exit 1",
            tools / "systemctl": "echo active",
            tools / "date": "echo 23",  # the full gate runs at night only
            tools / "nice": """case "$*" in
    *" cargo test --locked")
        echo 'test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.01s'
        echo 'test result: ok. 3 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out' ;;
    *" --example interop_fixture")
        echo 'test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out' ;;
    *verify-own-code.py) echo 'first line of the output'; seq 40; exit "${STUB_OWN_CODE:-0}" ;;
esac""",
        }
        for path, body in stubs.items():
            path.write_text(f"#!/bin/sh\n{body}\n")
            path.chmod(0o700)
        env = {
            "HOME": folder,
            "TMPDIR": folder,
            "DEVMACHINE": folder,
            "HUB_GATE_LOCKED": "1",
            "PATH": f"{tools}:/usr/bin:/bin",
        }

        def run(*args, fail=False, own_code="0"):
            return subprocess.run(
                ["/bin/sh", str(gate), *args], env={**env, "STUB_OWN_CODE": own_code},
                capture_output=True, text=True, timeout=20,
                preexec_fn=no_regular_file_writes if fail else None,
            )

        # Without the marker the gate re-runs itself under the lock script beside it.
        del env["HUB_GATE_LOCKED"]
        unlocked = run("quick")
        assert unlocked.returncode == 0, unlocked.stderr
        assert unlocked.stdout.startswith("locked ") and unlocked.stdout.endswith("/hub/scripts/gate.sh quick\n"), unlocked.stdout
        env["HUB_GATE_LOCKED"] = "1"

        dry = run("--dry-run", "quick")
        names = [line.split()[2].rstrip(":") for line in dry.stdout.splitlines()]
        assert dry.returncode == 0 and names
        normal = run("quick")
        assert normal.returncode == 0, normal.stderr
        assert normal.stdout.splitlines() == [f"{name}: exit 0" for name in names] + [
            f"gate: {len(names)} passed, 0 failed, 0 skipped"], normal.stdout
        assert not list(root.glob("hub-gate.*")), "a passing gate keeps no logs"

        # Every check of the full list either runs or says why it does not.
        planned = {}
        for line in run("--dry-run", "full").stdout.splitlines():
            _, verb, name, rest = line.split(" ", 3)
            planned[name] = f"{name} exit 0" if verb == "run" else f"{name} skipped ({rest})"
        retired = {"mac-ui-compare-tests:", "home-assistant:", "mac-app:"}
        assert not retired & set(planned), sorted(retired & set(planned))
        assert "heavy-lock-tests:" in planned
        planned["cargo-test:"] += " (3 passed, 0 failed, 2 ignored)"
        planned["interop-tests:"] += " (2 passed, 0 failed, 0 ignored)"
        full = run("full")
        assert full.returncode == 0, full.stderr
        assert full.stdout.splitlines()[:-1] == list(planned.values()), full.stdout
        assert "history-postgres: skipped (needs the PostgreSQL server tools" in full.stdout

        # A failed check keeps its complete output and names the file.
        failing = run("quick", own_code="3")
        assert failing.returncode == 1 and "own-code: exit 3" in failing.stdout, failing.stdout
        (log,) = root.glob("hub-gate.*/*")
        assert f"gate: complete output of own-code: {log}" in failing.stderr
        assert log.read_text().startswith("first line of the output\n1\n")
        assert "first line of the output" not in failing.stderr
        shutil.rmtree(log.parent)

        broken = run("quick", fail=True)
        assert broken.returncode == 2, (broken.returncode, broken.stderr)
        assert "gate: cannot write check list" in broken.stderr
        assert not broken.stdout and not list(root.glob("hub-gate.*"))
        print(f"PASS: {len(names)} stub checks, scratch failure reported before any ran")


if __name__ == "__main__":
    main()
