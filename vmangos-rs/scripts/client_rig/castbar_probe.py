"""Cheap visual cast-bar gate for RigPilot (JEF-264).

Proves the stock 1.12.1 cast bar fills OVER TIME from locally decoded
frame bursts — never screenshot-steering: the rig loop still drives off
the addon colour strip, and these pixels only assert post-hoc.

Only the standard library is used (zlib + struct): neither the
fixture venv nor the host has PIL/numpy/ImageMagick, and the probe
must run wherever the gates run.

Geometry is pinned to the rig's fixed 1024x768 display. The stock
CastingBarFrame renders bottom-center; on build 5875 under llvmpipe
it spans roughly x 432-592, y 663-690 (measured in
`.rig-runs/pilot-20261207-043556/01-fireball-after.png`, where the
bar sits full after PASS — the JEF-259 stuck-bar shot).
"""

from __future__ import annotations

import struct
import zlib

# Cast-bar window on the 1024x768 rig display: (x, y, w, h).
# This is the fill band only (y 704-714, x 420-612), measured on
# the stuck-bar shot: full bar reads amber at x 422-608 over
# rows 705-712. The "Fireball" label above the band (y 688-696)
# is deliberately excluded. A static yellow "!" chrome pair can
# sit inside the band's middle columns on some screens
# (~0.07 floor in the barless 03-world.png), so the negative
# control tolerates constant chrome but not a stuck full bar
# (~0.62 in the same rect).
CASTBAR_RECT = (420, 704, 192, 10)

# Pre-registered verdict margins (documented before the first run;
# calibrated only for the predicate/rect, on pre-existing
# stuck-bar vs barless screenshots, never on burst data).
NEGATIVE_CONTROL_MAX = 0.15  # pre-click frame: chrome at most
TERMINAL_FILL_MIN = 0.40  # last frame: bar substantially full
FILL_RISE_MIN = 0.30  # last-minus-first: fill rose over time
DIP_TOLERANCE = 0.05  # allowed per-frame dip (text shimmer)
MIN_FRAMES = 4


def _paeth(a: int, b: int, c: int) -> int:
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    if pb <= pc:
        return b
    return c


def read_png_rgb(path: str) -> tuple[int, int, list[bytes]]:
    """Decode a non-interlaced 8-bit PNG to raw RGB rows.

    Returns (width, height, rows) with one bytes object per row of
    width*3 RGB bytes. Supports color types 2 (RGB) and 6 (RGBA);
    anything else raises ValueError (fail loudly, never silently
    misread a screenshot).
    """
    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path}: not a PNG")
    pos, width, height, bitd, ctype, interlace = 8, 0, 0, 0, 0, 0
    raw = b""
    while pos < len(data):
        (length,) = struct.unpack(">I", data[pos : pos + 4])
        ctype4 = data[pos + 4 : pos + 8]
        chunk = data[pos + 8 : pos + 8 + length]
        if ctype4 == b"IHDR":
            width, height, bitd, ctype, _comp, _filt, interlace = struct.unpack(">IIBBBBB", chunk)
        elif ctype4 == b"IDAT":
            raw += chunk
        elif ctype4 == b"IEND":
            break
        pos += 12 + length
    if bitd != 8 or ctype not in (2, 6) or interlace != 0:
        raise ValueError(f"{path}: unsupported PNG (bitd={bitd} ctype={ctype} interlace={interlace})")
    channels = 3 if ctype == 2 else 4
    stride = width * channels
    pixels = zlib.decompress(raw)
    rows: list[bytes] = []
    prev = bytearray(stride)
    off = 0
    for _ in range(height):
        f = pixels[off]
        off += 1
        cur = bytearray(pixels[off : off + stride])
        off += stride
        if f == 1:
            for i in range(channels, stride):
                cur[i] = (cur[i] + cur[i - channels]) & 0xFF
        elif f == 2:
            for i in range(stride):
                cur[i] = (cur[i] + prev[i]) & 0xFF
        elif f == 3:
            for i in range(stride):
                a = cur[i - channels] if i >= channels else 0
                cur[i] = (cur[i] + ((a + prev[i]) >> 1)) & 0xFF
        elif f == 4:
            for i in range(stride):
                a = cur[i - channels] if i >= channels else 0
                b = prev[i]
                c = prev[i - channels] if i >= channels else 0
                cur[i] = (cur[i] + _paeth(a, b, c)) & 0xFF
        elif f != 0:
            raise ValueError(f"{path}: unknown filter {f}")
        prev = cur
        if channels == 4:
            rgb = bytearray(width * 3)
            for i in range(width):
                rgb[i * 3 : i * 3 + 3] = cur[i * 4 : i * 4 + 3]
            rows.append(bytes(rgb))
        else:
            rows.append(bytes(cur))
    return width, height, rows


def is_bar_gold(r: int, g: int, b: int) -> bool:
    """Cast-bar fill predicate (amber, not bright gold).

    The 5875 fill band measures r 84-199, g 57-138, b 0-34
    (stuck-bar shot, rows 705-712); the barless world shot's
    steel-blue background (29,72,89) and grey borders stay out
    via the blue ceiling and the red/green floors.
    """
    return r >= 75 and g >= 50 and b <= 40 and (r - b) >= 50 and (g - b) >= 25


def fill_fraction(path: str, rect: tuple[int, int, int, int] = CASTBAR_RECT) -> float:
    """Fraction of rect pixels matching the cast-bar gold fill."""
    width, height, rows = read_png_rgb(path)
    x, y, w, h = rect
    x1, y1 = min(x + w, width), min(y + h, height)
    gold = total = 0
    for yy in range(max(y, 0), max(y1, 0)):
        row = rows[yy]
        for xx in range(max(x, 0), x1):
            o = xx * 3
            if is_bar_gold(row[o], row[o + 1], row[o + 2]):
                gold += 1
            total += 1
    return gold / total if total else 0.0


def fill_over_time(fractions: list[float]) -> tuple[bool, str]:
    """Pre-registered verdict: bar fill must RISE across the burst.

    Not a single-frame check: the first (pre-click) frame is the
    negative control, the last frame must read substantially
    full, and the series must not dip beyond tolerance (a real
    fill only grows; the stuck-bar client never hides it
    mid-cast, JEF-259).
    """
    if len(fractions) < MIN_FRAMES:
        return False, f"only {len(fractions)} frames, need >={MIN_FRAMES}"
    first, last = fractions[0], fractions[-1]
    if first > NEGATIVE_CONTROL_MAX:
        return False, f"negative control failed: first={first:.3f} > {NEGATIVE_CONTROL_MAX}"
    if last < TERMINAL_FILL_MIN:
        return False, f"terminal fill too low: last={last:.3f} < {TERMINAL_FILL_MIN}"
    if last - first < FILL_RISE_MIN:
        return False, f"no rise over time: last-first={last - first:.3f} < {FILL_RISE_MIN}"
    for prev, cur in zip(fractions, fractions[1:]):
        if cur < prev - DIP_TOLERANCE:
            return False, f"fill dipped {prev:.3f}->{cur:.3f} beyond tolerance"
    return True, f"fill rose {first:.3f}->{last:.3f} over {len(fractions)} frames"


def analyze_burst(paths: list[str]) -> dict:
    """Decode every burst frame; return fractions plus verdict."""
    fractions = [fill_fraction(p) for p in paths]
    ok, detail = fill_over_time(fractions)
    return {"fractions": fractions, "ok": ok, "detail": detail}
