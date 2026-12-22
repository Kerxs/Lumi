#!/bin/sh
# CI (macOS job): the release disk image: contents, signature, both architectures, the command line
# with its key file, the window (screenshot). In a temporary home.
#   sh packaging/macos/ci_smoke.sh <Lumi-macOS-universal-*.dmg> <work folder>
set -eu
W=$2
rm -rf "$W"
mkdir -p "$W/home" "$W/mnt"
fail() { echo "FAILED: $*" >&2; exit 1; }
hdiutil attach -nobrowse -readonly -mountpoint "$W/mnt" "$1" > /dev/null
[ -L "$W/mnt/Applications" ] || fail "no Applications link"
cp -R "$W/mnt/Lumi.app" "$W/Lumi.app"
hdiutil detach "$W/mnt" > /dev/null

codesign --verify --strict --verbose=2 "$W/Lumi.app" || fail "signature"
plutil -lint "$W/Lumi.app/Contents/Info.plist"
LUMI="$W/Lumi.app/Contents/MacOS/lumi"
[ "$(lipo -archs "$LUMI" | tr ' ' '\n' | sort | tr '\n' ' ')" = "arm64 x86_64 " ] || fail "architectures: $(lipo -archs "$LUMI")"
# nothing outside macOS itself is linked
otool -L "$LUMI" | tail -n +2 | grep -vE '^\s+(/usr/lib/|/System/Library/)|architecture' && fail "foreign library"

export HOME="$W/home" XXTPLUS_TELEMETRY_URL=off XXTPLUS_HOTFIX=off
DATA="$HOME/Library/Application Support/Lumi"
for arch in arm64 x86_64; do
    OUT=$(XXTPLUS_DATA_KEY=$(printf '%064d' 0) arch -$arch "$LUMI" --selftest) || fail "selftest $arch: $OUT"
    echo "$arch $OUT"
    case "$OUT" in *FAILED*) fail "selftest $arch" ;; esac
done
"$LUMI" --cli set common.password ci-secret-pw
[ "$(stat -f %Lp "$DATA/data.key")" = 600 ] || fail "data.key mode"
[ "$(stat -f %Lp "$DATA")" = 700 ] || fail "data folder mode"
grep -q "ci-secret-pw" "$DATA/config.ini" && fail "password saved in plain text"
grep -q "enc:v1:" "$DATA/config.ini" || fail "no encrypted value"

"$LUMI" > "$W/gui.log" 2>&1 &
pid=$!
sleep 15
screencapture -x "$W/window.png" || echo "no screenshot"
kill -0 $pid || { cat "$W/gui.log"; fail "the window process ended"; }
# a second start only asks the first to show itself
"$LUMI" & second=$!
sleep 3
kill -0 $second 2> /dev/null && fail "a second copy stays open"
kill $pid; wait $pid || true
cp "$DATA/gui.log" "$W/gui-app.log" 2> /dev/null || true
grep -qi "panic" "$W/gui.log" "$W/gui-app.log" && fail "panic in the window"
echo "smoke test ok"
