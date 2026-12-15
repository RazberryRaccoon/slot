#!/usr/bin/env python3
"""How Long to Beat times for every game on a slot card -> CARD/Saves/hltb.txt (run on a computer).

    python3 -I hltb.py CARD [--delay 3] [--refresh]

CARD is the card's root (the folder holding Games/). Reads the ROM names in Games/GB, GBC and GBA,
asks HowLongToBeat.com about each one, and writes Saves/hltb.txt the way slot reads it:

    GBA/Advance Wars (USA) (Rev 1)<TAB>main=15.7<TAB>plus=21.2<TAB>all=33.8<TAB>polled=824<TAB>name=Advance Wars

Hours: main = the story, plus = story + extras, all = 100%. polled = how many players logged a time.
The old hltb.txt is kept as hltb.txt.bak. Lines for games no longer on the card are dropped; games
HLTB can't find keep their old line if they had one.

HowLongToBeat has no public API. This asks the search its own website uses, politely: one search every
few seconds (--delay), and every answer cached in setup/.work/hltb/ so a second run only asks about new
games (--refresh asks again). How it works, in case the site changes:
  1. GET  /api/search/site/init?t=<ms>  -> {"token": ...}. The token is short-lived and encodes this
     computer's IP address, so it is never printed or saved.
  2. POST /api/search/site with header x-auth-token and the site's search body, filtered to the system.
     403 = token expired (get a new one), 429 = too many searches (wait a minute).
If the search breaks, open howlongtobeat.com, look in its _next/static/chunks/*.js for '/api/search' to
see the new request, and update search() below.

Matching: the ROM name is tidied ("Legend of Zelda, The - The Minish Cap (USA)" -> "The Legend of Zelda:
The Minish Cap") and matched exactly (also HLTB's alias list and paired releases like "Pokémon Red and
Blue"), else the closest title by letters (ratio >= 0.8). Check every match in
setup/.work/hltb/report.csv. Hand fixes go in setup/.work/hltb/fixes.json, keyed "SYS/rom stem":

    {"GB/dangan": {"search": "Dangan GB"},                  search these words instead
     "GB/Mega Man II (USA)": {"id": 5826},                  this HLTB game id (from its page URL)
     "GBA/Gyakuten Saiban (Japan) (patched)": {"name": "Phoenix Wright: Ace Attorney"},
                                                            the HLTB entry with exactly this name
     "GBC/Some Hack (patched)": {"platform": "Game Boy"},   search another system's entry
     "GBC/Rayman (USA)": {"none": true}}                    no time on purpose
Keys can combine ("search" + "id" etc.).
"""
import csv
import difflib
import http.cookiejar
import json
import re
import sys
import time
import unicodedata
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORK = HERE.parent / ".work" / "hltb"
SITE = "https://howlongtobeat.com"
UA = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36"
PLAT = {"GB": "Game Boy", "GBC": "Game Boy Color", "GBA": "Game Boy Advance"}
ROM_EXT = {".gb", ".gbc", ".gba", ".sgb", ".cgb", ".agb"}

_open = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar())).open
_token = None


def _req(path, body=None, token=None):
    h = {"User-Agent": UA, "Referer": SITE + "/", "Origin": SITE}
    data = None
    if body is not None:
        h["Content-Type"] = "application/json"
        data = json.dumps(body).encode()
    if token:
        h["x-auth-token"] = token
    try:
        with _open(urllib.request.Request(SITE + path, data=data, headers=h), timeout=30) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        return e.code, None


def _new_token():
    global _token
    code, j = _req("/api/search/site/init?t=%d" % (time.time() * 1000))
    if code != 200 or not j or not j.get("token"):
        sys.exit("HowLongToBeat search init failed (HTTP %s): the site may have changed" % code)
    _token = j["token"]


