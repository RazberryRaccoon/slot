# 5. Game details for the play report

The play report (Game Boy Printer receipt) prints who made a game and when, from `Saves/gameinfo.txt`:
```
# Game details for the play report: developer, publisher, released (first anywhere), genre
GBA/Legend of Zelda, The - The Minish Cap (USA)<TAB>developer=Flagship<TAB>publisher=Nintendo<TAB>released=2004-11-04<TAB>genre=Action-adventure
```
- Key: `SYS/rom stem`, exactly like `hltb.txt`.
- `released` = the first release anywhere: `YYYY-MM-DD`, `YYYY-MM` or `YYYY`.
- Any field can be left out. A game with no line just prints without details.

## Making it
No script ships for this one: the owner's was tied to another project's database. Build the file
with the person, game by game in batches:
1. `python3 -I setup/tools/make_collections.py list CARD` lists every game.
2. For each game, take developer, publisher, first release date and genre from the game's own
   Wikipedia article (the infobox, for *this* system's version). Write the lines into
   `setup/.work/gameinfo.txt`.
   - Ports and remakes: the developer of this version (e.g. a GBA port's studio), and the date this
     version came out.
   - Hacks and translations: the original game's details.
   - Keep genres short and consistent ("Platformer", "RPG", "Puzzle", "Action-adventure").
3. Show the person a sample of lines, then copy the file to `CARD/Saves/gameinfo.txt`.
   Back up the old one first if there is one.

Fetch politely: Wikipedia's API with a generic User-Agent, one request a second, cached. Don't
send the person's name or details anywhere.
