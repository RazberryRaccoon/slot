# How this fork's features work (reference for Claude)

Read this when the person asks *how* something works ("why does it say 12 hours left?", "where
does the percentage come from?", "why is this achievement hidden?"). It covers every feature this
fork adds on top of stock slot: what it shows, where its data lives, how the numbers are worked
out, and which source file to read for the details. Everything else (shelf, emulators, saves,
states, link play, Gamebit, settings) is stock slot: point people to https://slot-cfw.fyi.

Answer in plain words. The person usually doesn't read code. The source paths below are for you.

## 1. Play time tracking
- **What:** time played per game, measured to the second. Paused, in a menu, asleep, loading or
  shutting down doesn't count. A frame longer than a second (a stall or sleep) is thrown away.
- **Where:** `Saves/play_log.txt`, one line per game: `GBA/<rom stem>` then `key=value` fields:
  `seconds` (measured here), `elsewhere` (typed in by hand: time played before, on another device),
  `first`/`last` (Unix times), `sessions`, `months` (`2026-12:42000,...`), and new in this version
  `milestones` (`<achievement id>:<play seconds when reached>,...`, see section 6). Unknown fields
  are kept, so older and newer slot builds can share the file.
- **Shown as:** total = measured + elsewhere. "5h 01m played" in the pause menu, on the cart back,
  the receipt and the Achievements page.
- **Code:** `crates/slot-store/src/play_log.rs`; counting is `App::tick_play` / `flush_play` in
  `crates/slot/src/app.rs` (writes to the card about every minute and when play stops).

## 2. How Long to Beat data
- **What:** Story / Story + Extras / 100% hours and how many players' times they come from.
- **Where:** `Saves/hltb.txt`: `GBA/<stem><TAB>main=15.7<TAB>plus=21.2<TAB>all=33.8<TAB>polled=824<TAB>name=...`.
  Made on a computer by `setup/tools/hltb.py` (guide 4). slot never goes online for it.
- **Code:** `crates/slot-store/src/hltb.rs` (`HltbTable`, `read_hltb`).

## 3. RetroAchievements support
Casual (softcore) only, through rcheevos (vendored in `crates/slot-ra/rcheevos`). Never suggest
hardcore. Wi-Fi is meant to stay off during play.
- **Sign in:** Gamebit's RetroAchievements page; the card keeps only the login token
  (`Saves/RetroAchievements/account.txt`, never print it).
- **Offline first:** with Wi-Fi on at the shelf, slot fingerprints every game
  (`hashes.txt`: `SYS/stem<TAB>md5<TAB>size:mtime`, stamp `-` = pinned by hand) and downloads, per
  fingerprint, the achievement list (`cache/sets_<md5>.json`, includes each achievement's
  `Rarity` = % of players who have it), your unlocks, and every badge picture into
  `badges/<BadgeName>.png` (from media.retroachievements.org, public). In a game, unlocks are
  written to `unlocks.txt` at once (fsynced) and sent to RA next time Wi-Fi is on at the shelf.
- **Keeping Wi-Fi quiet (since 1.16.0.12):** the owner wants Wi-Fi as passive as possible (battery)
  apart from sending unlocks. A game's list + unlocks are only fetched again when
  `cache/sets_<md5>.json` is missing or over a week old (`LIST_FRESH` in `client.rs`; the file's
  modified time is the age). Before, every start with Wi-Fi re-fetched all of them (~260 requests
  for 130 games) and rewrote each to the card, which made the shelf lag for 2-3 minutes after Wi-Fi
  connected (the shelf loads cart faces from the same card). Unlocks earned on ANOTHER device can
  therefore take up to a week to show here; unlocks earned here show at once (`unlocks.txt`).
- **Badge downloads:** a whole library is a lot of pictures (the owner's 171 games have about
  14,000, ~212 MB). Since 1.16.0.11 the device fetches them on 4 threads of their own
  (`badge_worker` in `crates/slot-ra/src/client.rs`), games most recently played first (the
  prefetch order), and whatever game the shelf cursor is on jumps the queue
  (`App::badges_for_browsed` -> `Ra::badges_first`). Badges already on the card are never fetched
  again. Since 1.16.0.12 the UI thread never touches the card for this: `badges_first` only
  leaves a note (the ROM hash) for the badge threads, and does nothing at all when no badge is
  waiting; one badge thread lists `badges/` once into memory (only when there is badge work) and
  every "already there?" check uses that list. In 1.16.0.11 `badges_first` read + parsed the list
  and checked ~14k files one by one while holding the queue lock, so every shelf move stalled. Offline, the queue is dropped; the next start with Wi-Fi on picks up what's missing.
  Before 1.16.0.11 it was one at a time in shelf order, taking hours for a big library.
  **Faster: `setup/tools/ra_badges.py CARD`** downloads every badge from a computer in a few
  minutes (from the lists already in `cache/`, so sign in on the device first), skipping ones
  already there. Offered as an optional step in guide 3.
- **Story milestones:** achievements the set's authors typed `progression` or `win`. slot only uses
  them for the estimate when a set has at least 3. A set that tags none simply has no milestones.
- **Count progress (new):** some achievements count ("collect 50 figurines") and rcheevos reports
  how far along they are, but only while the game runs. Each time the pause menu opens, slot saves
  them to `measured.txt` (`<RA game id><TAB><achievement id>:<percent>,...`) so the shelf, cart back
  and receipt can use them too.
- **RetroAchievements' own play-time stats (new):** `Saves/RetroAchievements/times.txt`, made on a
  computer by `setup/tools/ra_times.py CARD` (needs the person's RA **web API key** in the
  git-ignored `setup/.work/ra_key.txt`; never print it). One line per game:
  `SYS/stem<TAB>game=<id><TAB>players=N<TAB>beat=<h><TAB>beat_n=N<TAB>complete=<h><TAB>complete_n=N<TAB>ach=<id>:<h>,...`
  - `players`: everyone who unlocked at least one achievement in the game.
  - `beat`: median hours to beat (casual), from `beat_n` players.
  - `complete`: median hours to earn every achievement (casual), from `complete_n` players.
  - `ach`: each achievement's median play time at unlock (only those with 5+ players behind them).
  - Source: RA's `API_GetGameProgression` (`MedianTimeToBeat`, `TimesUsedInBeatMedian`,
    `MedianTimeToComplete`, `TimesUsedInCompletionMedian`, per achievement `MedianTimeToUnlock`,
    `TimesUsedInUnlockMedian`; times in seconds). The website itself is behind Cloudflare, so the
    API with a key is the only way. Re-run now and then: the medians drift as people play.
