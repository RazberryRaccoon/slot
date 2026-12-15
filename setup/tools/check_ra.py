#!/usr/bin/env python3
"""Report, from the slot card, whether each game's achievement list has loaded.

usage: python3 -I check_ra.py CARD   (CARD = the card's root, e.g. /Volumes/BASEOS)

Reads Saves/RetroAchievements/hashes.txt (game -> fingerprint, filled in by slot) and the
cached lists slot downloads while online on the shelf (cache/sets_<fingerprint>.json).
"""
import json
import sys
from pathlib import Path

if len(sys.argv) < 2:
    raise SystemExit(__doc__)
card = Path(sys.argv[1])
ra = card / "Saves/RetroAchievements"
import hashlib

known = {}
for line in (ra / "hashes.txt").read_text(encoding="utf-8").splitlines():
    parts = line.split("\t")
    if len(parts) >= 2:
        known[parts[0]] = (parts[1], parts[2] if len(parts) > 2 else "")
rows = []
for shelf in ("GB", "GBC", "GBA"):
    for rom in sorted((card / "Games" / shelf).glob("*")):
        if rom.name.startswith(".") or not rom.is_file():
            continue
        game = f"{shelf}/{rom.stem}"
        md5, stamp = known.get(game, (None, ""))
        if md5 == "-":
            md5 = None  # pinned by hand: check the real file
        st = rom.stat()
        if stamp != "-" and (md5 is None or stamp != f"{st.st_size}:{int(st.st_mtime)}"):
            md5 = hashlib.md5(rom.read_bytes()).hexdigest()  # changed since slot last looked
        f = ra / "cache" / f"sets_{md5}.json"
        if not f.exists():
            rows.append(("not yet", game, "slot hasn't fetched its list yet (turn Wi-Fi on at the shelf)"))
            continue
        d = json.loads(f.read_text(encoding="utf-8"))
        gid = int(d.get("GameId") or 0)
        count = sum(len(x.get("Achievements") or []) for x in d.get("Sets") or [])
        if gid == 0 or count == 0:
            rows.append(("none", game, "no achievement set"))
        elif gid >= 1_000_000_000:
            rows.append(("NO", game, f"{d.get('Title')} (wrong version for RetroAchievements)"))
        else:
            rows.append(("yes", game, f"{d.get('Title')}: {count} achievements"))
order = {"NO": 0, "not yet": 1, "yes": 2, "none": 3}
for status, game, note in sorted(rows, key=lambda r: (order[r[0]], r[1])):
    print(f"{status:8} {game}  -  {note}")
print({k: sum(1 for r in rows if r[0] == k) for k in order})
