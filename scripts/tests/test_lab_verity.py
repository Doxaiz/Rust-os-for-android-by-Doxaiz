"""Independent verifier tests; no Android/boot acceptance implied."""
import hashlib
import importlib.util
from pathlib import Path
import tempfile
import subprocess
import sys
import json
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / 'check-lab-verity.py'
spec = importlib.util.spec_from_file_location('lab_verity', SCRIPT)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class LabVerityTests(unittest.TestCase):
    def test_multiple_levels_and_independent_mutations(self):
        payload = b'*' * (129 * 4096)
        salt = hashlib.sha256(b'DoxaizOS UNBOOTED lab tree experiment v1').digest()
        leaves = (hashlib.sha256(salt + payload[:4096]).digest() * 129).ljust(8192, b'\0')
        top = (hashlib.sha256(salt + leaves[:4096]).digest()
               + hashlib.sha256(salt + leaves[4096:]).digest()).ljust(4096, b'\0')
        root = hashlib.sha256(salt + top).hexdigest()
        self.assertEqual(root, 'a2b0c82831b0fc1603163ddbe1659553f7111a296698af1b5d74b5ad5e4f4e7f')
        original = payload + top + leaves
        facts = {'payload_bytes': str(len(payload)), 'tree_offset': str(len(payload)),
                 'tree_bytes': '12288', 'salt_hex': salt.hex(), 'root_digest_hex': root}
        with tempfile.TemporaryDirectory() as directory:
            image = Path(directory) / 'lab.img'
            image.write_bytes(original)
            self.assertTrue(module.verify(image, facts)['root_matches_independent_reference'])
            # Independently encode a minimal unsigned metadata fixture.
            metadata = bytearray(512)
            metadata[:4] = b'AVB0'
            def put(at, size, value):
                metadata[at:at+size] = value.to_bytes(size, 'big')
            for at, size, value in [(4,4,1), (20,8,256), (104,8,256),
                                     (256,8,1), (264,8,240), (272,4,1),
                                     (276,8,len(payload)), (284,8,len(payload)),
                                     (292,8,12288), (300,4,4096), (304,4,4096),
                                     (360,4,6), (364,4,32), (368,4,32)]:
                put(at, size, value)
            metadata[328:334] = b'sha256'
            metadata[436:442] = b'system'
            metadata[442:474] = salt
            metadata[474:506] = bytes.fromhex(root)
            meta_facts = dict(facts, unsigned_lab_vbmeta_hex=metadata.hex())
            self.assertTrue(module.verify(image, meta_facts)['unsigned_vbmeta_structure_matches_tree'])
            for position in (28, 120, 256, 276, 308, 436, 442, 474, 511):
                changed = bytearray(metadata)
                changed[position] ^= 1
                with self.assertRaises(ValueError, msg=f'metadata offset {position}'):
                    module.verify(image, dict(facts, unsigned_lab_vbmeta_hex=changed.hex()))
            # Actual CLI report contains multiple scope blocks. Only required
            # geometry fields participate in conflicting-duplicate checks.
            report = Path(directory) / 'generated-tree.txt'
            report.write_text('scope=generator\n' + ''.join(f'{k}={v}\n' for k, v in facts.items()) + 'scope=rust-verifier\n')
            cli = subprocess.run([sys.executable, str(SCRIPT), str(image), str(report)], capture_output=True, text=True)
            self.assertEqual(cli.returncode, 0, cli.stderr)
            self.assertTrue(json.loads(cli.stdout)['stored_tree_matches_independent_reference'])
            report.write_text(report.read_text() + 'payload_bytes=4096\n')
            cli = subprocess.run([sys.executable, str(SCRIPT), str(image), str(report)], capture_output=True, text=True)
            self.assertNotEqual(cli.returncode, 0)
            self.assertIn('conflicting report fields', cli.stderr)
            for position in (0, len(payload), len(original) - 1):
                changed = bytearray(original)
                changed[position] ^= 1
                image.write_bytes(changed)
                with self.assertRaises(ValueError):
                    module.verify(image, facts)
            image.write_bytes(original)
            with self.assertRaises(ValueError):
                module.verify(image, dict(facts, root_digest_hex='00' * 32))
            with self.assertRaises(ValueError):
                module.verify(image, dict(facts, tree_bytes='8192'))
            image.write_bytes(original[:-1])
            with self.assertRaises(ValueError):
                module.verify(image, facts)
