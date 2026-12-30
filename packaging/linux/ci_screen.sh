#!/bin/sh
# 屏幕读题 in CI: a debug lumi reads, fills and submits a made-up exam page in Chrome.
# usage: ci_screen.sh <debug lumi> <out dir>
# Runs in Xvfb with its own D-Bus session and AT-SPI bus; accessibility is switched on only in
# that session (the browser exposes the page to AT-SPI only when it sees an AT).
set -eu
LUMI=$(readlink -f "$1")
OUT=$(mkdir -p "$2" && readlink -f "$2")
HERE=$(dirname "$(readlink -f "$0")")
export GNOME_ACCESSIBILITY=1 ACCESSIBILITY_ENABLED=1 NO_AT_BRIDGE=0
xvfb-run -a -s "-screen 0 1440x1000x24" dbus-run-session -- sh -c '
    /usr/libexec/at-spi-bus-launcher --launch-immediately &
    sleep 2
    gsettings set org.gnome.desktop.interface toolkit-accessibility true 2>/dev/null || true
    status=0
    for mode in "" --paged --partial --blocks; do
        python3 "$0/../screen_e2e.py" "$1" "$2" $mode || status=1
        import -window root "$2/screen${mode}.png" 2>/dev/null || true
    done
    exit $status
' "$HERE" "$LUMI" "$OUT"
