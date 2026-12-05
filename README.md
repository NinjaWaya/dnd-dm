<h1 align="center">dnd-dm</h1>

<p align="center">
  <b>A Dungeon Master's toolkit for fifth edition games (5E compatible) and homebrew, written in Rust.</b><br>
  Run the game from your PC. Your players follow along on their phones.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.88%2B-orange" alt="Rust 1.88+">
  <img src="https://img.shields.io/badge/DM%20app-Windows%20%7C%20Linux-blue" alt="DM app: Windows and Linux">
  <img src="https://img.shields.io/badge/player%20app-Android%20%7C%20desktop-brightgreen" alt="Player app: Android and desktop">
  <img src="https://img.shields.io/badge/license-MIT-lightgrey" alt="MIT license">
</p>

<p align="center">
  <img src="docs/img/dm-map.png" alt="The DM app's Map tab in round 2 of a fight: the party lit by torchlight in the first room, five goblins spread through the halls, one of them bloodied and prone" width="900">
</p>

<p align="center">
  <a href="#what-you-get">What you get</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#features">Features</a> ·
  <a href="#get-started">Get started</a> ·
  <a href="#writing-content">Writing content</a> ·
  <a href="#docs">Docs</a>
</p>

## What you get

**The DM app** (Windows or Linux) is your screen behind the screen. It holds
the rules, the content library, every character and the live game, and it
runs a small server on your Wi-Fi.

**The player app** (Android, or a desktop window) finds the DM on the network
and gives each player their live character sheet, dice, spells and their own
view of the map. At the table every roll is made on the DM's PC, so nobody
fudges. Players
can build a character before they ever reach a DM, keep several games on one
phone, and still read their sheet when the DM's server is off.

**Everything is plain text.** Species, classes, spells, creatures, characters
and whole campaigns are readable TOML files you can edit, share and keep in
git. The SRD's classes, races and spells ship in the box; anything else you
add as your own homebrew.

## Screenshots

All pictures are from the current build, taken with the apps' own
screenshot switches (see [docs/DEVELOPING.md](docs/DEVELOPING.md)).

### The DM app

<p align="center">
  <img src="docs/img/dm-dashboard.png" alt="Dashboard: current campaign, encounter, server, players, campaigns on disk and log tiles; campaign list, join code, content packs, players at the table and every character from every campaign" width="900"><br>
  <sub><b>Dashboard</b>: campaigns, server, content packs, who's at the table and every character in one place.</sub>
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/img/dm-sheet.png" alt="Character sheet: ability scores, armor class, initiative, speed, proficiency, passive perception, hit dice, hit points, death saves, saving throws, skills and attacks, each with an (i) help icon"></td>
    <td width="50%"><img src="docs/img/dm-build.png" alt="Character build tab: rules check, identity, species and background, class and subclass, ability scores with the method, advancements and bonus feats"></td>
  </tr>
  <tr>
    <td><sub><b>Character sheet</b>: every number is worked out from the build, and every (i) explains a term in plain words.</sub></td>
    <td><sub><b>Build</b>: pick species, class, subclass and background from forms. The rules check flags anything the character doesn't qualify for.</sub></td>
  </tr>
  <tr>
    <td><img src="docs/img/dm-encounter.png" alt="Encounter tab in round 2: initiative order for three heroes and five goblins with hit points, armor class and positions; Goblin 1 at 2 of 7 hit points and prone, with damage, healing and conditions for it on the right"></td>
    <td><img src="docs/img/dm-campaign.png" alt="Campaign tab: name, description, DM notes, save and save copy, and the rules for players: pick own character, move own token, attacks change hit points, enforce reach range and movement, see monster HP, break the rules, and the starting level of player-made characters"></td>
  </tr>
  <tr>
    <td><sub><b>Encounter</b>: initiative, turns, hit points and conditions, with attacks and areas of effect against a target. Turns are announced to the whole table.</sub></td>
    <td><sub><b>Campaign</b>: notes, saves and the rules for players, such as who moves tokens, whether reach and range are enforced and whether players see monster hit points.</sub></td>
  </tr>
