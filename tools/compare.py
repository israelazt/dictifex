"""Compares two folders of PNG shots pixel by pixel.

Usage: python tools/compare.py <before> <after>

Reads 8-bit RGBA PNG without interlacing (what the snapshots write); any other format is
named and the program exits with 2. Exits with 1 when something differs.
"""

import struct
import sys
import zlib
from pathlib import Path

SIGNATURE = b"\x89PNG\r\n\x1a\n"
BPP = 4


class Unsupported(Exception):
    pass


def chunks(data):
    at = len(SIGNATURE)
    while at < len(data):
        (length,) = struct.unpack(">I", data[at : at + 4])
        yield data[at + 4 : at + 8], data[at + 8 : at + 8 + length]
        at += 12 + length


def paeth(a, b, c):
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    return b if pb <= pc else c


def unfilter(kind, line, above):
    if kind == 0:
        return line
    if kind == 2:
        return bytearray((x + y) & 255 for x, y in zip(line, above))
    for i in range(len(line)):
        left = line[i - BPP] if i >= BPP else 0
        if kind == 1:
            line[i] = (line[i] + left) & 255
        elif kind == 3:
            line[i] = (line[i] + (left + above[i]) // 2) & 255
        elif kind == 4:
            corner = above[i - BPP] if i >= BPP else 0
            line[i] = (line[i] + paeth(left, above[i], corner)) & 255
        else:
            raise Unsupported(f"filter {kind}")
    return line


def read_png(path):
    data = path.read_bytes()
    if not data.startswith(SIGNATURE):
        raise Unsupported("not a PNG")
    header, packed = None, []
    for name, body in chunks(data):
        if name == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif name == b"IDAT":
            packed.append(body)
    width, height, depth, color, _, _, interlace = header
    if (depth, color, interlace) != (8, 6, 0):
        raise Unsupported(f"depth {depth}, color type {color}, interlace {interlace}")
    raw = zlib.decompress(b"".join(packed))
    stride = width * BPP
    rows, above = [], bytearray(stride)
    for y in range(height):
        at = y * (stride + 1)
        above = unfilter(raw[at], bytearray(raw[at + 1 : at + 1 + stride]), above)
        rows.append(above)
    return width, height, rows


def difference(before, after):
    """None when equal; otherwise a line that says how they differ."""
    if before.read_bytes() == after.read_bytes():
        return None
    w1, h1, a = read_png(before)
    w2, h2, b = read_png(after)
    if (w1, h1) != (w2, h2):
        return f"size {w1}x{h1} -> {w2}x{h2}"
    count, biggest, xs, ys = 0, 0, [], []
    for y, (ra, rb) in enumerate(zip(a, b)):
        if ra == rb:
            continue
        for x in range(w1):
            pa, pb = ra[x * BPP : x * BPP + BPP], rb[x * BPP : x * BPP + BPP]
            if pa != pb:
                count += 1
                biggest = max(biggest, max(abs(i - j) for i, j in zip(pa, pb)))
                xs.append(x)
                ys.append(y)
    if not count:
        return None
    box = f"{min(xs)},{min(ys)},{max(xs) - min(xs) + 1},{max(ys) - min(ys) + 1}"
    return f"{count} pixels, max delta {biggest}, rectangle {box}"


def main(argv):
    if len(argv) != 3:
        print(__doc__)
        return 2
    before, after = Path(argv[1]), Path(argv[2])
    names = sorted({p.name for p in before.glob("*.png")} | {p.name for p in after.glob("*.png")})
    if not names:
        print("no PNG files to compare")
        return 2
    different = 0
    for name in names:
        a, b = before / name, after / name
        if not a.exists() or not b.exists():
            result = f"missing in {'before' if not a.exists() else 'after'}"
        else:
            try:
                result = difference(a, b)
            except Unsupported as reason:
                print(f"{name}: unsupported format: {reason}")
                return 2
        different += result is not None
        print(f"{name}: {result or 'equal'}")
    print(f"{len(names)} files, {len(names) - different} equal, {different} different")
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
