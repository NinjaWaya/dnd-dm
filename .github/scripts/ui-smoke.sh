#!/usr/bin/env bash
# UI smoke test, run by the "UI smoke test" job of the PR checks on a virtual
# screen (Xvfb, software OpenGL):
#
#   xvfb-run -a -s "-screen 0 1920x1080x24" .github/scripts/ui-smoke.sh \
#       <dnd-dm> <dnd-player> <player demo> <folder for the pictures>
#
# Opens every tab of the DM app (on the newest campaign in
# crates/dnd-core/tests/saves), each character sub-tab, the player app's
# start screen and every builder tab, and every tab of the player demo, each
# in its picture-taking mode (DND_DM_SHOT / DND_PLAYER_SHOT: draw, save a BMP,
# exit; see docs/DEVELOPING.md). Fails when an app crashes, hangs or draws a
# blank window. Each picture is kept as a PNG, with the app's output, so a
# reviewer can see what a PR changed on screen. Needs ImageMagick 6 or 7.
set -euo pipefail
[ $# -eq 4 ] || { sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
dm="$(realpath "$1")"; player="$(realpath "$2")"; demo="$(realpath "$3")"
mkdir -p "$4"; out="$(realpath "$4")"
cd "$(git rev-parse --show-toplevel)"

if command -v magick >/dev/null; then im=(magick); id=(magick identify); else im=(convert); id=(identify); fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fixture="$(find crates/dnd-core/tests/saves -mindepth 1 -maxdepth 1 -type d | sort | tail -n1)"
[ -f "$fixture/campaign.toml" ] || { echo "no campaign in crates/dnd-core/tests/saves" >&2; exit 1; }
cp -r "$fixture" "$work/campaign"

# every app reads the repo's content/ and dnd-dm.toml; the DM app never saves
# in picture-taking mode, and a copy of the campaign is used anyway
export DND_DM_HOME="$PWD" LIBGL_ALWAYS_SOFTWARE=1
failed=()

# shot <name> [VAR=value ...] <program>
shot() {
    local name="$1"; shift
    local bmp="$work/$name.bmp" log="$out/$name.log" status=0
    timeout 180 env DND_DM_SHOT="$bmp" DND_PLAYER_SHOT="$bmp" "$@" > "$log" 2>&1 || status=$?
    if [ "$status" = 124 ]; then
        failed+=("$name: no picture after 180 s (hung?)")
    elif [ "$status" != 0 ]; then
        failed+=("$name: exited with status $status (see $name.log)")
    elif [ ! -s "$bmp" ]; then
        failed+=("$name: exited without saving a picture (see $name.log)")
    else
        # a crashed or never-drawn window comes out a single colour
        local spread
        spread="$("${id[@]}" -format '%[fx:standard_deviation]' "$bmp")"
        "${im[@]}" "$bmp" "$out/$name.png"
        if awk -v s="$spread" 'BEGIN { exit !(s < 0.01) }'; then
            failed+=("$name: the window is blank (colour spread $spread)")
        else
            echo "ok    $name ($spread)"
            return
        fi
    fi
    echo "FAIL  $name"
}

for view in dashboard content characters encounter map campaign; do
    shot "dm-$view" DND_DM_CAMPAIGN="$work/campaign" DND_DM_VIEW="$view" "$dm"
done
for tab in build sheet inventory spells modifiers notes; do
    shot "dm-character-$tab" DND_DM_CAMPAIGN="$work/campaign" DND_DM_VIEW=characters DND_DM_SELECT=thia DND_DM_CHAR_TAB="$tab" "$dm"
done

shot player-start DND_PLAYER_DATA="$work/player-start" "$player"
for tab in Background Race Class Stats Spells Gear Finish; do
    shot "player-builder-$tab" DND_PLAYER_DATA="$work/player-builder-$tab" DND_PLAYER_CREATE=elf,wizard,acolyte DND_PLAYER_CREATE_TAB="$tab" "$player"
done
for tab in sheet combat spells items notes map dice settings; do
    shot "player-demo-$tab" DND_PLAYER_TAB="$tab" "$demo"
done

if [ "${#failed[@]}" -gt 0 ]; then
    for f in "${failed[@]}"; do echo "::error::UI smoke test: $f"; done
    exit 1
fi
echo "UI smoke test: all $(find "$out" -name '*.png' | wc -l) pictures ok"
