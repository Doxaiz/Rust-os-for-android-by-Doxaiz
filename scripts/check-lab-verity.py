#!/usr/bin/env python3
"""Independent read-only hashlib reference for the Rust LAB tree experiment.
Not a signing/flashing tool; not signature/FEC/device trust verification.
"""
import hashlib
import json
from pathlib import Path
import sys

BLOCK = 4096


def verify(image, facts):
    payload = int(facts['payload_bytes'])
    tree = int(facts['tree_bytes'])
    offset = int(facts['tree_offset'])
    salt = bytes.fromhex(facts['salt_hex'])
    root = bytes.fromhex(facts['root_digest_hex'])
    if not (BLOCK < payload <= 4 * 1024**3 and payload % BLOCK == 0):
        raise ValueError('unsupported payload bound/alignment')
    if offset != payload or len(salt) > 64 or len(root) != 32:
        raise ValueError('unsupported lab tree profile')
    if not image.is_file() or image.is_symlink() or image.stat().st_size != payload + tree:
        raise ValueError('image size/type differs')
    sizes = []
    size = payload
    while size > BLOCK:
        size = ((size + BLOCK - 1) // BLOCK * 32 + BLOCK - 1) // BLOCK * BLOCK
        sizes.append(size)
    if sum(sizes) != tree or tree > 32 * 1024**2:
        raise ValueError('tree geometry differs')
    offsets = [offset + sum(sizes[level + 1:]) for level in range(len(sizes))]
    with image.open('rb') as stream:
        def read_at(where, count):
            stream.seek(where)
            data = stream.read(count)
            if len(data) != count:
                raise ValueError('short read')
            return data
        # Read source blocks from disk, not computed Rust/Python level buffers.
        # For upper levels their stored input was already checked at lower level.
        for level, output_size in enumerate(sizes):
            source_offset = 0 if level == 0 else offsets[level - 1]
            source_size = payload if level == 0 else sizes[level - 1]
            blocks = source_size // BLOCK
            for out_block in range(output_size // BLOCK):
                expected = bytearray(BLOCK)
                for slot in range(128):
                    index = out_block * 128 + slot
                    if index >= blocks:
                        break
                    data = read_at(source_offset + index * BLOCK, BLOCK)
                    expected[slot * 32:(slot + 1) * 32] = hashlib.sha256(salt + data).digest()
                stored = read_at(offsets[level] + out_block * BLOCK, BLOCK)
                if stored != expected:
                    raise ValueError(f'level {level} block {out_block}: stored hash mismatch')
        if hashlib.sha256(salt + read_at(offsets[-1], BLOCK)).digest() != root:
            raise ValueError('root mismatch')
    metadata_checked = False
    if 'unsigned_lab_vbmeta_hex' in facts:
        blob = bytes.fromhex(facts['unsigned_lab_vbmeta_hex'])
        def integer(at, size):
            return int.from_bytes(blob[at:at + size], 'big')
        if len(blob) != 512 or blob[:4] != b'AVB0':
            raise ValueError('invalid lab vbmeta size/magic')
        if (integer(4, 4), integer(8, 4), integer(12, 8), integer(20, 8), integer(28, 4)) != (1, 0, 0, 256, 0):
            raise ValueError('lab vbmeta must be unsigned algorithm NONE')
        if any(blob[32:104]) or integer(104, 8) != 256 or any(blob[112:128]) or any(blob[176:256]):
            raise ValueError('lab vbmeta unexpected key/auth/flags/rollback/descriptor layout')
        d = blob[256:]
        number = lambda at, size: int.from_bytes(d[at:at + size], 'big')
        if (number(0, 8), number(8, 8), number(16, 4)) != (1, 240, 1):
            raise ValueError('lab hashtree descriptor header differs')
        if (number(20, 8), number(28, 8), number(36, 8), number(44, 4), number(48, 4)) != (payload, offset, tree, 4096, 4096):
            raise ValueError('lab hashtree geometry differs')
        if any(d[52:72]) or d[72:104] != b'sha256'.ljust(32, b'\0'):
            raise ValueError('lab FEC/algorithm differs')
        if (number(104, 4), number(108, 4), number(112, 4)) != (6, 32, 32) or any(d[116:180]):
            raise ValueError('lab lengths/flags/reserved differ')
        if d[180:186] != b'system' or d[186:218] != salt or d[218:250] != root or any(d[250:]):
            raise ValueError('lab partition/salt/root differs')
        metadata_checked = True
    return {
        'scope': 'independent-python-hashlib-lab-tree-consistency-only',
        'payload_bytes': payload, 'tree_bytes': tree, 'levels': len(sizes),
        'stored_tree_matches_independent_reference': True,
        'root_matches_independent_reference': True,
        'shares_rust_tree_implementation': False,
        'unsigned_vbmeta_structure_matches_tree': metadata_checked,
        'unsigned_vbmeta_is_signature_verification': False,
        'signature_verified': False, 'fec_verified': False,
        'device_trust_verified': False, 'boot_approved': False,
    }


def main():
    if len(sys.argv) != 3:
        raise ValueError('Usage: check-lab-verity.py LAB_IMAGE GENERATED_TREE_REPORT')
    report = Path(sys.argv[2])
    if report.stat().st_size > 16384:
        raise ValueError('report bound exceeded')
    facts = {}
    for line in report.read_text().splitlines():
        if '=' in line:
            key, value = line.split('=', 1)
            if key not in {'payload_bytes', 'tree_bytes', 'tree_offset', 'salt_hex', 'root_digest_hex', 'unsigned_lab_vbmeta_hex'}:
                continue
            if key in facts and facts[key] != value:
                raise ValueError('conflicting report fields')
            facts[key] = value
    print(json.dumps(verify(Path(sys.argv[1]), facts), sort_keys=True))


if __name__ == '__main__':
    try:
        main()
    except (ValueError, OSError, KeyError) as error:
        print(f'Independent tree check refused: {error}', file=sys.stderr)
        sys.exit(1)
