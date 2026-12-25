#!/bin/sh
# CI (Linux job): the release archive in a temporary home: install, no-display message, command
# line with the key file and with a keyring, the window in Xvfb (screenshot), uninstall.
#   sh packaging/linux/ci_smoke.sh <Lumi-Linux-x86_64-*.tar.xz> <work folder>
set -eu
TAR=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
W=$2
rm -rf "$W"
mkdir -p "$W/home" "$W/run"
chmod 700 "$W/run"
export HOME="$W/home" XDG_RUNTIME_DIR="$W/run"
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME || true
export XXTPLUS_TELEMETRY_URL=off XXTPLUS_HOTFIX=off
LUMI="$HOME/.local/bin/lumi"
DATA="$HOME/.local/share/Lumi"
fail() { echo "FAILED: $*" >&2; exit 1; }

tar -xJf "$TAR" -C "$W"
sh "$W"/Lumi-Linux-x86_64-*/install.sh | tee "$W/install.log"
[ -x "$LUMI" ] || fail "no lumi command"
[ -f "$HOME/.local/share/applications/lumi.desktop" ] || fail "no menu entry"
grep -q "Exec=$HOME/.local/lib/lumi/lumi" "$HOME/.local/share/applications/lumi.desktop" || fail "menu entry Exec"
[ -f "$HOME/.local/lib/lumi/.lumi-install" ] || fail "no install marker"

# no screen: a clear message and exit code 2
code=0
env -u DISPLAY -u WAYLAND_DISPLAY "$LUMI" > "$W/nodisplay.log" 2>&1 || code=$?
[ "$code" = 2 ] || fail "no-display exit code $code"
grep -q -- "--cli" "$W/nodisplay.log" || fail "no-display message"

# command line without a keyring: data.key (0600), secrets encrypted
XXTPLUS_NO_KEYRING=1 "$LUMI" --cli set common.password ci-secret-pw
XXTPLUS_NO_KEYRING=1 "$LUMI" --cli set common.course_list 100
[ "$(stat -c %a "$DATA/data.key")" = 600 ] || fail "data.key mode"
[ "$(stat -c %a "$DATA")" = 700 ] || fail "data folder mode"
grep -q "ci-secret-pw" "$DATA/config.ini" && fail "password saved in plain text"
grep -q "enc:v1:" "$DATA/config.ini" || fail "no encrypted value"
XXTPLUS_NO_KEYRING=1 "$LUMI" --cli show | grep -q "password = \*\*\*\*\*\*" || fail "show hides the password"
"$LUMI" --cli show | grep -q "course_list = 100" || fail "later starts use data.key"

# with a keyring (gnome-keyring in its own D-Bus session): the key goes there, no data.key
dbus-run-session -- sh -c '
    printf pw | gnome-keyring-daemon --unlock --components=secrets > /dev/null
    "$0" --cli --data "$1/kr" set common.password kr-secret
    secret-tool lookup application lumi purpose data-key | grep -q . || { echo "FAILED: no key in the keyring" >&2; exit 1; }
    [ ! -e "$1/kr/data.key" ] || { echo "FAILED: data.key next to a keyring" >&2; exit 1; }
    "$0" --cli --data "$1/kr" show | grep -q "password = \*\*\*\*\*\*" || exit 1
' "$LUMI" "$W" > "$W/keyring.log" 2>&1 || { cat "$W/keyring.log"; fail "keyring"; }

# the window in Xvfb: it starts, stays up, a screenshot
xvfb-run -a -s "-screen 0 1440x900x24" sh -c '
    "$0" > "$1/gui.log" 2>&1 &
    pid=$!
    sleep 15
    import -window root "$1/window.png"
    kill -0 $pid || { echo "FAILED: the window process ended" >&2; exit 1; }
    kill $pid; wait $pid || true
' "$LUMI" "$W" || { cat "$W/gui.log"; fail "window"; }
grep -qi "panic" "$W/gui.log" && { cat "$W/gui.log"; fail "panic in the window"; }
cp "$DATA/gui.log" "$W/gui-app.log" 2>/dev/null || true
# the first window fits the screen (xxt-desktop/src/adaptive.rs)
grep -q "window 960x640 on a screen of 1440x900" "$W/gui-app.log" || { cat "$W/gui-app.log"; fail "window size"; }

# uninstall with the data
sh "$HOME/.local/lib/lumi/install.sh" --uninstall --remove-data
[ ! -e "$HOME/.local/lib/lumi" ] || fail "program left"
[ ! -e "$LUMI" ] || fail "command left"
[ ! -e "$DATA" ] || fail "data left"
[ ! -e "$HOME/.local/share/applications/lumi.desktop" ] || fail "menu entry left"
echo "smoke test ok"
