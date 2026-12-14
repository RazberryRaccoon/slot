#!/usr/bin/env python3
"""Synthesize slot's achievement chimes as 48 kHz mono s16le PCM.

unlock.pcm: two soft bell notes rising a fifth (an ordinary achievement).
fanfare.pcm: three notes up a major triad, the last one held (a story milestone, beaten, mastered).
Bell = a few inharmonic partials with their own decays, a short attack so nothing clicks.
"""
import sys
from pathlib import Path

import numpy as np

HZ = 48_000
OUT = Path(__file__).resolve().parent.parent / "crates/slot/assets"

# (ratio, level, decay seconds): a glassy, music-box-like bell
PARTIALS = [(1.0, 1.0, 0.9), (2.0, 0.42, 0.45), (3.01, 0.16, 0.25), (4.17, 0.07, 0.14)]


def bell(freq, length, ring=1.0):
    t = np.arange(int(length * HZ)) / HZ
    out = np.zeros_like(t)
    for ratio, level, decay in PARTIALS:
        out += level * np.sin(2 * np.pi * freq * ratio * t) * np.exp(-t / (decay * ring))
    attack = np.minimum(1.0, t / 0.004)
    return out * attack


def place(notes, length):
    buf = np.zeros(int(length * HZ))
    for at, freq, ring, gain in notes:
        n = bell(freq, length - at, ring) * gain
        i = int(at * HZ)
        buf[i : i + len(n)] += n
    return buf


def write(name, buf, peak=0.42):
    buf = buf / np.max(np.abs(buf)) * peak
    fade = int(0.03 * HZ)
    buf[-fade:] *= np.linspace(1, 0, fade)
    (OUT / name).write_bytes((buf * 32767).astype("<i2").tobytes())
    print(f"{name}: {len(buf) / HZ:.2f} s")


def main():
    E6, B6 = 1318.5, 1975.5
    write("unlock.pcm", place([(0.0, E6, 0.7, 0.8), (0.11, B6, 1.0, 1.0)], 1.1))
    C6, E6_, G6, C7 = 1046.5, 1318.5, 1568.0, 2093.0
    write(
        "fanfare.pcm",
        place([(0.0, C6, 0.6, 0.7), (0.1, E6_, 0.6, 0.8), (0.2, G6, 0.7, 0.9), (0.32, C7, 1.5, 1.0)], 1.8),
    )


if __name__ == "__main__":
    sys.exit(main())