def search(terms, platform):
    body = {"searchType": "games", "searchTerms": terms.split(), "searchPage": 1, "size": 20,
            "searchOptions": {"games": {"userId": 0, "platform": {"mode": "include", "values": [platform] if platform else []},
                                        "sortCategory": "popular", "rangeCategory": "main", "rangeTime": {"min": None, "max": None},
                                        "gameplay": {"perspective": {"mode": "include", "values": []},
                                                     "flow": {"mode": "include", "values": []},
                                                     "genre": {"mode": "include", "values": []}},
                                        "year": "", "modifier": ""},
                              "users": {"sortCategory": "postcount"}, "lists": {"sortCategory": "follows"},
                              "filter": "", "sort": 0, "randomizer": 0},
            "useCache": True}
    for _ in range(4):
        if not _token:
            _new_token()
        code, j = _req("/api/search/site", body, _token)
        if code == 200:
            return j.get("data", [])
        if code == 403:
            _new_token()
        elif code == 429:
            print("  too many searches; waiting 60 s")
            time.sleep(60)
        else:
            sys.exit("HowLongToBeat search failed (HTTP %s)" % code)
    sys.exit("HowLongToBeat kept refusing the search")


ROMAN = {"ii": "2", "iii": "3", "iv": "4", "v": "5", "vi": "6", "vii": "7", "viii": "8", "ix": "9"}


def norm(s):
    s = unicodedata.normalize("NFKD", s).encode("ascii", "ignore").decode().lower()
    s = s.replace("&", " and ").replace("$", "s")
    words = re.sub(r"[^a-z0-9]+", " ", s).split()
    return " ".join(ROMAN.get(w, w) for w in words if w not in ("the", "version"))


def query_terms(title):
    # keep accents and '&': HLTB matches words as written ('Pokemon' can miss where 'Pokémon' hits)
    t = re.sub(r"[:!?$,]", " ", title).replace(" - ", " ")
    return " ".join(t.split())


def pick(title, hits):
    want = norm(title)
    for h in hits:
        if norm(h["game_name"]) == want:
            return h, "exact"
    for h in hits:  # paired releases share an entry: 'Pokémon Red and Blue'
        hn = norm(h["game_name"])
        if " and " in hn:
            left, right = hn.split(" and ", 1)
            if want in (left, left.rsplit(" ", 1)[0] + " " + right):
                return h, "pair"
    for h in hits:
        if any(norm(a) == want for a in re.split(r"[,\n]", h.get("game_alias") or "") if a.strip()):
            return h, "alias"
    best, score = None, 0
    for h in hits:
        r = difflib.SequenceMatcher(None, want, norm(h["game_name"])).ratio()
        if r > score:
            best, score = h, r
    if best and score >= 0.8:
        return best, "close"
    return None, None


def hours(sec):
    return round(sec / 3600, 1) if sec else 0


