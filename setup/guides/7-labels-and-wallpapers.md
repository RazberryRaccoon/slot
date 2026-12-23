# 7. Cart labels and wallpapers

Upstream covers the basics in `site/docs/guide/customizing.md`.

## Labels
- `Labels/<SYS>/<rom stem>.png`, named exactly like the ROM without its extension.
- Sizes: GBA 1280x661 (1.94:1), Game Boy and Game Boy Color 1024x914 (1.12:1). slot caches labels
  on the next boot.
- Easiest: **Cart Studio**. Press SELECT on a cart on the shelf to print a label over Wi-Fi, or use
  studio.slot-cfw.fyi on a computer. Use it first.
- Check for games with no label:
  ```
  for s in GB GBC GBA; do for f in CARD/Games/$s/*; do n=$(basename "${f%.*}"); [ -f "CARD/Labels/$s/$n.png" ] || echo "$s/$n"; done; done
  ```

### When no label exists (homebrew, hacks, sequels nobody printed)
Make one in the series' style from an existing label, with Pillow. For example, the owner's
"Celeste Classic 2" label was a remix of the Celeste label:
1. Start from the closest real label (same series or the original game) at the right size.
2. Change what tells them apart, and leave the rest alone:
   - shift the hues (e.g. turn cool colours to sunset tones; rotate only the cool hue range in HSV);
   - add a big "2" or the new subtitle in the logo's own style (gradient face, darker extruded
     shadow, soft glow);
   - keep the rating box, the seal and the layout exactly as they are.
3. Show the person a preview before copying it to `Labels/<SYS>/`.
Keep it to the person's own card. Labels carry publisher art, so don't commit them.

## Wallpapers
- Any 720x480 `.png` in `Wallpapers/`. Pick it in Settings > Shelf > Wallpaper. Per-shelf files are
  `GB.png`, `GBC.png`, `GBA.png`, `Favorites.png` and `Recents.png`. A collection's own wallpaper
  goes in `Wallpapers/Collections/<name>.png` (see `6-collections.md`).
- The owner's look: green felt for the system shelves (`make_felt_wallpaper.py CARD/Wallpapers`,
  which writes `Felt.png` and `Felt Blur.png`) and a dark felt for Favorites (`FELT_RGB=36,36,40`, saved as `Favorites.png`),
  plus a coloured felt per collection. All fifteen are ready-made in `wallpapers/` at the top of this repository.
