#!/usr/bin/env python3
"""Apply a .bps patch, refusing unless every built-in CRC32 matches.

usage: apply_bps.py source.rom patch.bps out.rom
A .bps records the CRC32 of the file it expects, of the result and of itself, so a wrong
source (another revision or region) is caught before anything is written.
"""
import sys
import zlib


def num(p, i):
    data, shift = 0, 1
    while True:
        x = p[i]
        i += 1
        data += (x & 0x7F) * shift
        if x & 0x80:
            return data, i
        shift <<= 7
        data += shift


def apply(src, patch):
    if patch[:4] != b"BPS1":
        raise SystemExit("not a .bps patch")
    s_crc, t_crc, p_crc = (int.from_bytes(patch[-12 + 4 * k : len(patch) - 8 + 4 * k or None], "little") for k in range(3))
    if zlib.crc32(patch[:-4]) != p_crc:
        raise SystemExit("the patch file itself is damaged")
    if zlib.crc32(src) != s_crc:
        raise SystemExit(f"WRONG SOURCE: patch wants CRC32 {s_crc:08X}, this file is {zlib.crc32(src):08X}")
    i = 4
    s_size, i = num(patch, i)
    t_size, i = num(patch, i)
    meta, i = num(patch, i)
    i += meta
    if s_size != len(src):
        raise SystemExit("WRONG SOURCE: size differs")
    out = bytearray(t_size)
    o = s_rel = t_rel = 0
    end = len(patch) - 12
    while i < end:
        d, i = num(patch, i)
        cmd, n = d & 3, (d >> 2) + 1
        if cmd == 0:  # source read
            out[o : o + n] = src[o : o + n]
            o += n
        elif cmd == 1:  # target read
            out[o : o + n] = patch[i : i + n]
            i += n
            o += n
        else:
            off, i = num(patch, i)
            off = (-1 if off & 1 else 1) * (off >> 1)
            if cmd == 2:  # source copy
                s_rel += off
                out[o : o + n] = src[s_rel : s_rel + n]
                s_rel += n
                o += n
            else:  # target copy (may overlap)
                t_rel += off
                for _ in range(n):
                    out[o] = out[t_rel]
                    o += 1
                    t_rel += 1
    if zlib.crc32(out) != t_crc:
        raise SystemExit("result CRC32 mismatch: not written")
    return bytes(out)


def main():
    src, patch, dst = sys.argv[1:4]
    out = apply(open(src, "rb").read(), open(patch, "rb").read())
    open(dst, "wb").write(out)
    print(f"patched OK -> {dst} ({len(out)} bytes)")


if __name__ == "__main__":
    main()
