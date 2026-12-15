# 8. Bringing saves and earlier play time over

## Battery saves from another emulator or device
slot reads `Saves/<SYS>/<rom stem>.sav`. The name must match the ROM file's name exactly.

**Back up both sides first** (the other device's saves folder and the card's `Saves/` and `States/`).
Ask before overwriting any save on the card.

1. Find the saves. RetroArch-based emulators write `<rom name>.srm`; most standalone emulators
   write `.sav`.
2. Rename `.srm` to `.sav`, and rename the file to match the ROM's name on the card if it differs.
3. **GBA saves: trim to the game's real save size.** Some emulators pad every GBA save to 128 KB.
   mGBA (slot's GBA emulator) uses the cartridge's real size: 512 bytes or 8 KB (EEPROM), 32 KB
   (SRAM), 64 KB or 128 KB (flash). A padded save can fail to load. Find the real size from a fresh
   save made by slot for that game, or from the game's save type, and cut the file to that length.
   Keep the untrimmed copy.
4. Copy into `Saves/GB|GBC|GBA/` (`cp -X`, then `dot_clean -m` on a Mac).
5. On the device: load each game and check the save is there. Also check the in-game clock for
   games that have one (Pokémon Gold/Silver/Crystal, Harvest Moon GBC and the like).

Save states don't carry over between emulators (or even versions). Only battery saves move.
Going the other way (slot to another device) is the same in reverse.

## Play time from before
`Saves/play_log.txt` holds what slot has measured. Time played elsewhere goes in a separate
`elsewhere=` field (in seconds), so the measured time stays honest. The report shows it as
"Before slot":
```
GBA/Golden Sun (USA, Europe)<TAB>seconds=45600<TAB>elsewhere=7200<TAB>first=...<TAB>last=...<TAB>sessions=12<TAB>months=2026-12:42000
```
- Ask the person roughly how long they played each game before, then add or edit only the
  `elsewhere=` field. Hours x 3600.
- A game with no line yet can have one with only `elsewhere=`: `GBA/Name<TAB>elsewhere=18000`.
- Edit with slot closed (card in the computer), keep tabs as tabs, and back up the file first.
