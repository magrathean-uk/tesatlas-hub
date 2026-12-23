import importlib.util
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name('tesatlas-rename.py')
spec = importlib.util.spec_from_file_location('rename', SCRIPT)
rename = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rename)


class RenameTest(unittest.TestCase):
    def test_forms_and_unknown(self):
        result, counts = rename.transform('teslatlas Teslatlas TESLATLAS TeslAtlas', [])
        self.assertEqual(result, 'tesatlas Tesatlas TESATLAS TeslAtlas')
        self.assertEqual(counts['unknown'], 1)

    def test_keep_rules(self):
        self.assertTrue(rename.matches('docs/review/a/file', 'docs/review/**'))
        self.assertTrue(rename.matches('receipts/x', '**/receipts/**'))
        out, counts = rename.transform('com.magrathean.TeslatlasApp Teslatlas\nTeslatlas # rename:keep\n', ['com.magrathean.TeslatlasApp'])
        self.assertEqual(out, 'com.magrathean.TeslatlasApp Tesatlas\nTeslatlas # rename:keep\n')
        self.assertEqual(counts['kept'], 2)
        self.assertEqual(rename.transform('com.magrathean.TeslatlasApp.dev', ['com.magrathean.TeslatlasApp'])[0], 'com.magrathean.TesatlasApp.dev')

    def test_kept_content_moves_but_frozen_paths_do_not(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            subprocess.run(['git', 'init', '-q', temp], check=True)
            files = {
                'teslatlas-core/receipts/proof': 'Teslatlas receipt',
                'teslatlas-core/SHA256SUMS': 'Teslatlas checksum',
                'docs/review/teslatlas/old': 'Teslatlas history',
            }
            for path, content in files.items():
                target = root / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(content)
            subprocess.run(['git', '-C', temp, 'add', '.'], check=True)
            result = subprocess.run(['python3', str(SCRIPT), '--repo', temp, '--apply'], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual((root / 'tesatlas-core/receipts/proof').read_text(), 'Teslatlas receipt')
            self.assertEqual((root / 'tesatlas-core/SHA256SUMS').read_text(), 'Teslatlas checksum')
            self.assertEqual((root / 'docs/review/teslatlas/old').read_text(), 'Teslatlas history')
            check = subprocess.run(['python3', str(SCRIPT), '--repo', temp, '--check'], capture_output=True, text=True)
            self.assertEqual(check.returncode, 0, check.stdout + check.stderr)

    def test_repository_and_idempotence(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            subprocess.run(['git', 'init', '-q', str(root)], check=True)
            (root / 'Teslatlas').mkdir()
            (root / 'Teslatlas/teslatlas.txt').write_text('Teslatlas\n')
            (root / 'image.bin').write_bytes(b'\0teslatlas')
            subprocess.run(['git', '-C', temp, 'add', '.'], check=True)
            def invoke(mode):
                return subprocess.run(['python3', str(SCRIPT), '--repo', temp, mode], capture_output=True, text=True)
            first = invoke('--apply')
            self.assertEqual(first.returncode, 0, first.stderr)
            self.assertEqual((root / 'Tesatlas/tesatlas.txt').read_text(), 'Tesatlas\n')
            self.assertIn('SKIP binary image.bin', first.stdout)
            self.assertEqual(invoke('--check').returncode, 0)
            self.assertIn('changed=0 kept=0 unknown=0 paths=0', invoke('--apply').stdout)


if __name__ == '__main__': unittest.main()
