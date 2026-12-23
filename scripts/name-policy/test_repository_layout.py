#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Layout refusal controls over candidate manifests; no VCS commands."""
import hashlib
import json
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
VERIFIER = ROOT / 'scripts/verify-repository-layout.py'
REQUIRED = ['scripts/verify-name-policy.py', 'scripts/test-name-policy.sh'] + [
    'scripts/name-policy/' + name + '.json' for name in ('allow', 'pins', 'milestones')]


class LayoutTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='hub-layout-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / 'candidate'
        self.root.mkdir()
        for name in ['README', 'SECURITY', 'SUPPORT', 'CONTRIBUTING', 'CODE_OF_CONDUCT']:
            self.put('.github/' + name + '.md', '# ' + name + '\n')
        self.put('docs/index.md', '# Documentation\n[Guide](guides/operator-guide.md)\n')
        self.put('docs/guides/operator-guide.md', '# Guide\n[Security](../../.github/SECURITY.md)\n')
        for domain in ['api', 'application', 'auth', 'collection', 'geo', 'import', 'platform', 'runtime', 'storage', 'sync']:
            self.put('src/' + domain + '/mod.rs', '// SPDX-License-Identifier: AGPL-3.0-only\n')
        self.put('src/lib.rs', '// SPDX-License-Identifier: AGPL-3.0-only\n')
        for path in REQUIRED:
            self.put(path, '{}\n' if path.endswith('.json') else '# Synthetic fixture\n')
        # Match the approved inventory shape using synthetic bytes only.
        rows = []
        for name in (
            '.github/CONTRIBUTING.md', 'LICENSE', 'NOTICE',
            'docs/governance/corporate-contributor-assignment-agreement.md',
            'docs/governance/developer-certificate-of-origin-1.1.md',
            'docs/governance/governance.md',
            'docs/governance/individual-contributor-assignment-agreement.md',
            'docs/legal/additional-terms.md', 'docs/legal/overview.md', 'docs/legal/trademarks.md',
        ):
            self.put(name, '# Synthetic approved file\n')
            digest = hashlib.sha256((self.root / name).read_bytes()).hexdigest()
            rows.append(f'{digest}  {name}\n')
        self.put('docs/legal/owner-controlled-files.sha256', ''.join(rows))

    def put(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def check(self, expected):
        files = []
        for path in sorted(self.root.rglob('*')):
            if path.is_file():
                payload = path.read_bytes()
                files.append(dict(path=path.relative_to(self.root).as_posix(), sha256=hashlib.sha256(payload).hexdigest(),
                                  bytes=len(payload), mode=f'{stat.S_IMODE(path.stat().st_mode):04o}'))
        manifest = Path(self.temp.name) / 'candidate.json'
        manifest.write_text(json.dumps(dict(schema='tesatlas.candidate-source-manifest/v1', files=files)))
        result = subprocess.run([sys.executable, '-B', str(VERIFIER), '--repo', str(self.root), '--candidate-manifest', str(manifest)],
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.assertEqual(result.returncode == 0, expected, result.stdout + result.stderr)
        return result

    def test_valid(self):
        self.assertIn('0 root Markdown', self.check(True).stdout)
        self.put('AGENTS.md', '# Instructions\n')
        self.assertIn('1 root Markdown', self.check(True).stdout)

    def test_mac_app_source_line_limit(self):
        path = 'macos/TesatlasHubApp/TesatlasHubApp/Example.swift'
        self.put(path, '//\n' * 3_000)
        self.check(True)
        self.put(path, '//\n' * 3_001)
        self.assertIn('Swift source exceeds 3000 lines', self.check(False).stderr)

    def test_every_gate_file_is_required(self):
        for name in REQUIRED:
            path = self.root / name
            content = path.read_bytes()
            path.unlink()
            with self.subTest(path=name):
                self.check(False)
            path.write_bytes(content)

    def test_root_markdown(self):
        for name in ['README.md', 'CLAUDE.md']:
            self.put(name, '# Disallowed\n')
            with self.subTest(path=name):
                self.check(False)
            (self.root / name).unlink()

    def test_document_name(self):
        self.put('docs/guides/Bad_Name.md', '# Disallowed\n')
        self.check(False)

    def test_broken_link(self):
        self.put('docs/index.md', '[Missing](missing.md)\n')
        self.check(False)

    def test_tool_metadata(self):
        self.put('.claude/settings.md', '# Local settings\n')
        self.check(False)

    def test_flat_source(self):
        self.put('src/server.rs', '// Flat\n')
        self.check(False)

    def test_rust_line_limit(self):
        self.put('src/api/oversized.rs', '// line\n' * 3001)
        self.check(False)

    def test_task_code_name(self):
        self.put('src/api/v2_rows.rs', '// Rows\n')
        self.check(True)
        self.put('src/api/m06_t99.rs', '// Tests\n')
        self.assertIn('src/api/m06_t99.rs', self.check(False).stderr)

    def test_a_module_counts_with_its_fragments(self):
        names = [f'part_{index}.rs' for index in range(6)]
        for name in names:
            self.put('src/api/' + name, '// line\n' * 2900)
        self.check(True)
        self.put('src/api/whole.rs', ''.join(f'include!("{name}");\n' for name in names))
        self.assertIn('src/api/whole.rs (17406)', self.check(False).stderr)

    def test_owner_lock(self):
        self.check(True)
        self.put('NOTICE', 'Changed notice\n')
        self.check(False)

    def test_incomplete_owner_lock(self):
        lock = self.root / 'docs/legal/owner-controlled-files.sha256'
        lock.write_text(''.join(line for line in lock.read_text().splitlines(True)
                                if not line.endswith('  NOTICE\n')))
        self.check(False)


if __name__ == '__main__':
    unittest.main(verbosity=2)
