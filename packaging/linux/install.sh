#!/bin/sh
# Lumi 课光 for Linux: installs for the current user only (no root, nothing outside your home).
#
#   sh install.sh                     install or update: ~/.local/lib/lumi, the `lumi` command in
#                                     ~/.local/bin, the menu entry and icon
#   sh install.sh --uninstall         remove the program (asks whether to delete account and settings)
#   sh install.sh --uninstall --remove-data   also delete account, settings, logs and the data key
#   sh install.sh --update --wait-pid <pid>   used by the app's own updater: waits for the app to
#                                     quit, replaces the files, starts the new version
set -eu

SRC=$(cd "$(dirname "$0")" && pwd)
abs_or() { case "${1:-}" in /*) printf '%s' "$1" ;; *) printf '%s' "$2" ;; esac; }
DATA_HOME=$(abs_or "${XDG_DATA_HOME:-}" "$HOME/.local/share")
CONFIG_HOME=$(abs_or "${XDG_CONFIG_HOME:-}" "$HOME/.config")
CACHE_HOME=$(abs_or "${XDG_CACHE_HOME:-}" "$HOME/.cache")
LIB="$HOME/.local/lib/lumi"
BIN="$HOME/.local/bin"
APPS="$DATA_HOME/applications"
ICONS="$DATA_HOME/icons/hicolor"
MARKER=".lumi-install"
FILES="lumi lumi-preview ocr install.sh lumi.desktop icons VERSION LICENSE.txt THIRD_PARTY_NOTICES.md PRIVACY.md README.txt"

say() { printf '%s\n' "$*"; }
quiet() { "$@" >/dev/null 2>&1 || true; }

running() {
    # a running copy of the installed program (the window or a task process)
    command -v pgrep >/dev/null 2>&1 && pgrep -u "$(id -u)" -f "^$LIB/lumi( |$)" >/dev/null 2>&1
}

copy_files() {
    if [ "$SRC" = "$LIB" ]; then
        return 0
    fi
    rm -rf "$LIB.new"
    mkdir -p "$LIB.new"
    for f in $FILES; do
        if [ -e "$SRC/$f" ]; then
            cp -R "$SRC/$f" "$LIB.new/"
        fi
    done
    chmod 755 "$LIB.new/lumi" "$LIB.new/lumi-preview" "$LIB.new/install.sh" 2>/dev/null || true
    cat "$SRC/VERSION" > "$LIB.new/$MARKER" 2>/dev/null || : > "$LIB.new/$MARKER"
    # whole folder swap: a failed copy never leaves half a program behind
    rm -rf "$LIB.old"
    if [ -d "$LIB" ]; then
        mv "$LIB" "$LIB.old"
    fi
    mkdir -p "$(dirname "$LIB")"
    mv "$LIB.new" "$LIB"
    rm -rf "$LIB.old"
}

menu_entry() {
    mkdir -p "$BIN" "$APPS" "$ICONS/256x256/apps" "$ICONS/32x32/apps"
    ln -sf "$LIB/lumi" "$BIN/lumi"
    sed "s|@EXEC@|$LIB/lumi|" "$LIB/lumi.desktop" > "$APPS/lumi.desktop"
    cp "$LIB/icons/lumi-256.png" "$ICONS/256x256/apps/lumi.png"
    cp "$LIB/icons/lumi-32.png" "$ICONS/32x32/apps/lumi.png"
    quiet update-desktop-database "$APPS"
    quiet gtk-update-icon-cache -q -t "$ICONS"
}

distro() {
    if [ -r /etc/os-release ]; then
        # shellcheck disable=SC1091
        . /etc/os-release
        printf '%s %s' "${ID:-}" "${ID_LIKE:-}"
    fi
}

check_system() {
    missing=""
    if ldd "$LIB/lumi" 2>/dev/null | grep -q "not found"; then
        missing="$missing 程序运行库"
        ldd "$LIB/lumi" | grep "not found" | sed 's/^/    /'
    fi
    if command -v ldconfig >/dev/null 2>&1 && ! ldconfig -p 2>/dev/null | grep -q "libxkbcommon-x11.so.0"; then
        missing="$missing 键盘库"
        say "注意：缺少 libxkbcommon-x11，窗口打不开（命令行 lumi --cli 不受影响）。"
    fi
    preview=1
    if ldd "$LIB/lumi-preview" 2>/dev/null | grep -q "not found"; then
        preview=0
    fi
    zh=1
    if command -v fc-list >/dev/null 2>&1 && [ -z "$(fc-list :lang=zh 2>/dev/null | head -n 1)" ]; then
        zh=0
    fi
    codec=1
    if command -v gst-inspect-1.0 >/dev/null 2>&1 && ! gst-inspect-1.0 avdec_h264 >/dev/null 2>&1; then
        codec=0
    fi
    if [ "$preview" = 1 ] && [ "$zh" = 1 ] && [ "$codec" = 1 ] && [ -z "$missing" ]; then
        return 0
    fi
    say ""
    if [ "$preview" = 0 ]; then say "注意：没有 WebKitGTK，视频预览不显示画面（任务不受影响）。"; fi
    if [ "$codec" = 0 ]; then say "注意：缺少 H.264 解码器，视频预览可能是黑的（任务不受影响）。"; fi
    if [ "$zh" = 0 ]; then say "注意：没有中文字体，界面文字会显示成方块。"; fi
    say "可以这样安装（需要管理员密码）："
    case " $(distro) " in
        *" ubuntu "*|*" debian "*|*" linuxmint "*|*" pop "*)
            say "    sudo apt install libxkbcommon-x11-0 libwebkit2gtk-4.1-0 gstreamer1.0-libav fonts-noto-cjk" ;;
        *" fedora "*|*" rhel "*|*" centos "*)
            say "    sudo dnf install libxkbcommon-x11 webkit2gtk4.1 gstreamer1-libav google-noto-sans-cjk-fonts" ;;
        *" arch "*|*" manjaro "*|*" endeavouros "*)
            say "    sudo pacman -S libxkbcommon-x11 webkit2gtk-4.1 gst-libav noto-fonts-cjk" ;;
        *" opensuse"*|*" suse "*)
            say "    sudo zypper install libxkbcommon-x11-0 libwebkit2gtk-4_1-0 gstreamer-plugins-libav noto-sans-cjk-fonts" ;;
        *)
            say "    libxkbcommon-x11、libwebkit2gtk-4.1、GStreamer 的 libav 插件、Noto CJK 中文字体" ;;
    esac
}

do_install() {
    copy_files
    menu_entry
    say "Lumi 课光 $(cat "$LIB/VERSION" 2>/dev/null || true) 已安装到 $LIB"
    case ":$PATH:" in
        *":$BIN:"*) say "在应用菜单里打开，或在终端运行 lumi（没有屏幕的电脑: lumi --cli help）" ;;
        *) say "在应用菜单里打开，或运行 $BIN/lumi（没有屏幕的电脑: $BIN/lumi --cli help）" ;;
    esac
    check_system
}

update() {
    pid="$1"
    i=0
    while [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null && [ "$i" -lt 120 ]; do
        sleep 0.5
        i=$((i + 1))
    done
    copy_files
    menu_entry
    if command -v setsid >/dev/null 2>&1; then
        setsid "$LIB/lumi" >/dev/null 2>&1 < /dev/null &
    else
        nohup "$LIB/lumi" >/dev/null 2>&1 < /dev/null &
    fi
}

uninstall() {
    remove_data="$1"
    if [ ! -f "$LIB/$MARKER" ]; then
        say "没有找到安装（$LIB）。"
        return 1
    fi
    if running; then
        say "Lumi 课光 仍在运行（包括正在运行的任务），请先退出后再卸载。"
        return 1
    fi
    if [ "$remove_data" = ask ]; then
        remove_data=no
        if [ -t 0 ]; then
            printf '同时删除账号、设置和日志吗？[y/N] '
            read -r answer || answer=""
            case "$answer" in y|Y|yes|YES) remove_data=yes ;; esac
        fi
    fi
    if [ "$(readlink "$BIN/lumi" 2>/dev/null || true)" = "$LIB/lumi" ]; then
        rm -f "$BIN/lumi"
    fi
    rm -f "$APPS/lumi.desktop" "$ICONS/256x256/apps/lumi.png" "$ICONS/32x32/apps/lumi.png"
    quiet update-desktop-database "$APPS"
    rm -rf "$LIB" "$LIB.new" "$LIB.old"
    if [ "$remove_data" = yes ]; then
        rm -rf "$DATA_HOME/Lumi" "$CONFIG_HOME/Lumi" "$CACHE_HOME/Lumi"
        # the data key in the keyring (syskey.rs); without secret-tool it stays, unusable alone
        quiet secret-tool clear application lumi purpose data-key
        say "Lumi 课光 已卸载，账号和设置已删除。"
    else
        say "Lumi 课光 已卸载。账号和设置留在 $DATA_HOME/Lumi，重新安装后继续使用。"
    fi
}

case "${1:-}" in
    "") do_install ;;
    --uninstall)
        case "${2:-}" in
            --remove-data) uninstall yes ;;
            "") uninstall ask ;;
            *) say "用法: sh install.sh [--uninstall [--remove-data]]"; exit 2 ;;
        esac ;;
    --update)
        if [ "${2:-}" = "--wait-pid" ]; then update "${3:-}"; else update ""; fi ;;
    -h|--help) sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//' ;;
    *) say "用法: sh install.sh [--uninstall [--remove-data]]"; exit 2 ;;
esac
