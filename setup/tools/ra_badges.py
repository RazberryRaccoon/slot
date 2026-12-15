#!/usr/bin/env python3
"""Download every achievement badge picture onto the card, from a computer.

    python3 -I setup/tools/ra_badges.py CARD

slot fetches badges itself when Wi-Fi is on at the shelf, but one at a time, so the first time
it takes a long while. This does the same job in a few minutes. It reads the achievement lists
slot has already saved on the card (Saves/RetroAchievements/cache/sets_*.json: sign in to
RetroAchievements on the device with Wi-Fi on first, so they exist), and saves each badge as
Saves/RetroAchievements/badges/<BadgeName>.png, exactly where slot looks. Badges already there
are skipped, so it's safe to run again (say, after adding games). No account or key needed: the
pictures are public. The pictures are RetroAchievements' art: never commit them anywhere.
"""
import json
import os
import sys
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

BADGE_URL = "https://media.retroachievements.org/Badge/{}.png"
WORKERS = 6
AGENT = "slot-setup/1.0"


def safe(name):
    # the same file name slot uses (store.rs badge_path)
    return "".join(c for c in name if c.isascii() and (c.isalnum() or c in "_-"))


def wanted(ra_dir):
    names = set()
    for f in sorted((ra_dir / "cache").glob("sets_*.json")):
        try:
            v = json.loads(f.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        for s in v.get("Sets") or []:
            for a in s.get("Achievements") or []:
                n = a.get("BadgeName") or ""
                if safe(n):
                    names.add(n)
    return names


def fetch(name, out):
    req = urllib.request.Request(BADGE_URL.format(name), headers={"User-Agent": AGENT})
    for attempt in range(3):
        try:
            body = urllib.request.urlopen(req, timeout=30).read()
        except urllib.error.HTTPError as e:
            if e.code == 404:
                return "missing"
            time.sleep(1 + attempt)
            continue
        except (urllib.error.URLError, TimeoutError, OSError):
            time.sleep(1 + attempt)
            continue
        if not body.startswith(b"\x89PNG"):
            return "missing"
        path = out / f"{safe(name)}.png"
        tmp = path.with_suffix(".tmp")
        tmp.write_bytes(body)
        os.replace(tmp, path)
        return "ok"
    return "failed"


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    ra_dir = Path(sys.argv[1]) / "Saves" / "RetroAchievements"
    if not (ra_dir / "cache").is_dir():
        sys.exit(f"no {ra_dir / 'cache'}: sign in to RetroAchievements on the device first "
                 "(Wi-Fi on, at the shelf), so slot saves each game's achievement list")
    out = ra_dir / "badges"
    out.mkdir(exist_ok=True)
    for tmp in out.glob("*.tmp"):
        tmp.unlink()
    names = wanted(ra_dir)
    todo = sorted(n for n in names if not (out / f"{safe(n)}.png").exists())
    print(f"{len(names)} badges in {len(list((ra_dir / 'cache').glob('sets_*.json')))} "
          f"achievement lists; {len(names) - len(todo)} already on the card, {len(todo)} to get")
    counts = {"ok": 0, "missing": 0, "failed": 0}
    with ThreadPoolExecutor(WORKERS) as pool:
        for i, result in enumerate(pool.map(lambda n: fetch(n, out), todo), 1):
            counts[result] += 1
            if i % 250 == 0 or i == len(todo):
                print(f"  {i}/{len(todo)}: {counts['ok']} saved, {counts['missing']} not on "
                      f"RetroAchievements, {counts['failed']} failed", flush=True)
    if counts["failed"]:
        print("some downloads failed (network?): run it again to retry just those")


if __name__ == "__main__":
    main()