- **Code:** `crates/slot-ra/` (`client.rs` = rc_client wrapper + prefetch + badge download,
  `progress.rs` = progress from the card alone, `store.rs` = card files, `shim.c` = the C side),
  `crates/slot/src/achievements.rs` (hashing, `story_of`).

## 4. The cart back (B on the shelf)
How Long to Beat times, time played, sessions, start date, achievements earned, a one-line note
("15 hrs of story left") and a barcode panel with total play time and **% of the story**. The
percent is `along / story hours` from the shared estimate (section 6), so it matches everything
else. Code: `crates/slot-ui/src/cart_back.rs`, filled by `App::back_info`.

## 5. The printed report (A on a turned cart)
A Game Boy Printer receipt: game info (`Saves/gameinfo.txt`), play time, the **story trail**
(Story / + Extras / 100% flags, a "You" marker at `along` from the shared estimate, the walked
part of the line), milestones and achievements, months. Code: `crates/slot-ui/src/play_report.rs`,
filled by `App::play_report`.

## 6. Putting it all together: the time-left estimate
**One function** makes every number: `slot_store::estimate(hltb, played_secs, story)` in
`crates/slot-store/src/hltb.rs`. The pause-menu line, the Achievements page, the cart back and the
receipt all call it (through `App::story` / `App::estimate`), so they always agree. Its result:
`along` (where you stand on the typical timeline, in hours: the "You" marker and the %) and
`left` (hours to the current goal at your pace), plus which goal (story / extras / 100%).

