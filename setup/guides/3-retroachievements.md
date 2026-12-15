# 3. RetroAchievements: sign in and make sure every game is the version RA expects

RetroAchievements (RA) recognises a game by the md5 fingerprint of the exact file. A different
revision, region, a "Virtual Console" or reprint dump, or a hack has a different fingerprint. Then
achievements don't load, or RA says it's an unsupported version. This guide checks every game and
fixes the ones that don't match. The fork runs **casual mode only**: don't offer hardcore.

## Sign in (with the device and a phone or computer)
1. Join Wi-Fi on the device: Settings > System > Wi-Fi.
2. Open the menu on the shelf and pick Network > Gamebit. The device prints a receipt with a QR code
   and a PIN. Scan the code, or open slot.local (or the IP shown) on a phone or computer on the same
   network and enter the PIN. Gamebit is upstream's web page for the card: `site/docs/guide/gamebit.md`.
3. In Gamebit, open the **RetroAchievements** page and sign in with the RA username and password.
   The person needs a free account at retroachievements.org. The password goes straight to RA. The
   card keeps only the login token it gets back (`Saves/RetroAchievements/account.txt`). Never
   print that token. Press B on the device to close Gamebit.
4. Stay on the shelf for a minute with Wi-Fi on. slot fingerprints every game
   (`Saves/RetroAchievements/hashes.txt`) and downloads each game's achievement list into
   `Saves/RetroAchievements/cache/`. From then on games load achievements with Wi-Fi off. When a
   game with a set starts, a quiet notice says "Achievements on: X of Y earned".

## Check every game (on the computer)
Two scripts. Run both with the card in the computer.

**`sweep_ra.py CARD > setup/.work/ra_sweep.txt`** fingerprints every file and asks RA's public
lookup (no account) which game it is. It takes a few minutes (it waits between requests). Each line
is one of:
- `yes`: the exact file RA supports. Achievements will load.
- `NO`: RA knows the game, but not this version (the line says why: untested version, needs a patch,
  incompatible). **Fix these.**
- `none`: RA doesn't know this file. Usually there's no set at all: homebrew, many hacks,
  some obscure games. Search the title on retroachievements.org to be sure. If a set exists for
  another version, treat it like `NO`.

**`check_ra.py CARD`** reads only what slot cached on the card. Use it after the device has synced:
- `yes`: the list loaded.
- `not yet`: slot hasn't fetched it. Turn Wi-Fi on at the shelf for a minute.
- `none`: no set.
- `NO`: wrong version.

## Fixing a `NO` or a mismatched version
1. On retroachievements.org, open the game, then **Supported Game Files** (the "hashes" page). It
   lists every md5 RA accepts, often with the No-Intro file name and sometimes a patch link.
2. Compare it with the person's file:
   ```
   md5 "path/to/file.gba"        (macOS)   |   md5sum file.gba   (Linux)
   ```
3. Ways to fix, best first:
   - **The person has the right version elsewhere** (another revision or region in their own
     collection). Check its md5 matches the hashes page. Then swap it in with `swap_game.py`
     (see `2-games.md`). Its label, save, states and collections come along.
   - **RA lists a patch** (`.bps`, usually to turn a dump into the supported one). Apply it with
     the checked patcher:
     ```
     python3 -I setup/tools/apply_bps.py original.gba patch.bps "Fixed Name.gba"
     ```
     It refuses a wrong source file (CRC32 check), so a bad patch can't produce a broken ROM.
     Check the result's md5 against the hashes page, then `swap_game.py` it in.
   - **A translation or fan patch the person wants to keep** (e.g. a Japanese game in English):
     RA tracks the original. If the patch doesn't move the game's code, pin the *original*
     file's md5 in `Saves/RetroAchievements/hashes.txt`. The line is:
     ```
     GBA/Gyakuten Saiban (Japan) (patched)<TAB><md5 of the original Japanese file><TAB>-
     ```
     The stamp `-` (instead of `size:mtime`) tells slot to keep that hash and never re-read the
     file. The game then earns the original's achievements. Test it on the device: if achievements
     don't pop when they should, the patch changed too much. Remove the line.
4. Back up any file before replacing it, and keep a dated list of what was replaced.
5. Re-run `sweep_ra.py`, then `check_ra.py` after a sync on the device. The goal is 0 `NO`. On the
   owner's card: 171 games load achievements, 4 have no set, 0 are the wrong version.

## Good to know
- Unlocks are written to the card the moment they happen (`unlocks.txt`). The `0|1` column records
  whether the server has each one, so a flat battery loses nothing.
- Save states don't change achievements in casual mode.
- The play report (Game Boy Printer receipt) lists the achievements earned and still locked.

## Optional: download every achievement badge now
The pause menu's Achievements page shows each achievement's badge. The device downloads them
itself with Wi-Fi on at the shelf (the game under the cursor first), but a big library has
thousands, so the first time takes a while. To have them all at once, with the card in the
computer (after signing in on the device, so the achievement lists are on the card):

    python3 -I setup/tools/ra_badges.py CARD

It takes a few minutes and some room on the card (about 15 KB a badge: ~200 MB for 170 games).
No account or key needed. Run it again after adding games; it skips badges already there. The
badges are RetroAchievements' art: keep them on the card, never commit or share them.

## Afterwards: play-time stats and the Achievements page
- Run `setup/tools/ra_times.py CARD` (guide 4) to give slot RetroAchievements' own play-time stats.
  The time-left estimate and the pause menu's Achievements page use them.
- In a game: menu button → **Achievements** lists every achievement with its badge (downloaded with
  Wi-Fi on at the shelf), what it asks, and how many players have it. Locked story milestones are
  hidden (RetroAchievements has no hidden flag of its own; slot hides them so they can't spoil the
  plot). Y peeks. Details: `setup/HOW_IT_WORKS.md`.
