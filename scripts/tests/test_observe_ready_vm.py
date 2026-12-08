import importlib.util
from pathlib import Path
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location('ready_vm', Path(__file__).resolve().parents[1] / 'observe-ready-vm.py')
vm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(vm)


class ExtractTests(unittest.TestCase):
    def run_archive(self, entries, fail=False):
        with tempfile.TemporaryDirectory() as root:
            root = Path(root)
            archive = root / 'vm.zip'
            out = root / 'out'
            out.mkdir()
            with zipfile.ZipFile(archive, 'w') as z:
                for name, data in entries:
                    z.writestr(name, data)
            if fail:
                with self.assertRaises(ValueError):
                    vm.extract_selected(archive, out)
                self.assertEqual(list(out.iterdir()), [])
            else:
                result = vm.extract_selected(archive, out)
                self.assertEqual(set(result), {'vda.qcow2', 'vdb.qcow2', 'efi_vars.fd'})
                self.assertFalse((root / 'escape').exists())
                self.assertEqual(len(list(out.iterdir())), 3)

    def test_only_selected_leaves_written_to_explicit_paths(self):
        self.run_archive([('nested/' + n, b'x') for n in ('vda.qcow2', 'vdb.qcow2', 'efi_vars.fd')] + [('../escape', b'ignored')])

    def test_missing_set_refused(self):
        self.run_archive([('vda.qcow2', b'x')], fail=True)

    def test_duplicate_leaf_refused(self):
        self.run_archive([(n, b'x') for n in ('vda.qcow2', 'other/vda.qcow2', 'vdb.qcow2', 'efi_vars.fd')], fail=True)

    def test_symlink_refused(self):
        link = zipfile.ZipInfo('vda.qcow2')
        link.create_system = 3
        link.external_attr = 0o120777 << 16
        self.run_archive([(link, b'/etc/passwd'), ('vdb.qcow2', b'x'), ('efi_vars.fd', b'x')], fail=True)


class ScreenshotTests(unittest.TestCase):
    def test_ppm_becomes_png(self):
        data = vm.ppm_thumbnail(b'P6\n2 1\n255\n' + bytes([255, 0, 0, 0, 255, 0]))
        self.assertTrue(data.startswith(b'\x89PNG\r\n\x1a\n'))
        self.assertIn(b'IHDR', data)
        self.assertIn(b'IEND', data)

    def test_invalid_and_truncated_ppm_refused(self):
        for data in [b'', b'P3 1 1 255 0 0 0', b'P6\n1 1\n255\nxx', b'P6\n99999 1\n255\n']:
            with self.assertRaises(ValueError):
                vm.ppm_thumbnail(data)
