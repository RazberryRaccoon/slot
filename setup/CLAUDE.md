# Setting up an RG SP with this slot fork: start here

You are helping someone set up an Anbernic RG SP (a clamshell handheld for Game Boy, Game Boy Color and
Game Boy Advance) with **this fork of slot** (github.com/RazberryRaccoon/slot, branch `will`). The
fork adds play time, How Long to Beat times, RetroAchievements (casual), a Game Boy Printer play report,
collections, a Start Shelf setting and its own updates. Everything in `setup/` was written by an
earlier Claude that set up the original owner's card. Follow it so the new card ends up the same way.

## How everything works
`setup/HOW_IT_WORKS.md` explains every feature this fork adds: play time, How Long to Beat,
RetroAchievements (badges, rarity, count progress, RetroAchievements' own play-time stats), the
cart back, the printed report, **the time-left estimate step by step** (with the formulas and a
worked example) and the pause menu's Achievements page. Read it before answering "how does X
work" or "why does it say Y", and keep it up to date when you change any of these.

## How to work with the person
- Assume they don't read code. Explain each step plainly. Give them exact things to try on the device,
  and say what you checked on the computer and what only the device can show.
- Do one guide at a time, in the order below. Check in after each step.
- Ask before anything hard to undo: formatting or overwriting the card, replacing a game file, and
  above all touching saves (`Saves/`, `States/`). Back up `Saves/` and `States/` to the computer first.
- When stuck, say what you need from them (a file, a photo of the screen, a setting) instead of guessing.

## Rules
- Never point to ROM or BIOS download sites, and never download games. The person supplies their own
  games. You may check files they already have (fingerprints, patches).
- RetroAchievements: casual mode only. The card stores a login token, never the password. Never print
  or save the token (`Saves/RetroAchievements/account.txt`) or the person's password.
- HowLongToBeat: the search token encodes the computer's IP address. Never print or save it.
- RetroAchievements web API key (for `ra_times.py`): the person pastes it into `setup/.work/ra_key.txt`
  themselves. Never print, log or commit it, and never copy it to the card.
- Keep the person's game list, play log and saves out of git. The working folder `setup/.work/` is
  git-ignored. Put anything about their library there or on their card.
- Copying to the card from a Mac: use `cp -X`, then run `dot_clean -m <folder>` so no `._` files land
  on it. Eject before pulling the card. macOS has no `timeout` command.
- Slot reads the card when it starts. Edit card files on a computer (or with slot closed), then
  put the card back and turn the device on.

## The guides (in order)
| Step | Guide | What it does |
|---|---|---|
| 1 | `guides/1-install.md` | BaseOS + slot + this fork's System folder; updates over Wi-Fi |
| 2 | `guides/2-games.md` | Where games go, naming, checking, adding and swapping games |
| 3 | `guides/3-retroachievements.md` | Sign in, check every game is the version RA expects, fix the ones that aren't |
| 4 | `guides/4-how-long-to-beat.md` | `Saves/hltb.txt`: story / extras / 100% hours per game |
| 5 | `guides/5-game-info.md` | `Saves/gameinfo.txt`: developer, publisher, release date, genre for the play report |
| 6 | `guides/6-collections.md` | Suggest collections tailored to their library, write them, give each a felt wallpaper |
| 7 | `guides/7-labels-and-wallpapers.md` | Cart labels (incl. making one that doesn't exist), wallpapers |
| 8 | `guides/8-play-time-and-saves.md` | Bring saves and earlier play time over from another emulator or device |

## Tools (`setup/tools/`, Python 3; run with `python3 -I`)
| Script | Use |
|---|---|
| `hltb.py CARD` | How Long to Beat times -> `CARD/Saves/hltb.txt` (network: howlongtobeat.com) |
| `ra_times.py CARD` | RetroAchievements' play-time stats -> `CARD/Saves/RetroAchievements/times.txt` (needs the person's web API key in `setup/.work/ra_key.txt`; see guide 4) |
| `ra_badges.py CARD` | Every achievement badge -> `CARD/Saves/RetroAchievements/badges/` (optional, guide 3; network, no account) |
| `sweep_ra.py CARD` | Fingerprint every game, ask RetroAchievements which game/version it is (network, no account) |
| `check_ra.py CARD` | From slot's own cache on the card: did each game's achievement list load? (no network) |
| `apply_bps.py src patch out` | Apply a `.bps` patch, refusing a wrong source file (CRC-checked) |
| `swap_game.py CARD SYS "old stem" new.rom [--dry-run]` | Replace a game with another version and carry its label, save, states, collections etc. to the new name |
| `add_game.py CARD FILE SHELF [--md5 H] [--collection NAME]` | Copy a game on, checking its fingerprint |
| `make_collections.py list CARD` / `write CARD plan.json` | List games as collection lines / write collections + order |
| `make_felt_wallpaper.py OUT [NAME]` | Felt wallpapers (`FELT_RGB=r,g,b` for a colour; needs numpy + Pillow) |

`CARD` is the card's root folder (the one holding `Games/`), e.g. `/Volumes/BASEOS` on a Mac.

## Where things live on the card
```
Games/GB  Games/GBC  Games/GBA        the games (unzipped .gb .gbc .gba)
Labels/GB  Labels/GBC  Labels/GBA     cart labels, <rom name>.png
Saves/<SYS>/<rom name>.sav            battery saves
States/<SYS>/<emulator>/<rom name>/   save states
Saves/hltb.txt  Saves/gameinfo.txt  Saves/play_log.txt
Saves/RetroAchievements/              account.txt (token), hashes.txt, cache/, unlocks.txt,
                                      badges/ (icons), times.txt, measured.txt
Collections/<name>.txt  Collections/order.txt
Music/*.mp3  Music/*.wav               menu music (optional)
Wallpapers/  Wallpapers/Collections/<collection name>.png
Guides/<SYS>/<rom name>.pdf           game guides/manuals (optional)
System/                               slot itself (this fork)
```
Every per-game file is keyed by the ROM's file name without its extension ("rom stem"). Rename a
ROM and you must rename its label, save, states and lines too: `swap_game.py` does this.
