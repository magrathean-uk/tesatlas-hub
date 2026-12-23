# SPDX-License-Identifier: AGPL-3.0-only
"""Check the base-image age limit against synthetic lock files."""

import json
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "check-base-image-age.py"
COMMIT = datetime(2026, 12, 23, 12, 0, tzinfo=timezone.utc)


def run_check(ages_in_days):
    images = {
        name: {"linux_arm64_config_created": f"{COMMIT - timedelta(days=days):%Y-%m-%dT%H:%M:%S}.123456789Z"}
        for name, days in ages_in_days.items()
    }
    with tempfile.TemporaryDirectory() as folder:
        lock = Path(folder) / "base-images.json"
        lock.write_text(json.dumps({"images": images}), encoding="utf-8")
        return subprocess.run(
            [sys.executable, str(SCRIPT), "--lock", str(lock), "--epoch", str(int(COMMIT.timestamp()))],
            capture_output=True, text=True, check=False,
        )


class BaseImageAge(unittest.TestCase):
    def test_recent_shipped_images_pass_whatever_the_builder_age(self):
        result = run_check({"roots": 60, "builder": 400, "runtime": 1})
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_an_old_roots_image_fails_and_is_named(self):
        result = run_check({"roots": 61, "builder": 1, "runtime": 1})
        self.assertEqual(result.returncode, 1)
        self.assertIn("roots image", result.stderr)
        self.assertNotIn("runtime image", result.stderr)

    def test_an_old_runtime_image_fails(self):
        self.assertEqual(run_check({"roots": 1, "builder": 1, "runtime": 61}).returncode, 1)


if __name__ == "__main__":
    unittest.main()
