#!/usr/bin/env python3
"""A green baize wallpaper for slot: a games-table top seen from above, under one lamp.

The felt fills the screen with a soft pool of lamp light where the carts sit. A mahogany rail runs
across the top with a padded cushion at its foot and inlaid pearl diamonds (sights), like a
billiard table's. The bottom stays plain felt: slot's footer covers it.

    python3 make_felt_wallpaper.py OUT_DIR [NAME]   (see the end of this file; needs numpy + Pillow)
"""
import os
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

W, H = 720, 480
SS = 2  # supersample, then downscale for clean edges
RNG = np.random.default_rng(1971)

RAIL_H = 58  # wood, in final pixels
CUSHION_H = 14  # the padded felt bumper below the wood


def smooth_noise(w, h, scale, octaves=4):
    """Value noise: a few octaves of blurred random grids, 0..1."""
    out = np.zeros((h, w))
    amp, total = 1.0, 0.0
    for o in range(octaves):
        gw, gh = max(2, int(w / scale) + 2), max(2, int(h / scale) + 2)
        grid = RNG.random((gh, gw))
        img = Image.fromarray((grid * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC)
        out += amp * np.asarray(img, dtype=float) / 255
        total += amp
        amp *= 0.5
        scale /= 2
    return out / total


def felt(w, h):
    # tournament green by default; FELT_RGB=r,g,b makes another colour of cloth
    base = np.array([float(v) for v in os.environ.get("FELT_RGB", "28,92,58").split(",")])
    # mottling: the cloth never lies perfectly even
    mott = smooth_noise(w, h, 180, 4) - 0.5
    # nap: short fibres brushed one way (slightly off horizontal)
    fib = RNG.normal(0, 1, (h, w))
    fimg = Image.fromarray(((fib * 40) + 128).clip(0, 255).astype(np.uint8))
    fimg = fimg.filter(ImageFilter.GaussianBlur(0.6 * SS))
    k = np.zeros((1, 9 * SS))
    k[0, :] = 1
    nap = np.asarray(fimg, dtype=float)
    # directional smear by averaging shifted copies
    acc = np.zeros_like(nap)
    for d in range(-4 * SS, 4 * SS + 1):
        acc += np.roll(np.roll(nap, d, axis=1), d // 6, axis=0)
    nap = (acc / (8 * SS + 1) - 128) / 40
    grain = RNG.normal(0, 1, (h, w))  # fine speckle
    lum = 1.0 + 0.10 * mott + 0.05 * nap + 0.035 * grain
    # the lamp: a warm pool over the middle of the shelf, falling off to dark corners
    yy, xx = np.mgrid[0:h, 0:w]
    cx, cy = w * 0.5, h * 0.50
    r = np.sqrt(((xx - cx) / (w * 0.62)) ** 2 + ((yy - cy) / (h * 0.70)) ** 2)
    light = 1.18 - 0.62 * np.clip(r, 0, 1.4) ** 1.7
    rgb = base[None, None, :] * (lum * light)[..., None]
    # warmth in the pool, cool in the shadows
    warm = np.clip(1.0 - r, 0, 1)[..., None]
    rgb = rgb * (1 + warm * np.array([0.10, 0.04, -0.06])) + warm * np.array([6, 4, 0])
    return rgb


def stretched_noise(w, h, sx, sy, octaves=3):
    """Noise stretched along x (long grain), 0..1."""
    out = np.zeros((h, w))
    amp, total = 1.0, 0.0
    for _ in range(octaves):
        grid = RNG.random((max(2, int(h / sy) + 2), max(2, int(w / sx) + 2)))
        img = Image.fromarray((grid * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC)
        out += amp * np.asarray(img, dtype=float) / 255
        total += amp
        amp *= 0.5
        sx, sy = sx / 2, sy / 2
    return out / total


def wood(w, h):
    """Mahogany, quarter-sawn: long, nearly straight grain lines running along the rail."""
    yy, xx = np.mgrid[0:h, 0:w].astype(float)
    drift = (stretched_noise(w, h, 420 * SS, 60 * SS) - 0.5) * 18 * SS
    lines = yy + drift + 0.004 * xx
    fine = np.sin(lines * 2 * np.pi / (2.6 * SS))  # tight growth lines
    broad = stretched_noise(w, h, 300 * SS, 9 * SS, 2)  # wider light/dark bands
    ribbon = np.sin(xx / (95 * SS) + broad * 3)  # mahogany's ribbon figure, across the grain
    pores = RNG.normal(0, 1, (h, w))
    acc = np.zeros((h, w))
    for d in range(-12 * SS, 12 * SS + 1, 2):
        acc += np.roll(pores, d, axis=1)
    pores = acc / np.sqrt(12 * SS + 1)
    t = 0.42 + 0.30 * (broad - 0.5) + 0.06 * fine + 0.08 * ribbon + 0.035 * pores
    dark = np.array([40, 15, 10], dtype=float)
    lite = np.array([122, 50, 30], dtype=float)
    return dark + (lite - dark) * np.clip(t, 0, 1)[..., None]


def compose():
    w, h = W * SS, H * SS
    img = felt(w, h)
    rail_h, cush_h = RAIL_H * SS, CUSHION_H * SS
    top = rail_h + cush_h

    # cushion: a felt bumper that rounds over, lit from the lamp below
    yy = np.arange(cush_h)[:, None]
    bump = np.sin(np.pi * (yy + 0.5) / cush_h)  # 0 at both edges, 1 in the middle
    shade = 0.55 + 0.55 * bump + 0.25 * (yy / cush_h)
    img[rail_h:top] = img[rail_h:top] * shade[..., None] * 0.85

    # the cushion casts a short shadow on the bed
    sh = np.arange(26 * SS)[:, None]
    img[top : top + sh.shape[0]] *= (0.55 + 0.45 * (sh / sh.shape[0]) ** 0.7)[..., None]

    # the wooden rail, rounded toward the felt (bevel highlight), polished
    rail = wood(w, rail_h)
    ry = np.arange(rail_h)[:, None] / rail_h
    bevel = 1.0 + 0.30 * np.exp(-((ry - 0.80) / 0.07) ** 2) - 0.45 * np.clip(ry - 0.9, 0, 1) * 10
    sheen = 1.0 + 0.18 * np.exp(-((ry - 0.35) / 0.18) ** 2)
    vign = 0.70 + 0.30 * np.sin(np.pi * np.linspace(0.05, 0.95, w))[None, :] ** 0.5
    rail = rail * (bevel * sheen * vign)[..., None]
    # dark lip between rail and cushion
    rail[-3 * SS :] *= 0.45
    img[:rail_h] = rail

    out = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8))

    # pearl diamonds (sights) inlaid in the rail, evenly spaced like a table's
    from PIL import ImageDraw

    d = ImageDraw.Draw(out)
    cy = int(rail_h * 0.50)
    for i in range(1, 8):
        cx = int(w * i / 8)
        r = 6 * SS
        pts = [(cx, cy - r), (cx + int(r * 0.62), cy), (cx, cy + r), (cx - int(r * 0.62), cy)]
        d.polygon([(x + SS, y + SS) for x, y in pts], fill=(30, 12, 8))  # inset shadow
        d.polygon(pts, fill=(226, 218, 200))
        d.polygon([(cx, cy - r + 2 * SS), (cx + int(r * 0.35), cy), (cx, cy)], fill=(250, 246, 236))

    out = out.resize((W, H), Image.LANCZOS)
    return out


if __name__ == "__main__":
    # make_felt_wallpaper.py OUT_DIR                     -> OUT_DIR/Felt.png + Felt Blur.png (green)
    # FELT_RGB=r,g,b make_felt_wallpaper.py OUT_DIR NAME  -> OUT_DIR/NAME.png in that colour of cloth
    #   (for a collection: OUT_DIR = <card>/Wallpapers/Collections, NAME = the collection's name)
    if len(sys.argv) < 2:
        raise SystemExit("usage: [FELT_RGB=r,g,b] make_felt_wallpaper.py OUT_DIR [NAME]")
    dest = Path(sys.argv[1])
    dest.mkdir(parents=True, exist_ok=True)
    img = compose()
    if len(sys.argv) > 2:
        img.save(dest / f"{sys.argv[2]}.png")
        print("wrote", dest / f"{sys.argv[2]}.png")
    else:
        img.save(dest / "Felt.png")
        img.filter(ImageFilter.GaussianBlur(6)).save(dest / "Felt Blur.png")
        print("wrote", dest / "Felt.png")
