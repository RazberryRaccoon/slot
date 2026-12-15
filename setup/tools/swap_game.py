#!/usr/bin/env python3
"""Replace a game on the slot card with another version and carry its data to the new name.

usage: swap_game.py CARD SYS "old stem" new.rom [--dry-run]

SYS is the shelf folder (GB, GBC, GBA). The new ROM keeps its own file name (its stem is the
new name). Moves to the new name: label, cached label, battery save, save states, guides,
How Long to Beat / game info / play log lines, collections. Drops the art cache line (slot
recomputes it) and the old fingerprint line (slot hashes the new file). The old ROM is
removed from the card; back it up first.
"""
import os
import shutil
import sys
from pathlib import Path


def main():
    args = [a for a in sys.argv[1:] if a != "--dry-run"]
    dry = "--dry-run" in sys.argv
    card, sysd, old, new_rom = Path(args[0]), args[1], args[2], Path(args[3])
    new = new_rom.stem
    games = card / "Games" / sysd
    olds = [p for p in games.iterdir() if p.stem == old and not p.name.startswith("._")]
    if len(olds) != 1:
        raise SystemExit(f"expected one old ROM named {old}, found {olds}")
    target = games / new_rom.name
    if target.exists() and target != olds[0]:
        raise SystemExit(f"{target} already exists")
    done = []
    # copy the new ROM in first, so a missing or unreadable file stops before anything changes
    if not dry:
        shutil.copyfile(new_rom, target)
    done.append(f"copy in Games/{sysd}/{new_rom.name}")

    def act(what, fn):
        done.append(what)
        if not dry:
            fn()

    # files named after the game
    for folder in ("Labels", "Cache/Labels", "Saves", "Guides"):
        d = card / folder / sysd
        if not d.is_dir():
            continue
        for p in d.iterdir():
            if p.stem == old and not p.name.startswith("._"):
                dst = d / (new + p.suffix)
                act(f"rename {p.relative_to(card)} -> {dst.name}", lambda p=p, dst=dst: p.rename(dst))
    states = card / "States" / sysd
    if states.is_dir():
        for core in states.iterdir():
            p = core / old
            if p.is_dir():
                act(f"rename {p.relative_to(card)} -> {new}", lambda p=p, core=core: p.rename(core / new))

    # text lists keyed by SYS/stem (collections use a lowercase system)
    def rewrite(path, fix):
        text = path.read_text(encoding="utf-8")
        lines = text.split("\n")
        out = [fix(l) for l in lines]
        out = [l for l in out if l is not None]
        if out != lines:
            act(f"update {path.relative_to(card)}", lambda: path.write_text("\n".join(out), encoding="utf-8"))

    def keyed(prefix):
        def fix(line):
            head, sep, rest = line.partition("\t")
            if head == f"{prefix}/{old}":
                return f"{prefix}/{new}{sep}{rest}"
            return line
        return fix

    for name in ("hltb.txt", "gameinfo.txt", "play_log.txt"):
        p = card / "Saves" / name
        if p.exists():
            rewrite(p, keyed(sysd))
    hashes = card / "Saves/RetroAchievements/hashes.txt"
    if hashes.exists():
        rewrite(hashes, lambda l: None if l.partition("\t")[0] == f"{sysd}/{old}" else l)
    crc = card / "Cache/art/crc.txt"
    if crc.exists():
        rewrite(crc, lambda l: None if l.partition("\t")[0] == f"Games/{sysd}/{olds[0].name}" else l)
    for p in sorted((card / "Collections").glob("*.txt")):
        if not p.name.startswith("._"):
            rewrite(p, keyed(sysd.lower()))

    # finally the ROM itself
    if olds[0] != target:
        act(f"remove Games/{sysd}/{olds[0].name}", lambda: olds[0].unlink())
    for d in done:
        print(("would " if dry else "") + d)


if __name__ == "__main__":
    main()
