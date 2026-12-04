"""Rewrite an .ico so entries below 256 px are stored as BMP (DIB) and 256 px stays PNG.

The pixels are the same as in the input; only the storage format of each entry changes.

Why: `npx tauri icon` stores every entry as PNG. With such an icon, the Windows taskbar showed
Windows' plain window icon instead of the app icon, while the title bar and Explorer showed it.
With the same pixels stored as BMP, and the window given its large icon (src-tauri/src/main.rs),
the taskbar showed the app icon (tried on GitHub Actions' windows-latest, 2026-12-04). Either one
alone was not enough. The build checks the format (.github/workflows/build.yml).

Use (needs Pillow):
    npx tauri icon assets/logo/app-icon-1024.png -o <folder>
    python3 scripts/ico-small-entries-to-bmp.py <folder>/icon.ico src-tauri/icons/icon.ico
"""
import io, struct, sys
from PIL import Image

src, dst = sys.argv[1], sys.argv[2]
data = open(src, 'rb').read()
count = struct.unpack('<HHH', data[:6])[2]
entries = []
for i in range(count):
    w, h, _, _, _, _, size, off = struct.unpack('<BBBBHHII', data[6 + 16 * i:22 + 16 * i])
    blob = data[off:off + size]
    im = Image.open(io.BytesIO(blob)).convert('RGBA')
    side = im.width
    if side >= 256:
        payload = blob  # keep the PNG entry as it is
    else:
        px = im.tobytes()  # RGBA, top-down
        rows = []
        for y in range(side - 1, -1, -1):  # BMP rows are bottom-up
            row = px[y * side * 4:(y + 1) * side * 4]
            rows.append(b''.join(bytes((row[x+2], row[x+1], row[x], row[x+3])) for x in range(0, len(row), 4)))
        xor = b''.join(rows)
        stride = ((side + 31) // 32) * 4  # AND mask: 1 bit per pixel, rows padded to 32 bits
        and_rows = []
        for y in range(side - 1, -1, -1):
            bits = bytearray(stride)
            for x in range(side):
                if px[(y * side + x) * 4 + 3] == 0:
                    bits[x // 8] |= 0x80 >> (x % 8)
            and_rows.append(bytes(bits))
        header = struct.pack('<IiiHHIIiiII', 40, side, side * 2, 1, 32, 0, len(xor) + len(and_rows) * stride, 0, 0, 0, 0)
        payload = header + xor + b''.join(and_rows)
    entries.append((side, payload))

out = io.BytesIO()
out.write(struct.pack('<HHH', 0, 1, len(entries)))
offset = 6 + 16 * len(entries)
for side, payload in entries:
    b = 0 if side >= 256 else side
    out.write(struct.pack('<BBBBHHII', b, b, 0, 0, 1, 32, len(payload), offset))
    offset += len(payload)
for _, payload in entries:
    out.write(payload)
open(dst, 'wb').write(out.getvalue())
