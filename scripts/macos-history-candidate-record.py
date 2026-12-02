#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only

"""Record and check the exact unsigned AppKit and Rust build outputs."""

import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import stat
import subprocess
import sys
import tempfile


APP = "Tesatlas Hub.app"
EMBEDDED = "Contents/Resources/tesatlas-hub"
MAIN = "Contents/MacOS/Tesatlas Hub"
SOURCE_URL = "https://github.com/magrathean-uk/tesatlas-hub/tree/"


def output(*command, env=None):
    return subprocess.check_output(command, env=env, text=True).strip()


def digest(file):
    with file.open("rb") as stream:
        sha = hashlib.sha256()
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            sha.update(block)
        return sha.hexdigest()


def files(app):
    rows = []
    for path in sorted(app.rglob("*")):
        mode = path.lstat().st_mode
        if stat.S_ISDIR(mode):
            continue
        if not stat.S_ISREG(mode) or path.name.startswith("._") or path.name == ".DS_Store":
            raise ValueError(f"unsafe bundle entry {path.relative_to(app)}")
        rows.append({
            "path": path.relative_to(app).as_posix(),
            "sha256": digest(path),
            "bytes": path.stat().st_size,
            "mode": stat.S_IMODE(mode),
        })
    return rows


def identity(app, version, commit):
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("missing exact source identity")
    with (app / "Contents/Info.plist").open("rb") as stream:
        pl = plistlib.load(stream)
    if any((
        pl.get("CFBundleIdentifier") != "eu.tesatlas.hub.app",
        pl.get("TesatlasHubBuildConfiguration") != "Release",
        pl.get("CFBundleShortVersionString") != version,
        pl.get("TesatlasHubVersion") != version,
        pl.get("TesatlasHubSourceCommit") != commit,
        pl.get("LSMinimumSystemVersion") != "13.0",
    )):
        raise ValueError("AppKit identity does not match the release candidate")
    for executable in (app / MAIN, app / EMBEDDED):
        if executable.is_symlink() or not os.access(executable, os.X_OK):
            raise ValueError("a bundled executable is missing or unsafe")
        if output("/usr/bin/lipo", "-archs", str(executable)) != "arm64":
            raise ValueError("the app and service must both be Apple silicon")
    resources = app / "Contents/Resources"
    if any((resources / name).exists() for name in ("tesla-http-proxy", "fleet-telemetry")):
        raise ValueError("history candidate contains a collector sidecar")
    with tempfile.TemporaryDirectory(prefix="tesatlas-candidate-check-") as home:
        env = {"HOME": home, "TMPDIR": home, "PATH": "/usr/bin:/bin", "RUST_LOG": "off"}
        if not output(str(app / EMBEDDED), "--version", env=env).endswith(f" {version}"):
            raise ValueError("embedded service version differs")
        config = Path(home) / "config.toml"
        if output(str(app / EMBEDDED), "--config", str(config), "source", env=env) != SOURCE_URL + commit:
            raise ValueError("embedded service source differs")
        config.write_text(
            f"data_dir = {json.dumps(home + '/hub')}\n"
            'bind = "127.0.0.1:8723"\n'
            "[collector.legacy_auth]\nenabled = false\n"
            '[import_source]\nmode = "history-only"\n'
        )
        preflight = json.loads(output(
            str(app / EMBEDDED), "--config", str(config), "preflight", "--history-only", env=env,
        ))
        if (preflight["sourceCommit"], preflight["buildVersion"], preflight["buildProfile"]) != (
            commit, version, "release",
        ):
            raise ValueError("embedded service is from a different build")


def create(directory, version, commit, lock):
    app = directory / APP
    identity(app, version, commit)
    value = {
        "format": 1,
        "purpose": "private_history_candidate",
        "signature": "unsigned",
        "app": APP,
        "version": version,
        "sourceCommit": commit,
        "cargoLockSha256": digest(lock),
        "toolchains": {
            "rust": output("rustc", "--version"),
            "xcode": output("xcodebuild", "-version"),
            "xcodegen": output("xcodegen", "--version"),
            "sdk": output("xcrun", "--sdk", "macosx", "--show-sdk-version"),
        },
        "files": files(app),
    }
    (directory / "manifest.json").write_text(json.dumps(value, indent=2, sort_keys=True) + "\n")


def verify(directory):
    manifest = json.loads((directory / "manifest.json").read_text())
    app = directory / APP
    if app.is_symlink() or not app.is_dir():
        raise ValueError("the candidate app is missing or unsafe")
    if (manifest["format"], manifest["purpose"], manifest["signature"], manifest["app"]) != (
        1, "private_history_candidate", "unsigned", APP,
    ):
        raise ValueError("the private build record is unsupported")
    if files(app) != manifest["files"]:
        raise ValueError("the candidate has changed since its build record")
    identity(app, manifest["version"], manifest["sourceCommit"])
    print(f"Verified unsigned Tesatlas Hub {manifest['version']} from {manifest['sourceCommit']}")


if __name__ == "__main__":
    try:
        if sys.argv[1] == "create" and len(sys.argv) == 6:
            create(Path(sys.argv[2]), sys.argv[3], sys.argv[4], Path(sys.argv[5]))
        elif sys.argv[1] == "verify" and len(sys.argv) == 3:
            verify(Path(sys.argv[2]))
        else:
            raise ValueError("expected create or verify with a candidate directory")
    except (OSError, subprocess.CalledProcessError, ValueError, KeyError) as error:
        raise SystemExit(f"candidate record: {error}")
