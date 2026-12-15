<div align="center">

# slot, with play time

**A personal fork of [slot](https://github.com/slot-cfw/slot), the Game Boy-centric frontend for the Anbernic RG SP.**<br>
It keeps everything slot does, and adds play time, How Long to Beat, RetroAchievements and a printed play report.

<a href="https://github.com/RazberryRaccoon/slot/releases/latest"><b>⬇ Download the latest release</b></a>
&nbsp;·&nbsp; <a href="#installing">Installing</a>
&nbsp;·&nbsp; <a href="#whats-new-in-this-fork">What's new</a>
&nbsp;·&nbsp; <a href="https://slot-cfw.fyi">slot's guide</a>
&nbsp;·&nbsp; <a href="setup/README.md">Set up with Claude</a>

<br>

<img src=".github/resources/fork/hero.webp" width="100%" alt="A cart on the felt shelf; the same cart turned over to show its back label with How Long to Beat and play time; the Game Boy Printer play report">

<sub>The shelf · B turns a cart over · A prints its play report</sub>

</div>

---

> [!TIP]
> **This is still slot.** The fork changes very little: the shelf, the emulators, saves, states, collections,
> link play, Gamebit, settings and controls all work exactly as upstream's do.
> **[slot's own guide at slot-cfw.fyi](https://slot-cfw.fyi) and its help pages apply here too**, so start
> there for anything that isn't in the list below.

## What's new in this fork

Everything below works together toward one thing: knowing **how far through a game you are and how
long is left**, as accurately as the data allows. Each piece is useful on its own, and
[Putting it all together](#-putting-it-all-together) explains how they combine.

### ⏱️ Play time tracking
slot measures how long you play each game, to the second. Pauses, menus and sleep don't count. It
keeps this in `Saves/play_log.txt`, along with sessions, your first and latest play, and time per
month. Time you played before (on another device) can be typed in as a separate *"Before slot"*
figure, so the measured time stays honest.

### 📏 How Long to Beat data
Story / story + extras / 100% hours for every game, from [HowLongToBeat.com](https://howlongtobeat.com),
with how many players' times they come from. They're read from a plain file on the card
(`Saves/hltb.txt`), so slot never goes online for them. Make the file with
[`setup/tools/hltb.py`](setup/tools/hltb.py) on a computer.

### 🏆 RetroAchievements support
[RetroAchievements](https://retroachievements.org) in casual mode, through
[rcheevos](https://github.com/RetroAchievements/rcheevos), built to work offline:
- **Sign in** from Gamebit with your RetroAchievements username and password. The card keeps only the login token, never your password.
- **Sync** with Wi-Fi on at the shelf. Achievement lists, badges and your unlocks are cached on the card, so games load their achievements with Wi-Fi off.
- **Unlocks** pop up with a chime and are written to the card the moment they happen. They sync to RetroAchievements next time you're online at the shelf.
- **Starting a game** that has a set shows a quiet *"Achievements on: 14 of 66 earned"* notice.
- **RetroAchievements' own play-time stats** (how long players take to beat and 100% each game, and when they usually unlock each achievement) can be fetched on a computer with [`setup/tools/ra_times.py`](setup/tools/ra_times.py) into `Saves/RetroAchievements/times.txt`.
- **Translated games:** a patched ROM (a fan translation, say) can be pinned to the original's fingerprint, so it earns the original's achievements.

### 🔄 Flip the cart over for a quick look
Press **B** on the shelf to turn a cart over. Its back label shows:
- How Long to Beat times (story, story + extras, 100%);
- time played, sessions and when you started, with a barcode panel showing your total and how far through the story you are;
- achievements earned and a one-line note like *"15 hrs of story left"*.

Press **B** again to turn it back.

<p align="center"><img src=".github/resources/fork/back.webp" width="70%" alt="The back of a GBA cart: How Long to Beat times, sessions, start date, achievements, a barcode with total play time and 45% of the story"></p>

### 🧾 Print a full report on the game
On a turned cart, press **A**: a Game Boy Printer prints a long receipt about the game. It covers:
- who made it, when it came out and its genre;
- play time, both measured here and from before;
- the story trail: Story / + Extras / 100% flags and a **You** marker where you are;
- story milestones and every achievement, ticked off as you earn them;
- your play time month by month.

Scroll it with the d-pad. Press **B** to put it away.

<p align="center"><img src=".github/resources/fork/receipt-pair.webp" width="100%" alt="The receipt's How Long to Beat trail with flags and a You marker, and its achievement checklist"></p>

### 🧩 Putting it all together
The progress bar and the *"time left"* line come from **one calculation**, used everywhere: the
pause menu, the Achievements page, the back of the cart and the printed report. So they always agree.

1. **The finish line.** How Long to Beat's story hours, blended with RetroAchievements' median time
   to beat, each weighed by how many players it comes from. A game How Long to Beat doesn't know
   uses RetroAchievements' time alone. The 100% flag is blended the same way.
2. **Where you are.** Not just how long you've played: your furthest **story milestone** (an
   achievement the set marks as story progress) says where you are. RetroAchievements knows when
   players usually reach each one ("about 14 hours in"), so that's where it puts you. Without those
   stats, slot reads it from how rare the milestone is (players drop off as a game goes on, so
   rarer milestones are further in). You're never placed past the next milestone you haven't reached.
3. **Your pace.** slot notes your play time the moment you reach each milestone. Reaching one in
   10 hours that usually takes 14 means you play about 30% faster than most. Your pace earns more
   trust the further you get, while the typical time always keeps a say.
4. **Time left** is the story still ahead of you, at your pace.
5. **After the credits** the goal moves to the extras, then 100%. For 100%, your other achievements
   say how far along you are, and counting ones ("collect 50 figurines") count by how far along
   they are.

With no achievements for a game, it falls back to How Long to Beat's hours minus your play time.

### 🎖️ Achievements in the pause menu
Press the menu button in a game and choose **Achievements**:
- the game's timeline at the top: Story / + Extras / 100% flags, your place on it, and *"You've played 5h 01m · about 15 hours of story left"*;
- RetroAchievements' own stats: *"Beaten by 10.9% in 18h 16m · 100% by 0.9% in 27h 37m"*;
- every achievement with its badge (in colour once earned, grey until then), what it asks, its points and the share of players who have it;
- earned ones first, then the rest, most commonly earned first, so the next easy one is near the top;
- a progress bar under counting achievements;
- locked story milestones stay hidden so they can't spoil the story. Press **Y** to peek at one.

<p align="center"><img src=".github/resources/fork/achievements.webp" width="70%" alt="The pause menu's Achievements page: the story timeline with flags and a You marker, play time and time left, and a list of achievements with badges and player percentages"></p>

### 📚 Start Shelf
Settings → Shelf → **Start Shelf** picks which shelf is open when the device turns on: Last Used,
Recents, Favorites, GBA, GBC or GB.

### ⬆️ Updates from this fork
Settings → System → **Check for Updates** installs new releases of this fork, the same way slot updates itself.
Fork versions are slot's version plus a fourth number: `1.16.0.8` is this fork's 8th release on top of
slot 1.16.0.

## Installing

Follow **[slot's install guide](https://slot-cfw.fyi/installing/)**. Then, once slot is on the card:

1. Download `slot-v<version>-h700.zip` from this fork's [latest release](https://github.com/RazberryRaccoon/slot/releases/latest).
2. On the SD card, rename the `System` folder to `System-official`. That's your way back to stock slot.
3. Copy the `System` folder from the zip onto the card.

After that, updates come over Wi-Fi from Settings → System → Check for Updates.

> [!NOTE]
> The fork is made and tested on the **Anbernic RG SP** only. It's the same build as upstream's for
> the other H700 devices, but nobody has tried it on them.

## Set it up with Claude

[`setup/`](setup/README.md) is a kit for setting up a card like the owner's, written for
[Claude Code](https://claude.com/claude-code) to follow step by step. It covers:
- installing;
- checking every game is the version RetroAchievements expects (and fixing the ones that aren't);
- How Long to Beat times;
- game details;
- moving saves and play time over from another device;
- **collections suggested for your own library**, with felt wallpapers to match.

Download this repository, open Claude Code in the `setup` folder and say *"Set up my RG SP the way this folder describes."*

## Files this fork adds to the card

| File | What it is | Made by |
|---|---|---|
| `Saves/play_log.txt` | Play time per game (+ time typed in from before) | slot |
| `Saves/hltb.txt` | How Long to Beat hours | [`setup/tools/hltb.py`](setup/tools/hltb.py) |
| `Saves/gameinfo.txt` | Developer, publisher, release date, genre for the receipt | by hand ([guide](setup/guides/5-game-info.md)) |
| `Saves/RetroAchievements/` | Login token, fingerprints, cached sets, unlocks, badges, count progress | slot |
| `Saves/RetroAchievements/times.txt` | RetroAchievements' typical play times per game and achievement | `setup/tools/ra_times.py` |

All plain text, one line per game, so they're easy to read, edit and back up.

## Building

Same as upstream: see [CONTRIBUTING.md](CONTRIBUTING.md). `task dist:device` builds the device tree.
[`tools/release.sh`](tools/release.sh) publishes a fork release (build, zip, `versions.json`, GitHub release).

## Credits

- **[slot](https://github.com/slot-cfw/slot)** and everything that makes it lovely belongs to its authors and
  contributors, and to [Markus](https://github.com/MarkusMaribu) for the art. This fork only adds to it. Please report problems with
  the fork's features **here**, not upstream.
- **[rcheevos](https://github.com/RetroAchievements/rcheevos)** (MIT) for RetroAchievements, and the
  [RetroAchievements](https://retroachievements.org) community for the sets.
- The plain per-game play-time file follows an idea from [slotPlus](https://github.com/nelynes/slotPlus).
- How Long to Beat times come from [HowLongToBeat.com](https://howlongtobeat.com). This fork isn't
  affiliated with HowLongToBeat, RetroAchievements or slot-cfw.
- The fork's changes were written with Claude, like upstream's frontend (see below).

Licence: GPL-3.0, like slot ([LICENSE](LICENSE); third-party licences in [licenses/](licenses/)).

---

<br>

# About slot (upstream's README)

<div align="center">

<img align="top" src=".github/resources/hero.webp" width="100%" alt="slot. A bespoke, Game Boy-centric frontend for the Anbernic RG SP."><br><a href="https://github.com/slot-cfw/slot/releases/latest"><img align="top" src="https://badges.slot-cfw.fyi/release.svg" width="20.7142%" alt="Download"></a><a href="https://slot-cfw.fyi"><img align="top" src=".github/resources/badges/guide.svg" width="19.5238%" alt="Guide"></a><a href="https://discord.gg/NYRWsSuPUu"><img align="top" src=".github/resources/badges/discord.svg" width="19.5238%" alt="Discord"></a><a href="https://github.com/slot-cfw/slot/stargazers"><img align="top" src="https://badges.slot-cfw.fyi/stars.svg" width="19.5238%" alt="Stars"></a><a href="https://github.com/slot-cfw/slot/releases"><img align="top" src="https://badges.slot-cfw.fyi/downloads.svg" width="20.7142%" alt="Downloads"></a>

</div>

---

## What is slot?

A bespoke, Game Boy-centric frontend for the Anbernic RG SP.

Has support for GBA, GBC, and GB titles only.

---

## What does it look like?

<p align="center">
<img src=".github/resources/screenshots/carousel.gif" width="48%" alt="Scrolling the cart carousel across the Game Boy Advance, Game Boy and Game Boy Color shelves">
<img src=".github/resources/screenshots/core-picker.gif" width="48%" alt="Flipping a cart to its circuit board to choose mGBA or gpSP">
</p>

<p align="center">
<img src=".github/resources/screenshots/link.gif" width="96.5%" alt="Two SPs racing in Mario Kart over the emulated link">
</p>

---

## Supported Devices

| Device                | Since Version |
|-----------------------|---------------|
| Anbernic RG SP        | Always        |
| Anbernic RG 34XX      | 1.4.0         |
| Anbernic RG 34XXSP    | 1.4.0         |

### Devices I never wanted to support that slot works on

| Device                | Since Version |
|-----------------------|---------------|
| Anbernic RG 35XXSP    | 1.5.0         |
| Anbernic RG 35XX Plus | 1.5.0         |
| Anbernic RG 35XX-H    | 1.7.0         |
| Anbernic RG 35XX Pro  | 1.15.0        |
| Anbernic RG 28XX      | 1.6.0         |

---

## AI Disclosure

The Rust frontend, and the SVGs on [slot-cfw.fyi](https://slot-cfw.fyi), were put together by Claude.
I reviewed everything that was produced. All documentation is 100% free-range, meatbag prose.

My goal with this project was to recreate the feeling of playing my GBA SP in the back seat as a kid,
but with a few modern creature comforts.

Nothing about this project is exciting or groundbreaking from a technological perspective, and as a
result, I delegated the glue code. mGBA, gpSP and Gambatte have been around forever and are the true stars of
this show. The incredible skeuomorphic art is the work of [Markus](https://github.com/MarkusMaribu), an
artist who saw the bare-bones version and offered to dress it up.

I understand if my use of AI is a dealbreaker for you. Just know it's the least interesting part of
what's here.

Figured I should share the end result of all the wasted water. ✌🏻

---

## Spread Joy!

I've spent a lot of time building slot.

If you enjoy using it and feel inclined to pay it forward, go do something nice for someone! ❤️
