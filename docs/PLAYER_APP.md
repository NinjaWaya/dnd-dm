# dnd-player — the character sheet app

One Rust crate (`crates/dnd-player`) that runs on **Android** (NativeActivity,
plus one small Java class for the file picker) and on **Windows/Linux/macOS** (a phone-sized window, handy for
testing). It talks to the DM's `dnd-dm` server over Wi-Fi and shares
`dnd-core` with it, so every number is computed by the same code.

## What it does

- **Find the DM** — "Scan network" probes the local /24 for a dnd-dm server;
  or type the address the DM app shows on its Dashboard.
- **Say who you are** — the app asks for your name; the DM sees it on the
  Dashboard and gives you your character. (The DM can instead let players
  pick from the list.)
- **Several games**: the app remembers every game it has joined, one per
  DM's server and campaign, under "Your games" on the connect screen. Each
  keeps its own character, player name, join code and offline copy, so a
  player can be in different campaigns with different DMs (or two campaigns
  the same DM runs from one address). "Join" reconnects, "Open without the
  DM" shows the copy kept on the device, "Forget" removes the game from the
  device only. Files are kept per game in `games/<key>/` of the data folder
  (`store.rs`); the character draft is one per device and can be sent to
  whichever game is joined next.
- **Make your own character** between sessions: species, class, subclass,
  background, ability scores (standard array, point buy or server-rolled),
  skills, class choices (fighting style, invocations…), feats, starting gear,
  spells, and personality traits, ideals, bonds and flaws suggested by your
  background (tap one to use it, or roll). Every pick has an (i) that
  explains it. Options your character doesn't qualify for have a red
  outline and say what they need; the DM can unlock them.
  The builder works before the app has ever reached a DM: the standard
  content (`content/`) is packed into the app when it is built
  (`crates/dnd-player/build.rs`), so "Create a character" is on the connect
  screen from the first start. The draft is kept on the device; once
  connected, the campaign's own list replaces the built-in one. Server-rolled
  ability scores still need the DM.
