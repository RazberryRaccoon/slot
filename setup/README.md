# RG SP setup kit

Guides and helper scripts for setting up an Anbernic RG SP with this fork of slot: play time, How Long
to Beat times, RetroAchievements, collections and the rest, the way the fork's owner has theirs.

## If you're the one setting up a device
1. Download this repository (green **Code** button > **Download ZIP**, then unzip it), or clone it.
2. Open Claude Code in the `setup` folder (or tell Claude where it is) and say something like:
   *"Set up my RG SP the way this folder describes. My SD card is plugged in."*
3. Claude reads `setup/CLAUDE.md` and works through the guides with you one step at a time. It
   will ask before it touches your saves or replaces any files.

You bring your own games. This kit doesn't include any and won't download any.

## What's here
- `CLAUDE.md`: the starting point for Claude (rules, order, card layout).
- `HOW_IT_WORKS.md`: how every feature works, including exactly how the time-left estimate is worked out.
- `guides/`: one guide per step, written for Claude but readable by people.
- `tools/`: small Python 3 scripts the guides use (Python comes with macOS and most Linux; on Windows
  install it from python.org). The wallpaper script also needs `pip install numpy pillow`.