</table>

### The player app

<table>
  <tr>
    <td width="25%"><img src="docs/img/player-stats.png" alt="Stats tab: name, hit points and armor class in the header, a Your turn banner with End turn, ability scores, armor, initiative, speed and proficiency, saving throws and skills that roll when tapped" width="200"></td>
    <td width="25%"><img src="docs/img/player-combat.png" alt="Combat tab: advantage choice, targets with distances (foes first), and each weapon with its damage and a Hit button" width="200"></td>
    <td width="25%"><img src="docs/img/player-spells.png" alt="Spells tab: spell attack, save DC and prepared count in one line, spell slots as pips, targets and cantrips with Cast buttons" width="200"></td>
    <td width="25%"><img src="docs/img/player-map.png" alt="Map tab: the player's own view of the cellar, the initiative strip across the top, a downed goblin, and End turn, movement left and Dash along the bottom" width="200"></td>
  </tr>
  <tr>
    <td><sub><b>Stats</b>: tap a score, save or skill to roll it.</sub></td>
    <td><sub><b>Combat</b>: pick a target, then hit.</sub></td>
    <td><sub><b>Spells</b>: slots spend themselves.</sub></td>
    <td><sub><b>Map</b>: only what you can see.</sub></td>
  </tr>
  <tr>
    <td><img src="docs/img/player-table.png" alt="More, Dice page: a dice formula box, quick dice buttons, advantage and disadvantage, and the table feed listing whose turn it is and the latest rolls" width="200"></td>
    <td><img src="docs/img/player-builder.png" alt="Character builder: name, species choices with High Elf selected, and the chosen species' speed, size, darkvision and traits, each with an (i) help icon" width="200"></td>
    <td><img src="docs/img/player-games.png" alt="Start screen: Your games, listing The Sunless Cellar (Thia, with Join, Open without the DM and Forget) and a second campaign with no character yet, then Join another game" width="200"></td>
    <td><img src="docs/img/player-offline.png" alt="Offline sheet: a red Not connected to the DM strip explains this is the copy kept on the device, the stats are dimmed and nothing can be pressed" width="200"></td>
  </tr>
  <tr>
    <td><sub><b>Dice</b>: and every roll at the table.</sub></td>
    <td><sub><b>Builder</b>: works with no DM in reach.</sub></td>
    <td><sub><b>Your games</b>: one per DM and campaign.</sub></td>
    <td><sub><b>Offline</b>: read-only until the DM is back.</sub></td>
  </tr>
</table>

## Features

**Rules that do the maths**
- Ability modifiers, proficiency, saves, skills, expertise, AC (armor, shields,
  Unarmored-Defense-style formulas), hit points, hit dice, initiative, speed,
  attacks, spell attack, save DC and slots (single class and multiclass),
  passive scores and carrying capacity.
- Every number carries a trace of which source changed it and why.
- Formulas everywhere: `"2 * level"`, `"max(1, wis_mod + class.cleric.level)"`,
  `"1d8 + str_mod"`, conditions like `"armored && level >= 5"`.
- **Rules checks**: a subclass taken too early, an invocation without its
  pact, a spell above the castable level, armor the character can't wear
  well. The DM may give a character anything (it shows with a red outline and
  the reason); players can only pick what their character qualifies for,
  unless the DM allows rule breaks for everyone or for one character.

**Fights and maps**
- Initiative tracker, hit points, conditions, attacks and spells rolled
  against a target (AC, saves, resistances, upcasting, healing).
- Reach, range, line of sight and movement are enforced from the sheet.
- Distance by 5e, 5-10-5 or Euclidean rules; "who is within 20 ft"; spheres,
  cubes, cones and lines highlighted on the battle map.
- Maps with walls, doors, lights, props and notes; fog of war and line of
  sight per character; dungeon, cave and outdoor generators; several maps per
  campaign. See [docs/MAPS.md](docs/MAPS.md).
- **Death is final**: three failed death saves and the character is dead
  until revivify, raise dead, resurrection or the DM brings them back.

