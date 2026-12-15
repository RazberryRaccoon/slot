#!/usr/bin/env python3
"""Copy a new game onto a slot card, checking its fingerprint (md5) before and after.

    python3 -I add_game.py CARD FILE SHELF [--md5 HASH] [--collection NAME]

SHELF is GB, GBC or GBA. With --md5 (the hash RetroAchievements or a ROM database lists for the
right version), a different file is refused before anything is copied. With --collection, the game
is added to the end of Collections/NAME.txt. FILE itself is left where it is.
"""
import hashlib
import shutil
import sys
from pathlib import Path


def md5(p):
    return hashlib.md5(p.read_bytes()).hexdigest()


def opt(name):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else None


args = [a for i, a in enumerate(sys.argv[1:], 1) if not a.startswith("--") and not sys.argv[i - 1].startswith("--")]
if len(args) < 3:
    raise SystemExit(__doc__)
card, src, shelf = Path(args[0]), Path(args[1]), args[2].upper()
want, coll = (opt("--md5") or "").lower(), opt("--collection")
got = md5(src)
if want and got != want:
    raise SystemExit(f"WRONG FILE: fingerprint {got}, expected {want}. Nothing copied.")
if src.suffix.lower() in (".zip", ".7z"):
    raise SystemExit("unzip it first: slot doesn't read .zip or .7z")
dst = card / "Games" / shelf / src.name
if dst.exists():
    raise SystemExit(f"{dst} is already there")
dst.parent.mkdir(parents=True, exist_ok=True)
shutil.copyfile(src, dst)
if md5(dst) != got:
    dst.unlink()
    raise SystemExit("the copy on the card doesn't match the original; removed it, try again")
print(f"on the card: Games/{shelf}/{src.name}  (md5 {got})")
if coll:
    cf = card / "Collections" / f"{coll}.txt"
    lines = cf.read_text(encoding="utf-8").splitlines() if cf.exists() else []
    key = f"{shelf.lower()}/{src.stem}"
    if key not in lines:
        cf.parent.mkdir(exist_ok=True)
        cf.write_text("\n".join(lines + [key]) + "\n", encoding="utf-8")
        print(f"added to collection {coll}")