- **No send button** — a finished character goes to the DM by itself
  (`PlayerApp::auto_send` in `app.rs`). Finished means the server's own check
  passes (run in the app on the campaign's content) and no skill, spell or
  class choice is left open. In the builder it goes about 3 s after the last
  change, the builder stays open, and later changes update the same character
  on the DM's side; leaving the builder opens the sheet. A draft finished
  offline goes as soon as the device joins a game that has not started. A new
  character is *added*: the player's other characters stay. Rebuilding one
  (which resets it) keeps its *Replace my character* button, and a draft with
  picks deliberately left open can be sent with *Send it as it is*. The
  builder's top bar always shows "✓ saved on this phone" (or "saving…") and
  one line on where the draft stands with the DM (not ready and why, ready,
  sending, the DM has it, refused); tapping that line scrolls to the details.
  Against a DM app too old to keep several characters per player the app
  never adds by itself, since that server would replace the character the
  device plays; it says so and leaves the choice to the player.
- **Your characters** — every character of the player in this game (built by
  them, or made for them by the DM with their name as the player), the one
  being played marked, and the draft with its state. Tap one to play it
  between sessions. Opened from the character's name in the sheet header
  (shown with ▼ when there are several) or Settings → *Your characters*;
  `ui/pick.rs`.
- **Live sheet** — abilities, saves, skills (tap to roll), AC, initiative,
  speed, HP with damage/heal buttons, death saves, inspiration, attacks with
  roll buttons, spell slots (tap pips), prepared spells, inventory and coins,
  features & traits, notes and roleplay fields.
- **Edits go to the DM** ~0.7 s after you stop typing, through
  `PATCH /api/player/characters/{id}`. Only play-state fields are sent; the
  build (levels, feats, modifiers) and anything the DM hid stay with the DM.
- **Live updates** — a WebSocket to `/ws` tells the app when the DM changes
  anything; it re-fetches the sheet and the encounter. If the socket can't
  connect it polls every 20 s.
- **Party / encounter** — initiative order, whose turn it is, round, a
  read-only battle-map view with tokens; monster HP only if the DM allows.
- **Offline** — the last sheet is cached in the app's data folder and opens
  without the server; edits made offline are kept on the device.
- **Dice** — local roller with history; advantage / disadvantage buttons.
- **Help** — a small (i) next to every stat, skill, condition, spell and
  item; tap it for a plain-language explanation.
- **Death** — at 0 HP you roll death saves; after three failures the sheet
  locks (no healing, no rest) until the DM or a revival spell brings you
  back.
- **Printable sheet** — exports the same HTML the DM app prints.

## Build

Desktop (for testing):

```
cargo run -p dnd-player
```

Set `DND_PLAYER_DATA=<folder>` to choose where config and cache go
(default `%APPDATA%\dnd-player`).

Android:

```
.\build-android.ps1            # debug APK  -> dist\dnd-player.apk
.\build-android.ps1 -Release   # optimized build
.\build-android.ps1 -Install   # also adb install on the attached phone
```

The script expects a Rust Android target (`rustup target add
aarch64-linux-android`), `cargo-ndk` (`cargo install cargo-ndk`), an Android
SDK with NDK r28, JDK 17 and Gradle 8 — by default the portable toolchain
under `C:\dev\xiao-keyboard\tools`; point `ANDROID_HOME`, `JAVA_HOME` and
`GRADLE_BIN` elsewhere if needed. Enable "Install unknown apps" on the phone
and open the APK, or use `-Install` with USB debugging on.

Android, built on Linux (x86_64 or ARM64, no Gradle):

```
./build-android.sh              # debug build -> dist/dnd-player.apk
./build-android.sh --release    # optimized build (use this one on a phone)
./build-android.sh --install    # also adb install on the attached phone
```

The script compiles `libdnd_player.so` with the system `clang` and `lld`
against the NDK's sysroot, compiles the one Java class (`MainActivity`, which
opens Android's file picker for homebrew imports) with the JDK's `javac` and
the SDK's `d8` into `classes.dex`, then packs and signs the APK with `aapt2`,
`zipalign` and `apksigner` from the SDK's build-tools. A headless JDK has no
`javac` command but carries the compiler module, which the script uses.
Package name, SDK levels, version and NDK version are read from
`android/app/build.gradle.kts`. One-time setup:

```
rustup target add aarch64-linux-android
# clang, lld, llvm, zip, python3, a JDK and adb from the distribution, e.g. Fedora:
sudo dnf install clang lld llvm zip cpio python3 java-25-openjdk-headless android-tools

# SDK pieces from https://dl.google.com/android/repository/ (checksums are in
# repository2-3.xml there), unpacked under ~/Android/Sdk (or $ANDROID_HOME):
#   android-ndk-r28c-linux.zip   -> ndk/28.2.13676358/
#   platform-34-ext7_r03.zip     -> platforms/android-34/
#   build-tools_r34-linux.zip    -> build-tools/34.0.0/
```

Google ships `aapt2` and `zipalign` for x86_64 only. On an ARM64 machine the
script runs them through `qemu-x86_64-static` with an x86_64 glibc unpacked
in `~/Android/x86_64-root` (or `$X86_ROOT`):

```
sudo dnf install qemu-user-static-x86
mkdir -p ~/Android/x86_64-root && cd ~/Android/x86_64-root
dnf download --forcearch x86_64 --arch x86_64 glibc libgcc
for f in *.rpm; do rpm2cpio "$f" | cpio -idm; done
mv lib64/* usr/lib64/ && rmdir lib64 && ln -s usr/lib64 lib64 && rm *.rpm
```

The APK is signed with `~/.android/debug.keystore`, created on first use. A
phone refuses to update an app signed with a different key, so an APK built
on another machine has to be uninstalled first (or copy that machine's
`debug.keystore` here, or set `ANDROID_KEYSTORE`).

## How the sheet is laid out (and why)

- **Hit points and armor class are in the header**, on every tab, as one
  button with a bar. Tapping it opens the hit point panel (damage, heal,
  temporary hit points, inspiration); death saves appear there only at 0 hit
  points, when the panel opens by itself.
- **Whose turn it is** is one line under the header: a banner with "End
  turn" on your turn, "Round 2 · Goblin's turn" otherwise. The map keeps its
  own bar with the movement left.
- **The bottom bar has at most six places**: Stats, Combat, Spells (only for
  characters that cast), Items, Map and More. More holds Dice, Features
  (and notes) and Settings behind a switcher at the top.
- **Nothing on the page moves by itself**: what the dice said (a large
  number, or HIT / MISS in green or red) and short messages float in a card
  above the bottom bar for a few seconds; the turn strip keeps one height
  whoever's turn it is. A page that shifts as a finger comes down makes the
  tap land on the wrong thing.
- **Offline is read-only.** When the DM's server can't be reached the app
  shows the copy of the sheet kept on the device, with a strip under the
  name saying so. Every page can be scrolled and read, and features can be
  opened, but nothing can be pressed: no rolls, no hit point or condition
  changes, no casting, no item or note edits; the map is hidden. Settings
  (switch game, text size) stay usable. Everything comes back by itself
  when the server answers.
- **Numbers roll when tapped**: ability scores, saves and skills on the
  Stats tab.
- **Targets** list foes first and nearest first, then friends, then anyone
  who is down; the Combat tab leaves yourself out.
- **Fingers**: check boxes are 24 points, buttons at least 40 high, and the
  (i) icons answer to a 34-point area. Settings can hide the (i) icons for
  players who know the rules.
- **Contrast**: selected chips are white on dark orange (6:1); buttons and
  text boxes have an outline that shows against the panel (3:1).

## The look: one system (`src/theme.rs`)

Everything on screen is built from a few parts, so nothing is a one-off:

| part | rule |
|------|------|
| controls (buttons, chips, text boxes, segments) | 44 points tall (`H_CTRL`), corner radius 12 (`R_CTRL`) |
| cards and tiles | corner radius 16 (`R_CARD`), filled, no outline; tiles in a row are the same height |
| the main action of a screen | `theme::primary`: filled orange, black text |
| everything else you can tap | the default button: grey fill, hairline edge |
| on/off choices | `theme::chip` / `theme::toggle`: a button that fills dark orange with white text when on |
| one of a few | `theme::segmented`: one rounded bar, the chosen segment filled |
| one-line text | `theme::line_edit` |
| a row with words and buttons | `theme::Room`: the buttons are measured and the words wrap in the width they leave. A button may never sit on top of text; when a row has many buttons (an item's count and equip), the name gets a line of its own above them |
| messages | "Saved to DM" and the like take the small line under the character's name for a few seconds; only refusals and roll results float above the bottom bar |
| headings | small grey capitals, space above, no rule |
| colours | black page, cards `#1C1C1E`, controls `#2C2C2E`; orange only for numbers that matter and for actions |
| spacing | 10 points between things, 14 inside cards |

The text face is Adwaita Sans (the Inter family, SIL Open Font License),
kept in `crates/dnd-mapview/assets/fonts/` with its licence and compiled into both apps; egui's
own fonts stay behind it for symbols and emoji. New screens should use
these parts rather than `egui::Button::new(..).min_size(..)` with their own
numbers.

## How it is put together

| file | role |
|------|------|
| `src/lib.rs` | `android_main` entry point; module list |
| `src/main.rs` | desktop entry point |
| `src/app.rs` | `PlayerApp`: screens, event pump, debounce + patch, dice |
| `src/client.rs` | background network thread (`ureq`), WebSocket listener (`tungstenite`), LAN scan |
| `src/store.rs` | `config.toml` and the offline cache |
| `src/ui/connect.rs` | find and join the DM |
| `src/ui/pick.rs` | the waiting room / character list |
| `src/ui/create.rs` | the character builder |
| `src/ui/sheet.rs` | the live sheet: stats, combat, items, notes, dice |
| `src/ui/spells.rs` | spells tab and the builder's spell section |
| `src/ui/map.rs` | the battle map |
| `src/ui/browse.rs` | Browse: read every race, class, background, feat and spell |
| `src/ui/shelf.rs` | characters built on this device, and the homebrew list |
| `src/homebrew.rs` | homebrew TOML kept on the device, added to the builder |
| `android/` | Gradle shell: manifest, icon and `MainActivity.java`; `jniLibs/` is filled by cargo-ndk |

Android specifics: the app is a `cdylib` named `libdnd_player.so` loaded by
`MainActivity`, a subclass of `android.app.NativeActivity`
(`android.app.lib_name = dnd_player`). The Rust side asks for the file picker
by writing `import.request` into the app's files folder; `MainActivity` sees
it, opens the picker and copies the picked `.toml` files (or the `.toml`
files in a `.zip`) into `files/homebrew/`. The
manifest allows cleartext HTTP because the DM server is plain `http://` on
the LAN. Known rough edge: Android's software keyboard works with egui but
some keyboards only deliver Latin characters; the scan button exists so you
rarely need to type an address.
