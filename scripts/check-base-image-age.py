#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Fail when a base image whose files ship in the Docker image is too old.

The runtime image supplies the C library and the roots image the public CA
roots. Both are pinned by digest, so nothing updates them by itself. Age is
measured from the commit being built, not from today: an old commit still
builds the same archive, and a new commit cannot carry old images. The builder
image is not checked, because it follows the pinned Rust release and ships
nothing but the compiled Hub.
"""

import argparse
import json
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path

MAXIMUM_AGE = timedelta(days=60)
SHIPPED_IMAGES = ("roots", "runtime")


def created_at(value):
    # The registry writes nanoseconds, which Python does not parse.
    return datetime.strptime(value[:19], "%Y-%m-%dT%H:%M:%S").replace(tzinfo=timezone.utc)


def stale_images(lock, reference):
    stale = []
    for name in SHIPPED_IMAGES:
        created = created_at(lock["images"][name]["linux_arm64_config_created"])
        if reference - created > MAXIMUM_AGE:
            stale.append(f"{name} image is from {created:%Y-%m-%d}")
    return stale


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    default_lock = Path(__file__).resolve().parent.parent / "packaging/docker/base-images.json"
    parser.add_argument("--lock", type=Path, default=default_lock)
    parser.add_argument("--epoch", type=int, required=True, help="commit time in Unix seconds")
    arguments = parser.parse_args()
    lock = json.loads(arguments.lock.read_text(encoding="utf-8"))
    reference = datetime.fromtimestamp(arguments.epoch, timezone.utc)
    stale = stale_images(lock, reference)
    if stale:
        print(
            f"base images are more than {MAXIMUM_AGE.days} days older than the commit: "
            + "; ".join(stale)
            + ". Refresh them as docs/guides/install-docker.md describes.",
            file=sys.stderr,
        )
        return 1
    print("base image age check passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
