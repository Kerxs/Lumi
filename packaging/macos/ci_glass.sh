#!/bin/sh
# CI: 液态玻璃 in the window of the release disk image, as screenshots: the system's own glass on macOS 26,
# the app's before that. In a temporary home.
#   sh packaging/macos/ci_glass.sh <Lumi-macOS-universal-*.dmg> <work folder>
set -eu
W=$2
rm -rf "$W"
mkdir -p "$W/home" "$W/mnt"
fail() { echo "FAILED: $*" >&2; exit 1; }
hdiutil attach -nobrowse -readonly -mountpoint "$W/mnt" "$1" > /dev/null
cp -R "$W/mnt/Lumi.app" "$W/Lumi.app"
hdiutil detach "$W/mnt" > /dev/null
export HOME="$W/home" XXTPLUS_TELEMETRY_URL=off XXTPLUS_HOTFIX=off XXTPLUS_UPDATE_CHECK=0
sw_vers

look() { # <picture> <steps after the page is open>
    # the last step, a picture by the app itself, says that the others are done: these machines are slow
    XXTPLUS_SNAPSHOT_DIR="$W" \
        XXTPLUS_UI_SCRIPT="wait=6000;guide-close;page=settings;section=look;wait=2500;scroll=-300;$2;wait=2500;snap=$1-app.png" \
        "$W/Lumi.app/Contents/MacOS/lumi" > "$W/$1.log" 2>&1 &
    pid=$!
    n=0
    while [ ! -s "$W/$1-app.png" ] && [ $n -lt 90 ]; do sleep 1; n=$((n + 1)); done
    sleep 3
    screencapture -x "$W/$1.png" || echo "no screenshot"
    [ -s "$W/$1-app.png" ] || fail "the steps did not end"
    kill -0 $pid || { cat "$W/$1.log"; fail "the window process ended"; }
    kill $pid
    wait $pid || true
    grep -qi "panic" "$W/$1.log" && fail "panic in the window"
    return 0
}
look glass-title "pref=ui/glass:ultra;pref=ui/glassPanes:true"
# the level that was saved, and round corners, from the first frame on
look glass-saved "wait=1000"
look glass-dialog "dialog=close"
look glass-light "theme=light;wait=1000;dialog=close"
cp "$HOME/Library/Application Support/Lumi/gui.log" "$W/gui.log"
grep "startup" "$W/gui.log"
grep -q "no graphics card" "$W/gui.log" && fail "no glass: no graphics card, or the start-up steps ran before the window was there"
if [ "$(sw_vers -productVersion | cut -d. -f1)" -ge 26 ]; then
    swift "$(dirname "$0")/glass_probe.swift" > "$W/probe.log" 2>&1 & probe=$!
    sleep 35
    screencapture -x "$W/probe.png" || echo "no screenshot"
    kill $probe 2> /dev/null || true
fi
echo "glass ok"
