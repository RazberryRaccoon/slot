#!/usr/bin/env python3
"""Full RetroAchievements sweep of the slot card: fingerprint every game file and ask
RetroAchievements (public, no account) which game it is.

usage: python3 -I sweep_ra.py CARD > report.txt

Result per game:
  yes      the exact file RetroAchievements supports (achievements will load)
  NO       known game, but this file is a version RetroAchievements rejects
           (untested / needs a patch / incompatible)
  none     RetroAchievements doesn't know this file (usually: no set exists)
Achievement counts come from slot's cached lists when present.
"""
import hashlib
import json
import sys
import time
import urllib.request
from pathlib import Path

if len(sys.argv) < 2:
    raise SystemExit(__doc__)
card = Path(sys.argv[1])
cache = card / "Saves/RetroAchievements/cache"
URL = "https://retroachievements.org/dorequest.php?r=gameid&m="
rows = []
for shelf in ("GB", "GBC", "GBA"):
    for rom in sorted((card / "Games" / shelf).glob("*")):
        if rom.name.startswith(".") or not rom.is_file():
            continue
        md5 = hashlib.md5(rom.read_bytes()).hexdigest()
        for attempt in range(4):
            try:
                req = urllib.request.Request(URL + md5, headers={"User-Agent": "slot-sweep/1.0"})
                gid = int(json.load(urllib.request.urlopen(req, timeout=20)).get("GameID") or 0)
                break
            except Exception:
                time.sleep(3 + attempt * 5)
        else:
            gid = -1
        time.sleep(0.4)
        count = ""
        f = cache / f"sets_{md5}.json"
        if f.exists():
            d = json.loads(f.read_text(encoding="utf-8"))
            n = sum(len(x.get("Achievements") or []) for x in d.get("Sets") or [])
            count = f"{n} achievements, " if n and gid and gid < 1_000_000_000 else ""
        if gid < 0:
            status = "ERROR"
        elif gid == 0:
            status = "none"
        elif gid >= 1_000_000_000:
            status = "NO"
        else:
            status = "yes"
        kind = {12: "needs a patch", 11: "untested version", 10: "incompatible"}.get(gid // 100_000_000, "")
        rows.append((status, f"{shelf}/{rom.name}", md5, gid, count, kind))
        print(status, shelf, rom.name, file=sys.stderr, flush=True)
order = {"ERROR": 0, "NO": 1, "none": 2, "yes": 3}
for st, game, md5, gid, count, kind in sorted(rows, key=lambda r: (order[r[0]], r[1])):
    extra = kind if st == "NO" else (f"{count}game {gid}" if st == "yes" else "")
    print(f"{st:6} {game}  -  {extra}  [{md5}]")
print({k: sum(1 for r in rows if r[0] == k) for k in order})
