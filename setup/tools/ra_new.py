#!/usr/bin/env python3
"""RetroAchievements times + badges for games just added, before slot has ever seen them.

    python3 -I setup/tools/ra_new.py CARD "GBA/Tekken Advance (USA)=2169" ["SYS/rom stem=GAMEID" ...]

ra_times.py and ra_badges.py find games through slot's own cache on the card, which only exists
once a game has been started on the device with Wi-Fi on. For new games, give their
RetroAchievements game ids (the number in retroachievements.org/game/<id>, or from sweep_ra.py)
and this does both jobs for just those games:
  - adds (or replaces) their lines in Saves/RetroAchievements/times.txt, leaving every other line alone;
  - saves their achievement badges into Saves/RetroAchievements/badges/ (skips ones already there).
A game whose set has no achievements yet is skipped. Needs the web API key in setup/.work/ra_key.txt
(never print it). Achievement badges are RetroAchievements' art: never commit them.
"""
import json
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ra_badges  # noqa: E402
import ra_times  # noqa: E402


def extended(gid, key):
    q = urllib.parse.urlencode({"i": gid, "y": key})
    req = urllib.request.Request(f"https://retroachievements.org/API/API_GetGameExtended.php?{q}",
                                 headers={"User-Agent": ra_times.UA})
    return json.load(urllib.request.urlopen(req, timeout=30))


def times_line(name, gid, d):
    f = [name, f"game={gid}", f"players={int(d.get('NumDistinctPlayers') or 0)}"]
    beat = ra_times.hours(d.get("MedianTimeToBeat"))
    if beat:
        f += [f"beat={beat}", f"beat_n={int(d.get('TimesUsedInBeatMedian') or 0)}"]
    done = ra_times.hours(d.get("MedianTimeToComplete"))
    if done:
        f += [f"complete={done}", f"complete_n={int(d.get('TimesUsedInCompletionMedian') or 0)}"]
    achs = d.get("Achievements") or []
    if isinstance(achs, dict):
        achs = list(achs.values())
    marks = [f"{int(a['ID'])}:{a['MedianTimeToUnlock'] / 3600:.2f}" for a in achs
             if (a.get("MedianTimeToUnlock") or 0) > 0
             and int(a.get("TimesUsedInUnlockMedian") or 0) >= ra_times.MIN_PLAYERS]
    if marks:
        f.append("ach=" + ",".join(marks))
    return "\t".join(f)


def main():
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    ra = Path(sys.argv[1]) / "Saves/RetroAchievements"
    games = {}
    for arg in sys.argv[2:]:
        name, _, gid = arg.rpartition("=")
        if "/" not in name or not gid.isdigit():
            raise SystemExit(f"expected SYS/rom stem=GAMEID, got {arg!r}")
        games[name] = int(gid)
    key = ra_times.key()
    badges = ra / "badges"
    badges.mkdir(parents=True, exist_ok=True)
    new = {}
    for name, gid in games.items():
        ext = extended(gid, key)
        time.sleep(1)
        achs = list((ext.get("Achievements") or {}).values())
        if not achs:
            print(f"{name}: no achievements yet, skipped")
            continue
        new[name] = times_line(name, gid, ra_times.progression(gid, key))
        got = {}
        for a in achs:
            b = a.get("BadgeName") or ""
            if not ra_badges.safe(b) or (badges / f"{ra_badges.safe(b)}.png").exists():
                continue
            r = ra_badges.fetch(b, badges)
            got[r] = got.get(r, 0) + 1
            time.sleep(0.2)
        print(f"{name}: {len(achs)} achievements, badges fetched {got or 'none needed'}")
    if not new:
        return
    out = ra / "times.txt"
    old = out.read_text(encoding="utf-8").splitlines() if out.exists() else [
        "# RetroAchievements casual play-time medians (hours), made by setup/tools/ra_times.py"]
    if out.exists():
        out.with_suffix(".txt.bak").write_bytes(out.read_bytes())
    kept = [line for line in old if line.split("\t")[0] not in new]
    out.write_text("\n".join(kept + list(new.values())) + "\n", encoding="utf-8")
    print(f"times.txt: {len(new)} games added or updated")


if __name__ == "__main__":
    main()
