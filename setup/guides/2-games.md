# 2. Games: where they go and how to check them

## Layout and names
- `Games/GB/`, `Games/GBC/`, `Games/GBA/`: unzipped `.gb`, `.gbc`, `.gba` files, no subfolders.
  slot doesn't read `.zip` or `.7z`.
- No-Intro names work best, e.g. `Legend of Zelda, The - The Minish Cap (USA).gba`. Labels, How Long
  to Beat matching and RetroAchievements all go smoothly with them. Pick one name and keep it: every
  per-game file (label, save, states, collections, hltb/gameinfo/play log lines) uses the name
  without its extension.
- A Game Boy game that also plays in colour ("GB Compatible") goes where the person expects to find
  it. Most people put `.gbc` files in GBC and `.gb` files in GB.
- Never fetch games or point to where to get them. The person supplies their own files.

## Adding a game
```
python3 -I setup/tools/add_game.py CARD path/to/Game.gba GBA --md5 <expected md5> --collection "Name"
```
`--md5` is optional but worth it. Take the hash from RetroAchievements' list of supported files for
that game (step 3). A different version is then refused before anything is copied.

## Replacing a game with another version (keeps everything)
```
python3 -I setup/tools/swap_game.py CARD GBA "Old Name (USA)" "/path/New Name (USA) (Rev 1).gba" --dry-run
```
Read the dry run with the person, then run it without `--dry-run`. It copies the new file first, then
renames the label, cached label, save, states and guides, and updates `hltb.txt`, `gameinfo.txt`,
`play_log.txt` and every collection. It drops the old RetroAchievements fingerprint line and removes
the old ROM. **Back up the old ROM and `Saves/` first.** Battery saves usually carry across revisions
of the same game; check in the game afterwards.

## After any change to games
For a card that's already set up, follow "Just adding a few games" in `setup/CLAUDE.md`: every
step for the new games only, nothing re-run for the whole card.