### Step 1: the finish line (`HltbTable::blend_ra`, at card load)
- Story hours = How Long to Beat's `main` blended with RA's `beat`, each weighted by how many
  players it comes from, capped at 500 (`trust`). HLTB with no `polled` counts as 20 players.
  RA's figures are ignored below 5 players (`RA_MIN_PLAYERS`).
- 100% hours = HLTB `all` blended with RA `complete` the same way. `plus` (extras) is HLTB only,
  kept between story and 100%.
- A game HLTB doesn't know uses RA's times alone. A game with neither has no estimate.

### Step 2: the story position (`achievements::story_of` builds a `Story`)
`Story { reached, total, last_share, next_share, last_played, extras_done }`:
- `reached` / `total`: story milestones earned / in the set (needs 3+; until the `win` one is
  earned, `reached` stops one short of `total`).
- `last_share`: where your furthest milestone usually falls, as a share of the story (0-1). Taken
  from the first of:
  1. RA's median unlock time for it ÷ RA's median time to beat (`times.txt` `ach` and `beat`);
  2. **rarity** stand-in: players drop off steadily through a game, so the share who earned a
     milestone falls about exponentially with how far in it is:
     `share = ln(top / r) / ln(top / end)`, where `top` = the most-earned achievement's rarity
     (≈ the start), `end` = the win achievement's rarity (else the rarest milestone), `r` = this
     one's (`rarity_share`);
  3. none: the estimate then treats milestones as evenly spread (`reached / total`).
  "Furthest" means the earned milestone with the biggest share, not the last in the list.
- `next_share`: the same for the earliest-falling milestone you **haven't** reached. You can't be
  past it.
- `last_played`: your play hours when you reached that furthest milestone, from the play log's
  `milestones=` field. slot only records this from this version on, so milestones earned earlier
  have none (the estimate then uses your current hours, the older behaviour).
- `extras_done`: how much of the rest of the set (non-story achievements) is done, weighted by
  points; locked counting achievements count by their saved progress (`measured.txt`).

### Step 3: while the story isn't done
With `M` = story hours:
- **Your position**: `start = M × last_share` (or `M × reached/total` without shares).
- **Your pace** (your hours per typical hour): `yours = played_at_milestone / start`, clamped to
  0.25-4. It earns trust as you go: weight `w = 0.75 × min(last_share / 0.3, 1)`, and
  `pace = w × yours + (1 − w) × 1`. So the typical time always keeps at least a quarter of the
  say: milestones aren't evenly spaced in every game, and one fast or slow stretch shouldn't
  decide everything.
- **Play since then** moves you on at your pace: `along = start + (played − played_at_milestone) / pace`,
  but never past the next milestone: `along` is kept between `start` and `M × next_share`.
  With no milestone reached yet: `along = played`, kept under the first milestone (or 95%).
- **Time left** = `(M − along) × pace`, never under 3% of `M` while the story isn't done.
- Example: story 20 h; your furthest milestone usually falls at 50% (10 h); you got there at 8 h
  and have played 1 h since. `yours = 0.8`, `w = 0.75`, `pace = 0.85`; `along = 10 + 1/0.85 = 11.2 h`;
  left = `(20 − 11.2) × 0.85 ≈ 7.5 h`.

### Step 4: without milestones
No achievement set (or fewer than 3 milestones): `along = played`, left = story hours − played.
Once played passes the story hours, the goal moves to extras, then 100%.

### Step 5: after the story
When the `win` achievement is earned (or, without milestones, played > story hours) the goal
moves to + Extras, then 100%, whichever is still ahead in hours. For the 100% goal, when
`extras_done` is known: `along = M + (all − M) × extras_done`; your pace over that stretch is
`played / along` (0.25-4), trusted the same way (`w = 0.75 × min(extras_done / 0.3, 1)`);
left = `(all − along) × pace`. Otherwise left = goal hours − played.

### The words
`time_left_text` ("About 15 hours of story left", minutes under 45 min, rounded to 5 h above 10 h)
and `time_left_short` ("15 hrs of story left", "10 hrs left to 100%") wrap the same estimate.

