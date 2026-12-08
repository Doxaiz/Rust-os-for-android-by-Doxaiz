#!/usr/bin/env python3
"""Original Lineage VM baseline only; never a selected ARM GSI/phone boot claim."""
import json
import base64
import socket
import struct
import zlib
import os
from pathlib import Path
import re
import subprocess
import time
import zipfile

ROOT = Path('reports/ready-vm')
ARCHIVE = ROOT / 'vm.zip'


def extract_selected(archive, destination):
    """No extractall: only three exact leaf names, unique, bounded and regular."""
    names = {'vda.qcow2', 'vdb.qcow2', 'efi_vars.fd'}
    chosen = {}
    with zipfile.ZipFile(archive) as z:
        for entry in z.infolist():
            leaf = entry.filename.rsplit('/', 1)[-1]
            if leaf not in names:
                continue
            if leaf in chosen or entry.is_dir() or (entry.external_attr >> 16) & 0o170000 == 0o120000:
                raise ValueError('duplicate/nonregular VM asset')
            if entry.file_size > 12 * 1024**3 or entry.file_size < 1:
                raise ValueError('VM asset size outside bound')
            chosen[leaf] = entry
        if set(chosen) != names or sum(e.file_size for e in chosen.values()) > 20 * 1024**3:
            raise ValueError('missing/oversized matched disk set')
        for name, entry in chosen.items():
            with z.open(entry) as src, (destination / name).open('xb') as dst:
                total = 0
                while data := src.read(1024 * 1024):
                    total += len(data)
                    if total > entry.file_size:
                        raise ValueError('asset exceeds advertised size')
                    dst.write(data)
                if total != entry.file_size:
                    raise ValueError('short asset')
    return {name: entry.file_size for name, entry in chosen.items()}


def command(args, timeout=12):
    result = subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout, check=False)
    return result.returncode, result.stdout[:128 * 1024].decode(errors='replace')


def qmp_commands(path, commands):
    """Local Unix monitor only, bounded replies and timeout, no TCP exposure."""
    with socket.socket(socket.AF_UNIX) as sock:
        sock.settimeout(8)
        sock.connect(str(path))
        with sock.makefile('rwb') as stream:
            def receive():
                for _ in range(64):
                    line = stream.readline(65537)
                    if not line or len(line) > 65536:
                        raise ValueError('invalid bounded QMP reply')
                    reply = json.loads(line)
                    if 'event' not in reply:
                        return reply
                raise ValueError('too many QMP events')
            if 'QMP' not in receive():
                raise ValueError('missing QMP greeting')
            results = []
            for request in [{'execute': 'qmp_capabilities'}] + commands:
                stream.write(json.dumps(request).encode() + b'\n')
                stream.flush()
                reply = receive()
                if 'error' in reply or 'return' not in reply:
                    raise ValueError('QMP request failed: ' + str(reply)[:400])
                results.append(reply['return'])
            return results[1:]


