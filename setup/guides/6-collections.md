# 6. Collections tailored to the person's library

Collections are extra shelves (Mario, Zelda, Pick Up and Play...) that sit next to slot's GB / GBC /
GBA / Favorites / Recents shelves. A game can be in several. On the device they're also editable
from the menu. Upstream's notes: `site/docs/guide/collections.md`.

## The files
- `Collections/<name>.txt`: one game per line, the shelf folder **in lower case**, a slash, the ROM
  name without extension:
  ```
  gb/Legend of Zelda, The - Link's Awakening (USA, Europe) (Rev 2)
  gba/Legend of Zelda, The - The Minish Cap (USA)
  ```
  The order of lines is the order on the shelf.
- `Collections/order.txt`: collection names, one per line, in the order they appear.
- `Wallpapers/Collections/<name>.png`: that collection's own wallpaper (shown whatever the Wallpaper
  setting is).

## Suggest collections (do this with the person; never write them unasked)
1. List the library: `python3 -I setup/tools/make_collections.py list CARD`. Also read `Saves/hltb.txt`
   and `Saves/gameinfo.txt` if they exist (lengths, genres, years).
2. Draft a proposal in this order. Each collection needs **3 or more games** (fewer feels empty),
   and 8-15 collections in all is about right:
   - **Series, across all three systems.** Any franchise with 3+ games. Order each one by release,
     so the series reads like a history: Game Boy, then Colour, then Advance.
     The owner's: Mario, Pokémon, Zelda, Kirby, Donkey Kong, Wario, Mega Man, Castlevania,
     Final Fantasy, Harvest Moon.
     - Spin-offs belong with their series: Mario sports, Mario Picross, Dr. Mario,
       Pokémon Pinball, Pokémon Puzzle.
     - Close relatives can share a collection when each alone is too small: "Fire Emblem & Advance
       Wars" (both Intelligent Systems strategy).
     - A game can sit in two series where it truly belongs, e.g. Mario vs. Donkey Kong in both.
   - **One "how you play" collection.** The owner's favourite is **Pick Up and Play**: games you
     can enjoy in five minutes with nothing to remember. That means puzzle games (Tetris, Dr. Mario,
     Picross, Kirby's Star Stacker), pinball, WarioWare, Game & Watch Gallery, and arcade-style
     homebrew. HLTB main times under ~3 hours help find candidates, but short isn't enough: a
     3-hour story game isn't pick-up-and-play.
   - **Optional, only if the library suits and the person plays that way:** "Long RPGs" (HLTB
     main 30+ h), "Short & Sweet" (a whole game in an evening), "Hidden Gems", "Translations"
     (fan-translated Japanese games), "Homebrew". Skip anything about link-cable multiplayer:
     the RG SP plays alone.
   - Don't repeat a whole system shelf, and don't make Favorites again: slot already has them.
3. Show it as a short list: name, number of games and the game titles (titles, not file names).
   Ask what to add, drop or rename. Then save the agreed plan as `setup/.work/collections.json`:
   ```json
   {"Mario": ["gb/Super Mario Land (World) (Rev 1)", "gba/Super Mario Advance (USA, Europe)"],
    "Pick Up and Play": ["gb/Tetris (World) (Rev 1)"]}
   ```
   (key order = shelf order).
4. Write it:
   ```
   python3 -I setup/tools/make_collections.py write CARD setup/.work/collections.json
   ```
   It checks every line against the card first and writes nothing if a game is missing. Collections
   already on the card are kept as `.bak` when replaced. Collections not in the plan are left alone.
   Names can't contain `/ \ : * ? " < > |`. Write "Pokemon", not "Pokémon", if the person
   might type it.

## A felt wallpaper per collection (optional, the owner's look)
The owner's shelves sit on a billiard-table felt with a mahogany rail. Each collection gets its own
cloth colour, picked from the series' signature colour:
```
FELT_RGB=150,28,30 python3 -I setup/tools/make_felt_wallpaper.py CARD/Wallpapers/Collections Mario
```
The owner's exact colours (these `FELT_RGB` values reproduce their wallpapers; the cloth comes out
brighter than the number because of the lamp light):

| Collection | FELT_RGB | | Collection | FELT_RGB |
|---|---|---|---|---|
| Mario | 150,28,30 | | Mega Man | 26,86,170 |
| Pokemon | 180,140,24 | | Castlevania | 90,14,28 |
| Zelda | 66,104,28 | | Final Fantasy | 70,120,150 |
| Kirby | 190,88,132 | | Fire Emblem & Advance Wars | 24,36,80 |
| Donkey Kong | 120,78,38 | | Harvest Moon | 180,86,26 |
| Wario | 86,40,120 | | Pick Up and Play | 50,140,104 |

For a new series, pick its signature colour and scale it down by about a fifth.
Show the person the PNGs before copying them over. Without arguments past the folder, the script
writes the plain green `Felt.png` and `Felt Blur.png` for the main shelves (pick them under Settings >
Shelf > Wallpaper).
