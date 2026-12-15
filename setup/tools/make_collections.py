#!/usr/bin/env python3
"""List a slot card's games, and write collections from a plan.

    python3 -I make_collections.py list CARD              every game as a collection line (sys/rom stem)
    python3 -I make_collections.py write CARD plan.json   write the plan's collections to CARD/Collections/

plan.json (order = the order the collections appear in slot):

    {"Zelda": ["gb/Legend of Zelda, The - Link's Awakening (USA, Europe) (Rev 2)", "gba/..."],
     "Pick Up and Play": ["gb/Tetris (World) (Rev 1)", ...]}

A collection file is Collections/<name>.txt with one game per line: the shelf folder in lower case,
a slash, the ROM file name without its extension. Collections/order.txt lists the names in order.
Every line is checked against the card first: nothing is written if any game isn't there. A
collection that already exists is replaced (its old file is kept as <name>.txt.bak); collections
not in the plan are left alone and stay in order.txt after the plan's ones.
"""
import json
import sys
from pathlib import Path

SHELVES = ("GB", "GBC", "GBA", "GBAV")


def games(card):
    out = []
    for shelf in SHELVES:
        d = card / "Games" / shelf
        if d.is_dir():
            out += [f"{shelf.lower()}/{p.stem}" for p in sorted(d.iterdir())
                    if p.is_file() and not p.name.startswith(".")]
    return out


def main():
    if len(sys.argv) < 3 or sys.argv[1] not in ("list", "write"):
        raise SystemExit(__doc__)
    card = Path(sys.argv[2])
    have = games(card)
    if sys.argv[1] == "list":
        print("\n".join(have))
        return
    plan = json.loads(Path(sys.argv[3]).read_text(encoding="utf-8"))
    missing = [(n, g) for n, gs in plan.items() for g in gs if g not in have]
    if missing:
        for n, g in missing:
            print(f"not on the card: {n}: {g}")
        raise SystemExit("nothing written")
    cdir = card / "Collections"
    cdir.mkdir(exist_ok=True)
    for name, gs in plan.items():
        if any(c in name for c in '/\\:*?"<>|'):
            raise SystemExit(f"collection names can't contain / \\ : * ? \" < > |: {name}")
        f = cdir / f"{name}.txt"
        if f.exists():
            f.with_name(f.name + ".bak").write_bytes(f.read_bytes())
        f.write_text("\n".join(dict.fromkeys(gs)) + "\n", encoding="utf-8")
        print(f"{name}: {len(gs)} games")
    order = cdir / "order.txt"
    old = [l.strip() for l in order.read_text(encoding="utf-8").splitlines()] if order.exists() else []
    names = list(plan) + [n for n in old if n and n not in plan]
    order.write_text("\n".join(names) + "\n", encoding="utf-8")
    print("order:", ", ".join(names))


if __name__ == "__main__":
    main()