def ppm_thumbnail(data):
    # QEMU screendump P6; reject unsupported headers instead of guessing layout.
    header = re.match(rb'P6\s+(\d+)\s+(\d+)\s+255\n', data)
    if not header:
        raise ValueError('unsupported QEMU PPM header')
    width, height = map(int, header.groups())
    if not 0 < width <= 4096 or not 0 < height <= 4096 or width * height > 5_000_000:
        raise ValueError('screen dimensions outside bound')
    rgb = data[header.end():]
    if len(rgb) != width * height * 3:
        raise ValueError('truncated/oversized PPM')
    tw = min(640, width)
    th = max(1, height * tw // width)
    rows = bytearray()
    for y in range(th):
        rows.append(0)  # PNG no-filter scanline
        for x in range(tw):
            offset = ((y * height // th) * width + x * width // tw) * 3
            rows.extend(rgb[offset:offset + 3])
    def chunk(kind, payload):
        return struct.pack('>I', len(payload)) + kind + payload + struct.pack('>I', zlib.crc32(kind + payload))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', tw, th, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(rows)) + chunk(b'IEND', b'')


def capture_screen(report):
    image = (ROOT / 'screen.ppm').resolve()
    result = qmp_commands(ROOT / 'monitor.sock', [
        {'execute': 'query-status'},
        {'execute': 'screendump', 'arguments': {'filename': str(image)}}])
    report['qmp_status'] = result[0]
    with image.open('rb') as src:
        thumbnail = ppm_thumbnail(src.read(15_000_100))
    (ROOT / 'screen-thumbnail.png').write_bytes(thumbnail)
    encoded = base64.b64encode(thumbnail).decode()
    if len(encoded) <= 50000:
        print('::notice title=Original VM screenshot thumbnail NOT boot proof::' + encoded)
    report['screenshot_captured'] = True


def main():
    ROOT.mkdir(parents=True, exist_ok=True)
    report = {'scope': 'original-ready-Lineage-x86_64-VM-not-ARM-GSI-or-DoxaizOS',
              'guest_memory_mib': 2048, 'selected_gsi_attached': False, 'phone_compatibility_verified': False,
              'boot_completed': False, 'performance_measured': False, 'release_approved': False}
    proc = None
    try:
        report['assets'] = extract_selected(ARCHIVE, ROOT)
        # UTM may store EFI vars in qcow2 despite the .fd extension.
        code, info = command(['qemu-img', 'info', '--output=json', str(ROOT / 'efi_vars.fd')])
        if code:
            raise ValueError('EFI vars format probe failed: ' + info[:400])
        metadata = json.loads(info)
        if metadata.get('format') not in ('raw', 'qcow2') or not 0 < metadata.get('virtual-size', 0) <= 2 * 1024**2:
            raise ValueError('unexpected bounded EFI vars geometry')
        report['efi_vars_input_format'] = metadata['format']
        report['efi_vars_virtual_bytes'] = metadata['virtual-size']
        code, info = command(['qemu-img', 'convert', '-f', metadata['format'], '-O', 'raw', str(ROOT / 'efi_vars.fd'), str(ROOT / 'vars.raw')])
        if code:
            raise ValueError('EFI vars conversion failed: ' + info[:400])
        firmware = Path('/usr/share/OVMF/OVMF_CODE_4M.fd')
        if not firmware.is_file():
            raise ValueError('required distro firmware absent')
        if not os.access('/dev/kvm', os.R_OK | os.W_OK):
            raise ValueError('KVM unavailable; no silent TCG fallback')
        # Disable guest egress/restrict networking; ADB forwarded on runner LOOPBACK only.
        args = ['qemu-system-x86_64', '-machine', 'q35', '-accel', 'kvm', '-cpu', 'host',
                '-smp', '2', '-m', '2048', '-display', 'none', '-monitor', 'none',
                '-qmp', f'unix:{ROOT / "monitor.sock"},server=on,wait=off',
                '-serial', 'file:' + str(ROOT / 'serial.txt'), '-no-reboot',
                '-drive', f'if=pflash,unit=0,file={firmware},format=raw,readonly=on',
                '-drive', f'if=pflash,unit=1,file={ROOT / "vars.raw"},format=raw,snapshot=on',
                '-vga', 'none', '-device', 'virtio-gpu-pci,id=android-gpu', '-device', 'qemu-xhci,id=usb-bus',
                '-device', 'usb-kbd,bus=usb-bus.0', '-device', 'usb-tablet,bus=usb-bus.0',
                '-device', 'virtio-rng-pci', '-device', 'virtio-serial',
                '-device', 'virtio-net-pci,netdev=net0', '-netdev',
                'user,id=net0,restrict=on,hostfwd=tcp:127.0.0.1:15555-:5555']
        for index, name in enumerate(('vda', 'vdb')):
            args += ['-device', f'virtio-blk-pci,drive={name},bootindex={index}',
                     '-drive', f'file={ROOT / (name + ".qcow2")},if=none,id={name},format=qcow2,snapshot=on']
        with (ROOT / 'qemu.txt').open('w') as log:
            proc = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT)
            deadline = time.monotonic() + 180
            while time.monotonic() < deadline and proc.poll() is None:
                connect_code, connect_text = command(['adb', 'connect', '127.0.0.1:15555'])
                report['last_adb_connect'] = {'exit': connect_code, 'text': connect_text[:500]}
                code, text = command(['adb', '-s', '127.0.0.1:15555', 'shell', 'getprop', 'sys.boot_completed'])
                report['last_boot_property_query'] = {'exit': code, 'text': text[:500]}
                if code == 0 and text.strip() == '1':
                    report['boot_completed'] = True
                    break
                time.sleep(10)
            report['qemu_exit_before_cleanup'] = proc.poll()
            if report['boot_completed']:
                observations = {}
                for key in ['ro.build.fingerprint', 'ro.build.version.sdk', 'ro.product.cpu.abilist', 'ro.build.type']:
                    code, text = command(['adb', '-s', '127.0.0.1:15555', 'shell', 'getprop', key])
                    if code != 0:
                        raise ValueError('ADB identity query failed')
                    observations[key] = text.strip()
                if 'x86_64' not in observations['ro.product.cpu.abilist'] or 'virtio_x86_64' not in observations['ro.build.fingerprint']:
                    raise ValueError('unexpected guest ABI')
                report['identity'] = observations
                for name, shell in [('meminfo', ['cat', '/proc/meminfo']), ('selinux', ['getenforce']),
                                    ('services', ['service', 'list']), ('memory-pressure', ['cat', '/proc/pressure/memory'])]:
                    code, text = command(['adb', '-s', '127.0.0.1:15555', 'shell'] + shell)
                    (ROOT / (name + '.txt')).write_text(text)
                    report[name + '_query_exit'] = code
            else:
                report['observation'] = 'no confirmed Android boot within budget; not boot PASS'
    except Exception as error:
        report['error'] = str(error)[:1000]
    finally:
        if proc is not None and proc.poll() is None:
            try:
                capture_screen(report)
            except Exception as error:
                report['screenshot_error'] = str(error)[:600]
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=10)
        qemu_log = ROOT / 'qemu.txt'
        if qemu_log.exists():
            report['qemu_diagnostics'] = qemu_log.read_text(errors='replace')[:1600]
        serial = ROOT / 'serial.txt'
        if serial.exists():
            # Small failure/boot diagnostics only, avoid giant API notice.
            with serial.open(errors='replace') as src:
                text = src.read(2 * 1024 * 1024)
            report['system_server_named_in_serial'] = 'system_server' in text
            report['adbd_diagnostics'] = [l[:300] for l in text.splitlines() if 'adbd' in l][-5:]
            report['serial_diagnostics'] = [l[:300] for l in text.splitlines()
                                            if re.search(r'(?:^|\s)init:\s|Kernel panic|Booting|error:', l)][-8:]
        (ROOT / 'result.json').write_text(json.dumps(report, indent=2) + '\n')
        message = json.dumps(report)
        print('::notice title=Original ready VM baseline NOT ARM GSI::' + message.replace('%', '%25').replace('\r', '%0D').replace('\n', '%0A'))
    # Diagnostic completion and boot approval are separate; missing boot must fail this gate.
    return 0 if report['boot_completed'] and 'error' not in report else 1


if __name__ == '__main__':
    raise SystemExit(main())
