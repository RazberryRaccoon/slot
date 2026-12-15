# 1. Install slot and this fork

Upstream's own guide is `site/docs/installing.md` in this repo (also at slot-cfw.fyi). It covers
BaseOS, one or two SD cards, and where things go. This fork only changes the `System/` folder.

## Steps
1. **BaseOS:** download the latest BaseOS release (github.com/pvaibhav/BaseOS) and write its `.img`
   to the SD card (Raspberry Pi Imager, balenaEtcher or Rufus). Put the card in the slot labelled
   `SD1` and turn the device on. It expands the storage, then says no frontend was found. Turn it off.
2. **Upstream slot:** download the latest *upstream* release (github.com/slot-cfw/slot/releases/latest),
   unzip it, and copy everything onto the card's root. This creates the folder layout (`Games/`,
   `Labels/`, `Saves/` and so on).
3. **This fork:** download the newest release from github.com/RazberryRaccoon/slot/releases/latest
   (`slot-v<version>-h700.zip`). It holds only `slot-v<version>/System/`.
   - Rename the card's `System` folder to `System-official`. That keeps a way back: rename it
     back to undo.
   - Copy the zip's `System` folder onto the card's root.
4. **Games:** see `2-games.md`. Games must be unzipped.
5. Put the card back in `SD1` and turn the device on. Settings should show the version with a fourth
   number (e.g. 1.16.0.8). That number means the fork is running.

## Wi-Fi and updates
- Join Wi-Fi in Settings > System > Wi-Fi. Wi-Fi is only needed for updates, RetroAchievements syncing
  (on the shelf) and Cart Studio label printing.
- Settings > System > Check for Updates installs new releases of **this fork**. It reads
  `releases/latest/download/versions.json` from RazberryRaccoon/slot. Fork versions are upstream's
  version plus a fourth number.
- The owner keeps Wi-Fi off while a game is running. Achievements earned offline are saved on the
  card at once and sync from the shelf later. Don't suggest syncing during play.

## Fork settings worth showing the person
- Settings > Shelf > **Start Shelf**: which shelf opens at power-on. The choices are Last Used,
  Recents, Favorites, GBA, GBC and GB.
- B on a cart flips it to show the back: play time and How Long to Beat.
- The Game Boy Printer receipt is the play report. It shows the playtime timeline, achievements
  and game details.