**At the table**
- Wi-Fi server with a JSON API and WebSocket push. Phones find the DM by
  scanning the network.
- Players register by name and the DM hands out characters, or lets them pick.
- The rules for players live on the Campaign tab: picking their own
  character, moving their own token, applying their own damage, reach and
  range checks, seeing monster hit points, breaking the rules, and the level
  player-made characters start at.
- Player-safe views: hidden loot and DM notes never leave the DM app.
- Rolls from any phone show up for everyone in the table feed.

**The player app, made for phones**
- Hit points and armor class sit in the header on every page; tap them for
  damage, healing, temporary hit points and inspiration. Death saves appear
  only at 0 hit points.
- One turn strip: "Your turn" with End turn, or whose turn it is. Roll
  results (a big number, or HIT / MISS) float above the bottom bar, so the
  page never moves under a finger.
- Six places in the bottom bar: Stats, Combat, Spells (casters only), Items,
  Map, and More (Dice, Features, Settings).
- Targets are listed foes first and nearest first. Buttons and check boxes
  are sized for fingers, and Settings has a text size and a switch to hide
  the (i) icons once players know the rules.
- **Several games**: one entry per DM and campaign, each with its own
  character, name, join code and offline copy.
- **All your characters**: every character you made in a game stays in your
  list (tap your name on the sheet). Switch between them before the game
  starts; a new one is added, never swapped for the old.
- **Build before the game**: the standard content is packed into the app, so
  the character builder works on first start, before any DM has been found.
  The draft stays on the phone; once it is complete it goes to the DM by
  itself, straight away when connected or as soon as the phone joins a game
  (before it starts). There is no send button. Species,
  class, subclass, background, ability scores, skills, class choices, feats,
  starting gear, spells and personality suggestions are all there.
- **Offline is read-only**: with the DM's server out of reach the app shows
  the copy of the sheet kept on the phone, to read but not to change. It
  comes back to life by itself when the server answers.

**Content you own**
- `content/` holds SRD material only: the 12 classes (levels 1 to 20), each
  with its SRD subclass and every class choice (fighting styles,
  invocations, metamagic and more); 11 races and subraces, including the
  Goliath and Orc from SRD 5.2.1; 320 spells with class lists; 25
  creatures; the full weapon and armor tables, adventuring gear, packs and
  poisons; and the Acolyte background with suggested personality traits,
  ideals, bonds and flaws.
- Anything from other books (classes, subclasses, species, backgrounds,
  feats, spells) goes in your own `homebrew/` pack, which stays on your
  machine: git ignores it. The DM app loads it on top of the base pack and
  sends it to players with the rest.
- Form-based editing on the Content tab: the app writes the TOML for you.
  Base content is never touched; edits become overrides in `homebrew/`.
- Later packs override earlier ones by id, so homebrew can replace anything.
  A homebrew class can bring its own spell list without touching the base
  pack's spells.

**Friendly to new players**
- A small (i) next to every game term, stat, skill, condition, class, spell
  and item explains it in plain language: hover on a PC, tap on a phone.
