# SPDX-License-Identifier: AGPL-3.0-only
"""Synthetic command outcomes for UI comparison evidence, without a display."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


SCRIPT = Path(__file__).with_name("compare-macos-ui.sh")


class ComparisonTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        for name in ("ref", "capture", "out"):
            (self.root / name).mkdir()
        for name in ("ref", "capture"):
            (self.root / name / "R01.png").touch()
        tool = self.root / "magick"
        tool.write_text(r"""#!/bin/sh
case "$1" in
    identify) printf '16x16' ;;
    montage)
        shift
        for arg in "$@"; do sheet=$arg; done
        while [ "$1" != "-tile" ]; do
            printf '%s\n' "$1"
            shift
        done > "$sheet" ;;
    compare)
        printf '%s\n' "$DIAGNOSTIC" >&2
        if [ "$HEATMAP" = yes ]; then printf 'fixture' > "$6"; fi
        exit "$RESULT" ;;
esac
""")
        tool.chmod(0o700)

    def compare(self, result, diagnostic, write=True, output="out"):
        return subprocess.run(
            ["sh", str(SCRIPT.resolve()), "ref", "capture", output],
            cwd=self.root, capture_output=True, text=True,
            env=dict(os.environ, PATH=f"{self.root}:{os.environ['PATH']}",
                     DIAGNOSTIC=diagnostic, HEATMAP="yes" if write else "no", RESULT=str(result)),
        )

    def test_metrics_survive_an_ordinary_difference(self):
        for rc, value in ((0, "0 (0)"), (1, "32764.2 (0.49995)"), (1, "1.234e-8")):
            with self.subTest(value=value):
                result = self.compare(rc, value)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual((self.root / "out/metrics.tsv").read_text().splitlines(),
                                 ["scene\tssim", "R01\t" + value.replace(" ", "")])
                self.assertEqual((self.root / "out/R01-heatmap.png").read_text(), "fixture")

    def test_contact_sheet_receives_each_path_intact(self):
        for area in ("ref", "capture"):
            (self.root / area / "R02 two.png").touch()
        output = "output with spaces"
        result = self.compare(0, "0 (0)", output=output)
        self.assertEqual(result.returncode, 0, result.stderr)
        sheet = self.root / output / "contact-sheet.png"
        self.assertEqual(sheet.read_text().splitlines(), [
            f"{output}/R01-side-by-side.png", f"{output}/R02 two-side-by-side.png",
        ])

    def test_error_text_or_a_stale_heatmap_cannot_pass(self):
        for rc, value, write in [(2, "0.6", True), (1, "write failed", True),
                                 (0, "0.5\nwarning", True), (1, "0.5", False),
                                 (0, "", True), (1, "0.5 0.3", True)]:
            with self.subTest(rc=rc, value=value, write=write):
                (self.root / "out/R01-heatmap.png").write_text("previous run")
                result = self.compare(rc, value, write)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual((self.root / "out/metrics.tsv").read_text(), "scene\tssim\n")
                self.assertEqual((self.root / "out/R01-heatmap.png").read_text(), "previous run")


if __name__ == "__main__":
    unittest.main()