### What can make it wrong (honest limits)
- Medians are other people's: a completionist or a speedrunner will drift from them (your pace
  corrects for this as you reach milestones).
- RA's clock counts time with the game running in RA-enabled emulators, which can include idling.
- Sets differ: some tag milestones well, some barely; rarity is a rough stand-in (unofficial
  sets, recently changed sets, or games people quit early skew it).
- Play time typed in by hand (`elsewhere`) counts as played but has no milestone record.

## 7. Achievements in the pause menu (new)
Menu button in a game → **Achievements** (shown only when the game has an achievement list loaded,
and not during link play).
- **Top:** "N of M achievements", points; the story timeline (Story / + Extras / 100% flags, filled
  once passed, a "You 5h" tag at `along`); "You've played 5h 01m · about 15 hours of story left";
  RA's stats line ("Beaten by 10.9% in 18h 16m · 100% by 0.9% in 27h 37m") when `times.txt` has
  them. Without How Long to Beat data the timeline is replaced by a simple achievement bar.
- **List:** badge (in colour once earned; grey and dimmed until then, like RA's site; a placeholder
  until the badge has been downloaded), name, description (up to 2 lines), "Story" / "Finale" /
  "Missable" tag, % of players who have it, points, and a progress bar under started counting
  achievements.
- **Order:** earned first (newest first), then locked ones, most commonly earned first, so the
  next easy one is near the top.
- **Hidden achievements:** RetroAchievements has no "hidden/secret" flag. slot treats **locked
  story milestones** (progression / win) as hidden because their names can spoil the plot: they
  show as "Hidden story milestone", with the badge nearly black and a "?". **Y** peeks at the one
  under the cursor (Y again hides it); peeks last until you leave the page. Other locked
  achievements are shown in full.
- **Controls:** Up/Down move, Left/Right or L/R jump a page, Y peek, B back to the menu, Menu
  resumes the game.
- **Code:** state and order `crates/slot/src/ach_page.rs`; drawing
  `crates/slot-ui/src/achievements_page.rs` (CPU-drawn picture, redrawn when the cursor moves,
  about 3 ms on a Mac, ~30 ms estimated on the RG SP); menu wiring in `app.rs` (`open_achievements`,
  `ach_page_input`, `QuickRow::Achievements`), upload in `frontend.rs` (`sync_ach_page`).
- **Tests:** `crates/slot/tests/ach_page.rs`, `render_in_game_menu.rs`
  (`the_achievements_page_renders_over_the_game`; set `SCRATCH_PNG_DIR` to get screenshots),
  estimate tests in `hltb.rs`.

## 8. Guide (hints tied to your place in the story; called "What now?" up to 1.16.0.14)
Menu button in a game → **Guide**, right under Resume. Only for games with a guide in slot.
Not shown in link play. Games with a guide, the USA version unless it says otherwise:
- **Zelda (GBA):** The Minish Cap, A Link to the Past, and the Classic NES Series carts of
  The Legend of Zelda (first quest) and Zelda II
- **Zelda (Game Boy Color):** Link's Awakening DX, Oracle of Ages, Oracle of Seasons
- **Metroid:** Fusion, Zero Mission, and the Classic NES Series cart of Metroid
- **Castlevania:** Aria of Sorrow, Circle of the Moon, Harmony of Dissonance
- **RPGs:** Golden Sun and The Lost Age, Mario & Luigi: Superstar Saga, Final Fantasy VI Advance
  (USA or EUR), Mother 1+2 (a guide for each half), Mother 3 (the English fan translations), Sword of Mana
  (one for each story), Kingdom Hearts: Chain of Memories (EUR; Sora's story and Riku's)
- **Action:** Shantae Advance: Risky Revolution, Scurge: Hive, Crystalis (Game Boy Color)
- **Pokemon (GBA):** FireRed and LeafGreen (one guide), Emerald, Ruby and Sapphire (one guide)

How it works:
- **The seal:** every game with a guide wears a gold "Guide Inside" seal on its cart
  (`slot-ui/src/seal.rs`, drawn by code). It goes by the game's code, like the guide itself, and
  comes off when the Guide setting is off. It sits on the label's top left corner of each cart
  shape (GBA, Game Boy, Game Boy Color: `Seal { tex, shell }`, `seal_on(rect, shell)`).