- A practice table lets a player learn the app by fighting goblins that play
  themselves, with no DM needed (see [Try it](#try-it)).

**One look across both apps**
- The same colours, building blocks and typeface (Adwaita Sans) on the PC
  and the phone, with controls sized for a mouse on one and a finger on the
  other. A button never sits on top of text.

**Saving and printing**
- The campaign (characters, encounter, maps, log) autosaves to
  `saves/<campaign>/` about a second after every change and reopens on start.
- **Settings**: a campaign can be played in a setting, a world kept in
  `campaigns/<setting>/` with its own calendar (weekdays, months, festival
  days, eras), words for things, NPCs, places, factions, maps and timeline.
  Several campaigns share one setting and its history, each at its own date.
  The Campaign tab picks, makes, copies and edits settings and moves the
  campaign's date along; see [docs/SETTINGS_FORMAT.md](docs/SETTINGS_FORMAT.md).
  Git ignores `campaigns/`.
- One click exports a character sheet or stat block to print or save as
  PDF. "Character sheet" lays the character out like the usual
  three-page 5E sheet (abilities and skills, combat, personality, features,
  then the picture, looks and story, and a spell page), with nothing to download. Features are
  one line each there; "Character sheet and cheat sheet" adds every
  feature in level order and every spell in full after it, with every
  spell a cleric or druid can prepare. "Action Economy" is one page for a
  fight: armor class, speed and spellcasting (ability, modifier, save DC)
  on top, then actions (weapon attacks first), bonus actions, reactions,
  free actions and the combat features that are always on.

## Get started

You need [Rust](https://rustup.rs) 1.88 or newer for both apps.

### Linux

`./build-linux.sh --deps --desktop --firewall` builds both apps on x86_64 or
ARM64 and puts them in `dist/dnd-dm-linux-<arch>/`. `--deps` installs what
the build needs, `--desktop` adds both apps to the application menu and
`--firewall` opens port 8420 so phones can connect. See
[docs/LINUX.md](docs/LINUX.md).

### Windows

You also need the Microsoft C++ Build Tools ("Desktop development with
C++"), which Rust uses to build on Windows.

```powershell
git clone https://github.com/Openanonwriter/dnd-dm.git
cd dnd-dm
cargo run --release -p dnd-dm
```

On first start the app creates `homebrew/`, `saves/`, `exports/` and a
`dnd-dm.toml` config next to `content/`.

- **Windows Firewall** asks about dnd-dm the first time the server starts.
  Allow it on private networks so phones can connect.
- **"Access is denied"** while building means the app is still open. Close it
  (it saves on exit) and build again.
- Last built and checked on Windows on 2026-11-28: tests pass, both apps
  look right at 125 % and 150 % display scaling, and `build-android.ps1
  -Release` makes the APK. Known there: at 150 % the Maps panel on the Map
  tab is cut off on the right, and a phone that has an APK built on Linux
  takes a Windows-built one only after it is uninstalled (the debug keys
  differ). The SRD-only base pack, automatic sending and the list of your
  characters came after that and were made on Linux.

### Player app

- **Android, built on Linux**: `./build-android.sh --release` builds
  `dist/dnd-player.apk` without Gradle (`--install` also installs it on the
  attached phone with adb).
- **Android, built on Windows**: `.\build-android.ps1 -Release` builds the
  same APK with `cargo-ndk` and Gradle.
- Both need the Android SDK and NDK; the setup for each is in
  [docs/PLAYER_APP.md](docs/PLAYER_APP.md).
- **Desktop** (a phone-sized window, handy for testing):
  `cargo run --release -p dnd-player`

### Try it

Write *Demo - The Sunless Cellar* (a party of three, five goblins, a dungeon
in play and two more maps on the shelf) into `saves/`, then open it with
`cargo run --release -p dnd-dm` from the same folder:

```bash
cargo run --release -p dnd-core --example demo_campaign -- content saves
```

The player app on its own, against a little game running inside the same
program:

```bash
cargo run --release -p dnd-player --example demo
```

A practice table: a real server with the cellar fight on it, where the
goblins and the other hero take their own turns. The first device to
connect plays Thia the wizard; add `-- --lan` to reach it from a phone on
the Wi-Fi.

```bash
cargo run --release -p dnd-player --example table
```

### Tests

```bash
cargo test --workspace
```

Covers the rules engine, grid maths, save and load, the server, a check
that every file in `content/` parses and is explained, a check that
campaigns saved by older versions still open with every character in them,
and a check that every link and file path in the docs points at something
that exists.

## Writing content

Copy a file from `content/<kind>/` into `homebrew/<kind>/`, change the `id`,
edit the rest, and press **Reload content** in the app. Or create it from the
Content tab. The full format is in [docs/CONTENT_FORMAT.md](docs/CONTENT_FORMAT.md).
`homebrew/` is yours: git ignores everything in it except its `pack.toml`, so
material from other books never ends up in the repository.

A homebrew class lists its spells in its own file, so the base pack's
spells stay as they are:

```toml
[spellcasting]
ability = "int"
progression = "half_up"
list = ["mending", "cure_wounds", "fly"]   # added to these spells' class lists
```

A modifier is the one mechanism that changes numbers:

```toml
[[modifiers]]
target = "ac"            # what to change
op = "add"               # add | set | max | min | mul | grant | expertise | advantage | disadvantage | note
value = "1"              # a formula
condition = "armored"    # optional formula; applies only when true
```

## Folder layout

```
content/            base pack (SRD only): species/ classes/ items/ ... rules.toml
homebrew/           your pack; same layout; overrides content/ by id; git ignores it
saves/<campaign>/   campaign.toml + characters/*.toml + maps/*.toml
campaigns/<setting>/ setting.toml + entities.toml + timeline.toml + maps/; git ignores it
exports/            printable HTML sheets and TOML character exports
crates/dnd-core     rules engine, data model, TOML loader, grid, export
crates/dnd-server   axum HTTP + WebSocket LAN server
crates/dnd-dm       egui desktop app (the DM)
crates/dnd-mapview  map renderer, help icons and the shared typeface
crates/dnd-player   egui player app: Android (NativeActivity) + desktop;
                    examples/demo.rs and examples/table.rs
build-linux.sh      Linux build of both apps
build-android.sh    the player APK on Linux, without Gradle
build-android.ps1   the player APK on Windows: cargo-ndk + Gradle
```

## Docs

| Doc | What's in it |
| --- | --- |
| [PLAYING.md](docs/PLAYING.md) | Running a session: fights, spells, rests, death, levelling |
| [PLAYER_APP.md](docs/PLAYER_APP.md) | The phone app: build, screens, layout rules, how it is put together |
| [MAPS.md](docs/MAPS.md) | Maps, fog of war, lighting, walking and doors |
| [CONTENT_FORMAT.md](docs/CONTENT_FORMAT.md) | How to write every kind of content file, all modifier targets |
| [API.md](docs/API.md) | What player apps can call |
| [DEVELOPING.md](docs/DEVELOPING.md) | Dev switches, screenshots, the practice table, the look, where things live |
| [LINUX.md](docs/LINUX.md) | Building on Linux |
| [MAP_RESEARCH.md](docs/MAP_RESEARCH.md) | The research the map design came from |

## Contributing

Work on a branch and open a pull request. Before you do,
`cargo build --release --workspace` and `cargo test --workspace` must both
pass. Every pull request is checked on GitHub: both apps are built and
tested on Linux (x86_64 and ARM64), Windows and macOS, the Android APK is
built both ways, every screen of both apps is opened on a virtual display,
old campaign saves must still load, and lints, dependencies, links in the
docs and spelling are checked. A PR whose checks fail isn't merged (see
"PR checks" in [docs/DEVELOPING.md](docs/DEVELOPING.md)).
Code is Rust only. Content in `content/` must come from SRD 5.1 or
SRD 5.2.1, written in our own words; anything else stays in your own
`homebrew/`, which git ignores.
[docs/DEVELOPING.md](docs/DEVELOPING.md) has the build switches and where
things live.

## License

The code is MIT. The base pack in `content/` uses SRD material under these
two attribution statements:

> This work includes material taken from the System Reference Document 5.1 (“SRD 5.1”) by Wizards of the Coast LLC and available at https://dnd.wizards.com/resources/systems-reference-document. The SRD 5.1 is licensed under the Creative Commons Attribution 4.0 International License available at https://creativecommons.org/licenses/by/4.0/legalcode.

> This work includes material from the System Reference Document 5.2.1 (“SRD 5.2.1”) by Wizards of the Coast LLC, available at https://www.dndbeyond.com/srd. The SRD 5.2.1 is licensed under the Creative Commons Attribution 4.0 International License, available at https://creativecommons.org/licenses/by/4.0/legalcode.

Descriptions are written in our own words. Only SRD material is included.
The apps show the same statements wherever the content goes: on the DM
app's Dashboard under Content packs, and in the player app's Settings and
start screen.
