# 4. How Long to Beat times

slot shows how long a game takes to finish on the cart's back (B flips it) and on the play report:
story, story + extras, and 100%, with how far the person has got. slot never goes online for this.
It reads `Saves/hltb.txt`, which you make on a computer from HowLongToBeat.com.

## Make the file
```
python3 -I setup/tools/hltb.py CARD
```
- It reads the ROM names in `Games/GB|GBC|GBA`, tidies each into a title
  (`Legend of Zelda, The - The Minish Cap (USA)` -> `The Legend of Zelda: The Minish Cap`) and asks
  HowLongToBeat's own site search, filtered to the system. If a search finds nothing it retries with the
  title before the subtitle, then with no system filter.
- One search every 3 seconds (`--delay`). About 10 minutes for 175 games. Answers are cached in
  `setup/.work/hltb/`, so later runs only ask about new games. `--refresh` asks again for everything.
- It writes `CARD/Saves/hltb.txt` (the old one is kept as `hltb.txt.bak`):
  ```
  GBA/Advance Wars (USA) (Rev 1)<TAB>main=15.7<TAB>plus=21.2<TAB>all=33.8<TAB>polled=824<TAB>name=Advance Wars
  ```
  Hours with one decimal. `polled` = how many players' times the numbers come from.
- **The HLTB token encodes the computer's IP address. Never print or save it.** The script doesn't.

## Check the matches
Open `setup/.work/hltb/report.csv` and go through it with the person:
- `exact`, `alias`, `pair`: right (`pair` = one entry for paired releases, e.g. "Pokémon Red and
  Blue" covers both).
- `close`: matched by similar letters. Usually right, but check: it can pick a sequel, a remake,
  or the console version of a handheld game.
- `NONE`: not found. Needs a fix, or the game really has no entry (homebrew, some hacks).

## Hand fixes: `setup/.work/hltb/fixes.json`
Keyed by `SYS/rom stem`. Then run `hltb.py` again (cached answers are reused):
```json
{
  "GB/dangan": {"search": "Dangan GB"},
  "GB/Mega Man II (USA)": {"id": 5826},
  "GBA/Gyakuten Saiban (Japan) (Rev 1) (patched)": {"name": "Phoenix Wright: Ace Attorney"},
  "GBC/Super Mario Land 2 - 6 Golden Coins (USA, Europe) (Rev 2) (patched)": {"platform": "Game Boy"},
  "GBC/Rayman (USA) (En,Fr,De,Es,It,Nl)": {"none": true}
}
```
- `search`: words to search instead (for odd file names like homebrew short names).
- `id`: the HLTB game id, the number in the game page's URL (howlongtobeat.com/game/5826).
  Use it when the game shares its name with another version. Example: the Game Boy Mega Man II is
  not the NES one.
- `name`: the entry whose title is exactly this. Use it for translations: a fan-translated Japanese
  game uses its official English release's entry (Gyakuten Saiban -> Phoenix Wright).
- `platform`: search another system's entry. Example: a colourised Game Boy hack plays the same as
  the Game Boy original.
- `none`: no time on purpose (HLTB folds some handheld versions into the console game). Tell the
  person which games end up with no time. They may not care.

## After adding games
Run `hltb.py` again. It only searches the new names, and drops lines for games no longer on the card.

## RetroAchievements' own times (optional, makes the estimate much better)
RetroAchievements tracks how long its players take: the typical (median) time to beat each game and
to earn every achievement, and the typical play time at which players unlock each achievement.
`setup/tools/ra_times.py CARD` fetches these into `Saves/RetroAchievements/times.txt`. Slot then:
- blends the beat / 100% times into How Long to Beat's, weighed by how many players each comes
  from (a game How Long to Beat doesn't know gets RetroAchievements' times alone);
- places you on the story from your furthest story milestone's typical unlock time, and judges your
  pace from how long you took to get there.

It needs the person's **RetroAchievements web API key** (retroachievements.org > Settings > Keys).
Ask them to paste it into `setup/.work/ra_key.txt` themselves (git-ignored). Never print, log or
commit it, and never put it on the card. Run it after slot has fetched every game's achievement
list (Wi-Fi on at the shelf once), and again now and then: the numbers drift as more people play.

Without it, slot still works: it uses How Long to Beat's hours, and places story milestones by how
rare each is (fewer players have the later ones).

## How the estimate works (so you can explain it)
One calculation feeds the in-game menu line, the Achievements page, the printed report and the
back of the cart, so they always agree:
1. **Finish line:** How Long to Beat's story hours, blended with RetroAchievements' median time to
   beat (each weighed by its player count, up to 500).
2. **Where you are:** your furthest story milestone's typical spot (its median unlock time over the
   median beat time; else from its rarity; else its place in the list). You can't be past the next
   milestone you haven't reached.
3. **Your pace:** your play time when you reached that milestone (slot notes it in
   `Saves/play_log.txt` as `milestones=`) over the typical time there. It earns trust as you go,
   up to three quarters; the typical time always keeps a quarter of the say.
4. **Time left** = the story still ahead, at your pace.
5. **After the story:** the goal moves to the extras, then 100%. For 100%, the other achievements
   say how far along you are (by points; counting achievements such as "collect 50" count by how
   far along they are, as last seen when the pause menu was opened).
