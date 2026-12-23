# Felt wallpapers

A games table seen from above, under one lamp: felt cloth, a mahogany rail and pearl diamonds. Fifteen
wallpapers for slot, 720x480 (made for the RG SP; slot scales them on other screens).

**[⬇ Download them all (zip)](https://github.com/RazberryRaccoon/slot/releases/download/wallpapers-felt-1/slot-felt-wallpapers.zip)**

![All fifteen felt wallpapers](../.github/resources/fork/wallpapers.webp)

## Putting them on the card
1. Unzip, and copy the pictures into the card's `Wallpapers` folder.
2. On the shelf: Settings → Shelf → **Wallpaper**, and pick one.

**A different felt for each shelf:** choose *Per Shelf*, and name copies of them `GBA.png`, `GBC.png`, `GB.png`,
`Favorites.png` and `Recents.png`.

**One for a collection:** save a copy as `Wallpapers/Collections/<collection name>.png`.

## The set, and what each one is used for on the owner's card

| File | Used for |
|---|---|
| `Felt.png` | Any shelf |
| `Felt Blur.png` | Any shelf, softer |
| `Felt Charcoal.png` | Favorites |
| `Felt Mint.png` | Pick Up and Play |
| `Felt Moss.png` | Zelda |
| `Felt Red.png` | Mario |
| `Felt Burgundy.png` | Castlevania |
| `Felt Pink.png` | Kirby |
| `Felt Orange.png` | Harvest Moon |
| `Felt Gold.png` | Pokémon |
| `Felt Tan.png` | Donkey Kong |
| `Felt Purple.png` | Wario |
| `Felt Blue.png` | Mega Man |
| `Felt Sky.png` | Final Fantasy |
| `Felt Navy.png` | Fire Emblem & Advance Wars |

## Your own colour
They're drawn by [`make_felt_wallpaper.py`](../setup/tools/make_felt_wallpaper.py), which needs Python with numpy and
Pillow. Give it any cloth colour as red,green,blue, and a name:

```bash
FELT_RGB=90,30,70 python3 setup/tools/make_felt_wallpaper.py my-wallpapers "Felt Plum"
```
