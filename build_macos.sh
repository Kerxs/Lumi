#!/bin/sh
# Builds the macOS release: dist/Lumi-macOS-universal-<version>.dmg (Apple silicon + Intel,
# macOS 11+). Runs on a Mac with Xcode's command line tools and Rust (both apple-darwin targets):
#   sh build_macos.sh path/to/common_old.onnx
# The app is signed ad hoc: no Apple certificate is used, so macOS asks once before opening it.
set -eu

ROOT=$(cd "$(dirname "$0")" && pwd)
RUST="$ROOT/rust"
VERSION=$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$RUST/Cargo.toml" | head -n 1)
[ -n "$VERSION" ] || { echo "No version in rust/Cargo.toml" >&2; exit 1; }
MODEL="${1:-${LUMI_OCR_MODEL:-}}"
[ -f "$MODEL" ] || { echo "captcha model not found (pass the path to common_old.onnx)" >&2; exit 1; }

export MACOSX_DEPLOYMENT_TARGET=11.0
CARGO_HOME_DIR="${CARGO_HOME:-$HOME/.cargo}"
export RUSTFLAGS="--remap-path-prefix=$CARGO_HOME_DIR=cargo --remap-path-prefix=$RUST=xxtplus"
for arch in aarch64 x86_64; do
    cargo build --release --manifest-path "$RUST/Cargo.toml" -p xxt-desktop --target $arch-apple-darwin
done

DMG="$ROOT/dist/Lumi-macOS-universal-$VERSION.dmg"
WORK="$ROOT/dist/macos"
APP="$WORK/Lumi.app"
rm -rf "$WORK" "$DMG"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/ocr"
lipo -create -output "$APP/Contents/MacOS/lumi" \
    "$RUST/target/aarch64-apple-darwin/release/xxt-desktop" "$RUST/target/x86_64-apple-darwin/release/xxt-desktop"
chmod 755 "$APP/Contents/MacOS/lumi"
xz -9e -T1 -c "$MODEL" > "$APP/Contents/Resources/ocr/common_old.onnx.xz"
# Info.plist versions are numbers only: 1.2.0-Beta4 -> 1.2.0
sed "s/@SHORT@/${VERSION%%-*}/g" "$ROOT/packaging/macos/Info.plist" > "$APP/Contents/Info.plist"
cp "$ROOT/LICENSE" "$ROOT/THIRD_PARTY_NOTICES.md" "$ROOT/PRIVACY.md" "$APP/Contents/Resources/"

ICONS="$WORK/Lumi.iconset"
mkdir -p "$ICONS"
for s in 16 32 128 256 512; do
    sips -z $s $s "$ROOT/assets/lumi.png" --out "$ICONS/icon_${s}x$s.png" > /dev/null
    sips -z $((s * 2)) $((s * 2)) "$ROOT/assets/lumi.png" --out "$ICONS/icon_${s}x$s@2x.png" > /dev/null
done
iconutil -c icns "$ICONS" -o "$APP/Contents/Resources/Lumi.icns"
rm -rf "$ICONS"

codesign --force --sign - "$APP"
codesign --verify --strict "$APP"

SELFTEST=$(XXTPLUS_TELEMETRY_URL=off XXTPLUS_DATA_KEY=$(printf '%064d' 0) "$APP/Contents/MacOS/lumi" --selftest)
echo "$SELFTEST"
case "$SELFTEST" in *FAILED*) echo "self-test failed" >&2; exit 1 ;; esac

cp "$ROOT/packaging/macos/README.txt" "$WORK/安装说明.txt"
ln -s /Applications "$WORK/Applications"
hdiutil create -volname Lumi -srcfolder "$WORK" -format ULMO -ov "$DMG"
ls -l "$DMG"
