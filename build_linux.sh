#!/bin/sh
# Builds the Linux release (x86_64): dist/Lumi-Linux-x86_64-<version>.tar.xz and the folder it is
# made from. Needs Rust (stable), the GTK / WebKitGTK development files for lumi-preview
# (Ubuntu: libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev), xz and the captcha model:
#   sh build_linux.sh [path/to/common_old.onnx]
# (default: $LUMI_OCR_MODEL, else ddddocr's common_old.onnx in .venv). Built on Ubuntu 22.04 the
# program runs on glibc 2.35 and newer (Ubuntu 22.04+, Debian 12+, current Fedora / Arch).
set -eu

ROOT=$(cd "$(dirname "$0")" && pwd)
RUST="$ROOT/rust"
VERSION=$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$RUST/Cargo.toml" | head -n 1)
[ -n "$VERSION" ] || { echo "No version in rust/Cargo.toml" >&2; exit 1; }
NAME="Lumi-Linux-x86_64-$VERSION"
OUT="$ROOT/dist/$NAME"

MODEL="${1:-${LUMI_OCR_MODEL:-}}"
if [ -z "$MODEL" ]; then
    MODEL=$(ls "$ROOT"/.venv/lib/python*/site-packages/ddddocr/common_old.onnx 2>/dev/null | head -n 1 || true)
fi
[ -f "$MODEL" ] || { echo "captcha model not found (pass the path to common_old.onnx)" >&2; exit 1; }

# panic locations name source files: no paths of this machine (user name) in the release
CARGO_HOME_DIR="${CARGO_HOME:-$HOME/.cargo}"
export RUSTFLAGS="--remap-path-prefix=$CARGO_HOME_DIR=cargo --remap-path-prefix=$RUST=xxtplus"
cargo build --release --manifest-path "$RUST/Cargo.toml" -p xxt-desktop -p xxt-preview
REL="$RUST/target/release"

rm -rf "$OUT" "$OUT.tar.xz"
mkdir -p "$OUT/ocr" "$OUT/icons"
cp "$REL/xxt-desktop" "$OUT/lumi"
cp "$REL/lumi-preview" "$OUT/lumi-preview"
xz -9e -T1 -c "$MODEL" > "$OUT/ocr/common_old.onnx.xz"
cp "$ROOT/packaging/linux/install.sh" "$ROOT/packaging/linux/lumi.desktop" "$OUT/"
cp "$RUST/crates/xxt-desktop/ui/assets/icon256.png" "$OUT/icons/lumi-256.png"
cp "$RUST/crates/xxt-desktop/ui/assets/icon32.png" "$OUT/icons/lumi-32.png"
cp "$ROOT/LICENSE" "$OUT/LICENSE.txt"
cp "$ROOT/THIRD_PARTY_NOTICES.md" "$ROOT/PRIVACY.md" "$OUT/"
printf '%s\n' "$VERSION" > "$OUT/VERSION"
cat > "$OUT/README.txt" <<TXT
Lumi 课光 $VERSION（Linux x86_64）

安装（只装给当前用户，不需要管理员）：
    sh install.sh
然后在应用菜单里打开，或在终端运行 lumi。

没有屏幕的电脑（服务器、AI 代理的虚拟机、SSH）用命令行：
    lumi --cli init       填写账号和密码
    lumi --cli courses    列出课程
    lumi --cli run --yes  开始运行
    lumi --cli help       全部命令

卸载：sh ~/.local/lib/lumi/install.sh --uninstall
项目主页：https://github.com/Kerxs/Lumi
TXT
chmod 755 "$OUT/lumi" "$OUT/lumi-preview" "$OUT/install.sh"

# the task process loads and uses every heavy part once (captcha model, AI client, TLS, fonts, crypto)
SELFTEST=$(XXTPLUS_TELEMETRY_URL=off XXTPLUS_NO_KEYRING=1 XXTPLUS_DATA_KEY=$(printf '%064d' 0) "$OUT/lumi" --selftest)
echo "$SELFTEST"
case "$SELFTEST" in *FAILED*) echo "self-test failed" >&2; exit 1 ;; esac

# reproducible archive: fixed owner, order and times
EPOCH="${SOURCE_DATE_EPOCH:-$(git -C "$ROOT" log -1 --format=%ct 2>/dev/null || date +%s)}"
XZ_OPT="-9e -T1" tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$EPOCH" \
    -C "$ROOT/dist" -cJf "$OUT.tar.xz" "$NAME"
ls -l "$OUT.tar.xz"