- **Not to be confused with "Guide File"** in the pause menu and shortcuts: that is stock slot's reader
  for a text guide of your own in `Guides/<system>/`, and shows only when there is one.
- **Off switch:** on the shelf, Menu → Settings → Gameplay → **Guide**. Off = no row in
  the pause menu and slot doesn't look at the game's memory for it (next time a game starts).
- **Page:** your goal, what you did last, how far through the story you are, and roughly how long
  until the next milestone (never its name). A = more help, one level at a time: goal →
  "Give me a nudge" → "Just tell me" (what to bring and numbered steps; Up/Down scrolls).
  **Y** on the steps = "Hint is wrong": noted in `Saves/guide_reports.txt` for fixing later.
- **The row turns gold** ("A hint is ready") when you've been on one step for twice its usual time,
  and at least 45 minutes. It never interrupts the game. Looking at a hint turns it off.
- **How it knows where you are:** twice a second it copies a few hundred bytes of the game's
  memory (story flags and items) and compares them with the guide. No internet, and no
  RetroAchievements account needed. Two looks must agree before it believes a change. The current
  step is the first unfinished one after the last finished one; steps marked `loose` may be done
  in any order. So it works with old saves and loaded states too. A loose step can also say when
  you're in it (`here`): in Chain of Memories the guide goes with the world you picked.
- **Adding a game:** a text file in `crates/slot-store/guides/`, added to `FILES` in
  `crates/slot-store/src/walkthrough.rs` (the file format is explained there). Write hints in our own words and
  check them against at least two guides. Guides are for one game code (region).
  Game Boy / Game Boy Color guides are keyed `gbc:<code>` (the 4-letter code at 0x13F of the
  header; `guide_key` / `rom_guide_key` in walkthrough.rs), because codes clash across systems:
  Link's Awakening DX and A Link to the Past are both AZLE. Old carts with no code can't have one.
  Their addresses are as the Game Boy sees them (0xC000-0xDFFF), read through rcheevos with
  Gambatte. The Oracles' addresses come from the oracles-disasm project (treasure, essence, global
  flag bit arrays); Link's Awakening's from the LADX disassembly.
  **Saves that move (Pokemon):** Emerald, FireRed and LeafGreen move their save around in memory
  and keep its address in a pointer. A guide says `pointer sb1 0x5008`, then `bits flag
  sb1+0x0EE0 1` reads past wherever the pointer points just now (`Watch::read` in walkthrough.rs:
  read the pointer, turn its GBA address into an RA one, then read the bytes; a pointer that
  points nowhere reads as nothing, so the guide waits). Reads happen between frames, never
  mid-move. Pointers: FireRed/LeafGreen 0x03005008/0x0300500C, Emerald 0x03005D8C/0x03005D90.
  Ruby and Sapphire don't move theirs (name 0x02024EA4, flags 0x02026954). Flag numbers come from
  the pret decomps (pokefirered, pokeemerald, pokeruby: `include/constants/flags.h`), and RA's
  code notes agree on the addresses.
  Try the memory addresses on the real game too. One trap: some games take an item out of the bag's
  count while it's worn (Harmony of Dissonance does), so check the worn slots as well.
- **Code:** `crates/slot/src/what_now.rs` (following along), `crates/slot-ui/src/what_now_page.rs`
  (drawing), `Cmd::Watch` in `emu.rs`. Tests: `what_now.rs` in `slot` and `slot-store`;
  `WHAT_NOW_SAVE=<8 KB .sav>` shows which step a real save is on.
- **mGBA and fresh starts:** mGBA only tells slot where the game's memory is once it has fully
  started. On a start without a save state, slot used to ask too early. `memory_map` in `emu.rs`
  now makes it finish starting first. The same memory is used for RetroAchievements.

## 9. Menu music and button sounds

Both live in **Settings > Sound**.

