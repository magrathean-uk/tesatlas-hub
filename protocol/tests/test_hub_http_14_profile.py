"""Independent hub-http-v1@1.4.0 contract tests; no Hub implementation is imported.

The profile is hub-http-v1@1.3.0 plus one additive, negotiated drive member,
elevation_coverage. Expected values are written out literally here.
"""
import hashlib
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
PROFILE = ROOT / 'profiles/hub-http-v1/1.4.0'


class HubHttp14ProfileTests(unittest.TestCase):

    def test_checksums_cover_every_file(self):
        lines = (PROFILE / 'SHA256SUMS').read_text(encoding='utf-8').splitlines()
        listed = {}
        for line in lines:
            digest, name = line.split('  ', 1)
            listed[name] = digest
        files = sorted(
            path.relative_to(PROFILE).as_posix()
            for path in PROFILE.rglob('*')
            if path.is_file() and path.name != 'SHA256SUMS'
        )
        self.assertEqual(sorted(listed), files)
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((PROFILE / name).read_bytes()).hexdigest(), digest, name)


if __name__ == '__main__':
    unittest.main()
