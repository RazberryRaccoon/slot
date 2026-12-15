#!/usr/bin/env python3
"""RetroAchievements' casual play-time stats for every game on the card -> Saves/RetroAchievements/times.txt

usage: python3 -I ra_times.py CARD   (CARD = the card's root, e.g. /Volumes/BASEOS)

Slot blends these medians ("beat the game", "completed") into How Long to Beat's hours for its
time-left estimate, uses each story milestone's typical unlock time to place you on the story
(and to judge your pace), and shows the stats on the in-game Achievements page. Slot never fetches them
itself: the RetroAchievements web API needs a web API key, which stays on the computer.

The key: the person copies it from retroachievements.org > Settings > Keys ("Web API Key") and
puts it in setup/.work/ra_key.txt (git-ignored) or the RA_API_KEY environment variable. Never print,
log or commit it, and never put it on the card.

Game ids come from slot's own cache (cache/sets_<fingerprint>.json), so turn Wi-Fi on at the
shelf once first so slot has fetched every game's list. Answers are cached for 7 days in
setup/.work/ra_times/. One request a second.
"""
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORK = HERE.parent / ".work"
CACHE = WORK / "ra_times"
API = "https://retroachievements.org/API/API_GetGameProgression.php"
UA = "slot-setup/1.0"
DAYS = 7
MIN_PLAYERS = 5  # fewer players than this: a median that says little


def key():
    k = os.environ.get("RA_API_KEY", "").strip()
    f = WORK / "ra_key.txt"
    if not k and f.exists():
        k = f.read_text(encoding="utf-8").strip()
    if not k:
        raise SystemExit("No web API key: put it in setup/.work/ra_key.txt (see the top of this file).")
    return k


def progression(game, k):
    f = CACHE / f"{game}.json"
    if f.exists() and time.time() - f.stat().st_mtime < DAYS * 86400:
        return json.loads(f.read_text(encoding="utf-8"))
    url = API + "?" + urllib.parse.urlencode({"i": game, "y": k})
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            d = json.loads(r.read())
    except urllib.error.HTTPError as e:
        # never show the URL: it holds the key
        raise SystemExit(f"RetroAchievements said HTTP {e.code} for game {game}"
                         + (" (check the web API key)" if e.code in (401, 403) else ""))
    time.sleep(1.0)
    CACHE.mkdir(parents=True, exist_ok=True)
    f.write_text(json.dumps(d), encoding="utf-8")
    return d


def hours(sec):
    return f"{sec / 3600:.2f}" if sec and sec > 0 else ""


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    card = Path(sys.argv[1])
    ra = card / "Saves/RetroAchievements"
    hashes = ra / "hashes.txt"
    if not hashes.exists():
        raise SystemExit("No hashes.txt yet: start a game or two in slot with Wi-Fi on first.")
    games = {}
    for line in hashes.read_text(encoding="utf-8").splitlines():
        parts = line.split("\t")
        if len(parts) < 2 or "/" not in parts[0]:
            continue
        f = ra / "cache" / f"sets_{parts[1]}.json"
        if not f.exists():
            continue
        gid = int(json.loads(f.read_text(encoding="utf-8")).get("GameId") or 0)
        if 0 < gid < 1_000_000_000:  # bigger ids = a version RetroAchievements doesn't support
            games[parts[0]] = gid
    k = key()
    lines = ["# RetroAchievements casual play-time medians (hours), made by setup/tools/ra_times.py"]
    for name, gid in sorted(games.items()):
        d = progression(gid, k)
        fields = [name, f"game={gid}", f"players={int(d.get('NumDistinctPlayers') or 0)}"]
        beat = hours(d.get("MedianTimeToBeat"))
        if beat:
            fields += [f"beat={beat}", f"beat_n={int(d.get('TimesUsedInBeatMedian') or 0)}"]
        done = hours(d.get("MedianTimeToComplete"))
        if done:
            fields += [f"complete={done}", f"complete_n={int(d.get('TimesUsedInCompletionMedian') or 0)}"]
        # each achievement's typical play time at unlock (only those enough players back)
        achs = d.get("Achievements") or []
        if isinstance(achs, dict):
            achs = list(achs.values())
        marks = []
        for a in achs:
            sec = a.get("MedianTimeToUnlock") or 0
            n = int(a.get("TimesUsedInUnlockMedian") or 0)
            if sec > 0 and n >= MIN_PLAYERS:
                marks.append(f"{int(a['ID'])}:{sec / 3600:.2f}")
        if marks:
            fields.append("ach=" + ",".join(marks))
        lines.append("\t".join(fields))
        print(f"{name}: beat {beat or '-'} h, completed {done or '-'} h")
    out = ra / "times.txt"
    if out.exists():
        out.with_suffix(".txt.bak").write_bytes(out.read_bytes())
    out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {len(lines) - 1} games to {out}")


if __name__ == "__main__":
    main()