**Menu music.** Put `.mp3` or `.wav` files in the card's `Music` folder (no subfolders). *Menu Music*
goes Off / Shuffle / each song by name. Shuffle plays every song once before any repeats, and is the
default: with an empty folder it says "No Songs" and stays silent. Music plays on the shelf and in the
shelf's menus. It fades out when a cart goes in, when the lid shuts and after five minutes without a
button press (to save the battery), and picks up where it left off. A file that won't play is skipped
and named in the log. No Wi-Fi is involved.
Code: `audio/song.rs` decodes one file, `audio/bed.rs` runs the thread (about a second ahead) and mixes
the music under everything else in `Ring::fill`, `App::music_gain` decides when it should be heard.

**Button sounds.** *Button Sounds* goes Off / Classic / Wood / Felt / Kalimba / Bubble / Chip. They are
made by the code in `audio/ui_sounds.rs`, not recordings. No page asks for a sound: `App::apply` looks
at the screen before and after each press (`ui_mark.rs`) and what changed decides the sound: a step, a
letter jump, another shelf, a cart turned, a page opened or closed, a setting changed. A press that does
nothing is silent, and so are a running game's buttons. Both have their own volume (Quiet / Normal /
Loud) on top of the console's.

## 10. Keeping it smooth (and how to find a hiccup)
**Nothing the player does waits for the SD card.** One safe write takes about a third of a second on a
real card (slot makes the card finish before it calls a write done), and the thread that draws also
paces the game, so waiting there freezes the picture *and* the sound. Every regular write goes through
a thread of its own: settings, favorites and the last shelf (`state_writer.rs`), play time
(`play_writer.rs`, once a minute), save states (`StatePush` in `app.rs`; "State saved" shows once it
really is on the card), the closing save (`flush_eject`), achievement unlocks and progress
(`slot-ra/src/store.rs`). Power off, restart and updates call `App::settle_all`, which waits for all of
them. `crates/slot/tests/slow_card.rs` runs slot on a pretend card that takes 400 ms per write and
fails if anything holds a frame up: **add to it when you add something that saves.** (Other tests write
at once, through `WRITE_AT_ONCE`, because they read the file straight after.)

**The closing and opening animations** go on from where they were after a held-up frame instead of
skipping the part that was missed (`MOVING_STEP_S` in `frontend.rs`).

**`Logs/slot.log` names every hiccup:** `slot: stall: 392 ms during play (sleep 2, update 380, game 1,
draw 4, screen 5)`. `update` = slot's own work, `game` = waiting for the emulator, `draw` = making the
picture, `screen` = handing it to the panel. At the end of each game: `slot: audio: N dropped, M
starved` (48,000 samples are one second).

**Battery.** `slot: battery: gauge 97%, Full, 4.18 V` is logged whenever the reading changes. The
percentage comes from the charger chip's own gauge, which can stop a few percent short; when the chip
says it has finished charging, slot shows 100%. With the lid shut slot draws nothing until it powers
off. The start of the log says how the processor picks its speed (`cpu ... at ... offers ...`).

## Card files at a glance (this fork's)
| File | Made by | Holds |
|---|---|---|
| `Saves/play_log.txt` | slot | play time, sessions, months, milestone play times |
| `Saves/hltb.txt` | `hltb.py` | How Long to Beat hours |
| `Saves/gameinfo.txt` | by hand / guide 5 | developer, publisher, release, genre |
| `Saves/RetroAchievements/account.txt` | slot | login token (secret) |
| `Saves/RetroAchievements/hashes.txt` | slot | fingerprints |
| `Saves/RetroAchievements/cache/` | slot | achievement lists (with rarity), your unlocks |
| `Saves/RetroAchievements/unlocks.txt` | slot | unlocks earned here, sent or waiting |
| `Saves/RetroAchievements/badges/` | slot | badge pictures |
| `Saves/RetroAchievements/measured.txt` | slot | counting achievements' progress |
| `Saves/RetroAchievements/times.txt` | `ra_times.py` | RA's median times per game and achievement |
| `Saves/guide_steps.txt` | slot | Guide: your current step in each game and when it began |
| `Saves/guide_reports.txt` | slot | Guide: hints you marked as wrong |
