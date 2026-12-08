"""Makes src-tauri/icons from dev/icon.svg, and from the simpler dev/icon-small.svg for 32 pixels and less.

    python tools/icons.py
"""
import pathlib
import struct
import subprocess
import tempfile

root = pathlib.Path(__file__).resolve().parent.parent
out = root / 'src-tauri/icons'


def tauri(*args):
    subprocess.run(['node', root / 'node_modules/@tauri-apps/cli/tauri.js', 'icon', *args], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


tauri(root / 'dev/icon.svg', '-o', out)
with tempfile.TemporaryDirectory() as t:
    t = pathlib.Path(t)
    # Windows takes the first one for the taskbar.
    pictures = []
    for name, sizes in (('icon', (48, 40, 64, 96, 256)), ('icon-small', (32, 24, 20, 16))):
        tauri(root / f'dev/{name}.svg', '-o', t / name, '-p', ','.join(map(str, sizes)))
        pictures += [(s, (t / name / f'{s}x{s}.png').read_bytes()) for s in sizes]
    (out / '32x32.png').write_bytes((t / 'icon-small/32x32.png').read_bytes())
at = 6 + 16 * len(pictures)
head, body = struct.pack('<3H', 0, 1, len(pictures)), b''
for size, png in pictures:
    head += struct.pack('<4B2H2I', size % 256, size % 256, 0, 0, 1, 32, len(png), at + len(body))
    body += png
(out / 'icon.ico').write_bytes(head + body)
print('icon.ico', len(head + body))
