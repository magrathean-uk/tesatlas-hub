#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Exercise the real gate loop with stub commands and a failed scratch write."""

import os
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
        tools = root / "scripts" / "dev"
        sdk = root / "hub" / "sdk-typescript"
        node = root / "toolchains" / "node-pinned" / "v1.2.3" / "bin"
        for path in (scripts, tools, sdk, node, root / "hub" / "protocol"):
            path.mkdir(parents=True)
        gate = scripts / "gate.sh"
        shutil.copyfile(Path(__file__).with_name("gate.sh"), gate)
        (sdk / ".node-version").write_text("1.2.3\n")
        (tools / "env.sh").write_text(":\n")
        for path in (tools / "with-heavy-build-lock.sh", tools / "nice",
                     tools / "uptime", node / "node", node / "npm"):
            path.write_text("#!/bin/sh\nexit 0\n")
            path.chmod(0o700)
        env = {
            "HOME": folder,
            "TMPDIR": folder,
            "DEVMACHINE": folder,
            "HUB_GATE_LOCKED": "1",
            "PATH": f"{tools}:/usr/bin:/bin",
        }

        def run(*args, fail=False):
            return subprocess.run(
                ["/bin/sh", str(gate), *args], env=env,
                capture_output=True, text=True, timeout=20,
                preexec_fn=no_regular_file_writes if fail else None,
            )

        dry = run("--dry-run", "quick")
        names = [line.split()[2].rstrip(":") for line in dry.stdout.splitlines()]
        assert dry.returncode == 0 and names
        normal = run("quick")
        assert normal.returncode == 0, normal.stderr
        assert normal.stdout.splitlines() == [f"{name}: exit 0" for name in names]
        broken = run("quick", fail=True)
        assert broken.returncode == 2, (broken.returncode, broken.stderr)
        assert "gate: cannot write check list" in broken.stderr
        assert not broken.stdout and not list(root.glob("hub-gate.*"))
        print(f"PASS: {len(names)} stub checks, scratch failure reported before any ran")


if __name__ == "__main__":
    main()
