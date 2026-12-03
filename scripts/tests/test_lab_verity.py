"""Independent verifier tests; no Android/boot acceptance implied."""
import hashlib
import importlib.util
from pathlib import Path
import tempfile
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