def tidy(stem):
    """'Legend of Zelda, The - The Minish Cap (USA)' -> 'The Legend of Zelda: The Minish Cap'"""
    t = re.sub(r"\s*[\(\[][^)\]]*[\)\]]", "", stem).strip()
    m = re.match(r"(.*), (The|A|An)\b(.*)$", t)
    if m:
        t = f"{m.group(2)} {m.group(1)}{m.group(3)}"
    t = t.replace(" - ", ": ")
    return t.replace("Pokemon", "Pokémon")


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if not args:
        raise SystemExit(__doc__)
    card = Path(args[0])
    delay = float(sys.argv[sys.argv.index("--delay") + 1]) if "--delay" in sys.argv else 3.0
    refresh = "--refresh" in sys.argv
    if not (card / "Games").is_dir():
        raise SystemExit(f"{card} has no Games folder: give the card's root")
    WORK.mkdir(parents=True, exist_ok=True)
    fixes_path = WORK / "fixes.json"
    fixes = json.loads(fixes_path.read_text(encoding="utf-8")) if fixes_path.exists() else {}
    out = card / "Saves" / "hltb.txt"
    old = {}
    if out.exists():
        for line in out.read_text(encoding="utf-8").splitlines():
            if line and not line.startswith("#"):
                old[line.split("\t", 1)[0]] = line

    lines, rows, asked = {}, [], 0
    for sysd, plat_name in PLAT.items():
        folder = card / "Games" / sysd
        if not folder.is_dir():
            continue
        (WORK / sysd).mkdir(exist_ok=True)
        for f in sorted(folder.iterdir()):
            if f.name.startswith(".") or f.suffix.lower() not in ROM_EXT:
                continue
            key = f"{sysd}/{f.stem}"
            fix = fixes.get(key, {})
            if fix.get("none"):
                rows.append([key, "", "", "none (on purpose)"])
                continue
            title = fix.get("search") or tidy(f.stem)
            plat = fix.get("platform", plat_name)
            cp = WORK / sysd / (re.sub(r'[/\\:*?"<>|]', "_", f.stem) + ".json")
            hits = [] if refresh or not cp.exists() else json.loads(cp.read_text(encoding="utf-8"))

            def ask(terms, p):
                nonlocal asked
                if asked:
                    time.sleep(delay)
                asked += 1
                seen = {x["game_id"] for x in hits}
                hits.extend(x for x in search(terms, p) if x["game_id"] not in seen)
                cp.write_text(json.dumps(hits), encoding="utf-8")

            if not cp.exists() or refresh:
                tries = [(query_terms(title), plat)]
                short = re.split(r":| - ", title)[0]
                if short != title:
                    tries.append((query_terms(short), plat))
                tries.append((query_terms(title), None))
                for terms, p in tries:
                    ask(terms, p)
                    if pick(title, hits)[0]:
                        break
                cp.write_text(json.dumps(hits), encoding="utf-8")
            h, how = pick(title, hits)
            if "id" in fix:
                h = next((x for x in hits if x["game_id"] == fix["id"]), None)
                if not h:
                    ask(query_terms(fix.get("name") or title), None)
                    h = next((x for x in hits if x["game_id"] == fix["id"]), None)
                how = "fixed" if h else None
            elif "name" in fix:
                h = next((x for x in hits if norm(x["game_name"]) == norm(fix["name"])), None)
                if not h:
                    ask(query_terms(fix["name"]), None)
                    h = next((x for x in hits if norm(x["game_name"]) == norm(fix["name"])), None)
                how = "fixed" if h else None
            if h and h.get("comp_main"):
                fields = [f"main={hours(h['comp_main']):g}"]
                if h.get("comp_plus"):
                    fields.append(f"plus={hours(h['comp_plus']):g}")
                if h.get("comp_100"):
                    fields.append(f"all={hours(h['comp_100']):g}")
                if h.get("count_comp"):
                    fields.append(f"polled={h['count_comp']}")
                fields.append(f"name={h['game_name']}")
                lines[key] = f"{key}\t" + "\t".join(fields)
            elif key in old:
                lines[key] = old[key]
                how = (how or "NONE") + " (kept old line)"
            rows.append([key, title, h["game_name"] if h else "", how or "NONE",
                         hours(h["comp_main"]) if h else ""])
            print(f"{how or 'NONE':8} {key} -> {h['game_name'] if h else '-'}")

    if out.exists():
        out.with_name("hltb.txt.bak").write_bytes(out.read_bytes())
    out.parent.mkdir(parents=True, exist_ok=True)
    head = "# How long to beat, from HowLongToBeat.com: hours for the story, story + extras, 100%\n"
    out.write_text(head + "\n".join(sorted(lines.values())) + "\n", encoding="utf-8")
    with open(WORK / "report.csv", "w", newline="", encoding="utf-8") as fh:
        w = csv.writer(fh)
        w.writerow(["game", "searched", "hltb name", "match", "story h"])
        w.writerows(rows)
    print(f"wrote {out}: {len(lines)} games with times ({asked} searches). Check {WORK / 'report.csv'}:")
    print("  'close' matches can be wrong (a sequel, a remake); NONE needs a fix in fixes.json.")


if __name__ == "__main__":
    main()
