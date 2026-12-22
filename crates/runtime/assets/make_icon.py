#!/usr/bin/env python3
"""Draw icon.ico and icon.png: an ice crystal, made for this project (no part
of the game's art is used).

    python3 -I make_icon.py

Each size is drawn on its own so it stays readable at 16 px. Needs Pillow.
"""
import io
import math
import os
import struct

from PIL import Image, ImageDraw

SIZES = [16, 24, 32, 48, 64, 128]
SS = 8  # supersampling


def draw(n):
    big = n * SS
    im = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    c = big / 2

    def ring(r):
        return [(c + r * big * math.sin(math.radians(60 * i)), c - r * big * math.cos(math.radians(60 * i))) for i in range(6)]

    d.polygon(ring(0.5), fill=(10, 24, 48, 255))
    outer, inner = ring(0.455), ring(0.25)
    # facets, lit from the upper left
    shades = [(118, 196, 240), (62, 140, 208), (32, 92, 164), (42, 108, 180), (104, 186, 236), (188, 232, 252)]
    for i in range(6):
        j = (i + 1) % 6
        d.polygon([outer[i], outer[j], inner[j], inner[i]], fill=shades[i] + (255,))
    d.polygon(inner, fill=(150, 216, 248, 255))
    # snowflake on the table facet
    w = max(int(0.035 * big), SS)
    white = (255, 255, 255, 255)
    for i in range(6):
        a = math.radians(60 * i)
        tip = (c + 0.2 * big * math.sin(a), c - 0.2 * big * math.cos(a))
        d.line([(c, c), tip], fill=white, width=w)
        if n >= 32:
            m = (c + 0.12 * big * math.sin(a), c - 0.12 * big * math.cos(a))
            for s in (-45, 45):
                b = a + math.radians(s)
                d.line([m, (m[0] + 0.07 * big * math.sin(b), m[1] - 0.07 * big * math.cos(b))], fill=white, width=max(w * 2 // 3, SS))
    return im.resize((n, n), Image.LANCZOS)


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    pngs = []
    for n in SIZES:
        b = io.BytesIO()
        draw(n).save(b, "PNG")
        pngs.append(b.getvalue())
    head = struct.pack("<HHH", 0, 1, len(SIZES))
    at = 6 + 16 * len(SIZES)
    for n, p in zip(SIZES, pngs):
        head += struct.pack("<BBBBHHII", n, n, 0, 0, 1, 32, len(p), at)
        at += len(p)
    with open(os.path.join(here, "icon.ico"), "wb") as f:
        f.write(head + b"".join(pngs))
    with open(os.path.join(here, "icon.png"), "wb") as f:
        f.write(pngs[-1])


main()
