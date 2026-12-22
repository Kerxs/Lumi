#!/bin/sh
# Builds the iOS app on a Mac with Xcode 26 (iOS 26 SDK) and Rust:
#   sh build_ios.sh path/to/common_old.onnx          dist/Lumi-iOS-<version>-unsigned.ipa
#   sh build_ios.sh path/to/common_old.onnx --core   only the core: then use Xcode (ios/README.md)
#   sh build_ios.sh path/to/common_old.onnx --test   UI tests in a simulator, against the mock server
# The package is not signed: the user signs it with their own Apple ID.
set -eu

ROOT=$(cd "$(dirname "$0")" && pwd)
RUST="$ROOT/rust"
IOS="$ROOT/ios"
VERSION=$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$RUST/Cargo.toml" | head -n 1)
[ -n "$VERSION" ] || { echo "No version in rust/Cargo.toml" >&2; exit 1; }
grep -q "LUMI_VERSION = \"$VERSION\"" "$IOS/Lumi.xcodeproj/project.pbxproj" || { echo "The Xcode project does not say $VERSION" >&2; exit 1; }
MODEL="${1:-}"
MODE="${2:-}"
[ -f "$MODEL" ] || { echo "captcha model not found (pass the path to common_old.onnx)" >&2; exit 1; }

export IPHONEOS_DEPLOYMENT_TARGET=17.0
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$RUST=xxtplus"
core() { # <Rust target> <folder>
    rustup target add "$1"
    cargo build --release --manifest-path "$RUST/Cargo.toml" -p xxt-ffi --target "$1"
    mkdir -p "$IOS/core/$2"
    cp "$RUST/target/$1/release/liblumi_core.a" "$IOS/core/$2/"
}
mkdir -p "$IOS/core"
xz -9e -T1 -c "$MODEL" > "$IOS/core/common_old.onnx.xz"

if [ "$MODE" = "--test" ]; then
    # the core then knows the test origin (debug builds only)
    export CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true
    core aarch64-apple-ios-sim iphonesimulator
    unset CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS
    env -u RUSTFLAGS cargo build --manifest-path "$RUST/Cargo.toml" -p xxt-core --example mock_server
    W="$IOS/build/test"
    rm -rf "$W"
    mkdir -p "$W"
    mkfifo "$W/mock.in"
    "$RUST/target/debug/examples/mock_server" < "$W/mock.in" > "$W/mock.txt" &
    exec 3> "$W/mock.in" # it ends when this closes
    i=0
    until grep -q PORT "$W/mock.txt" || [ "$i" -gt 50 ]; do sleep 0.2; i=$((i + 1)); done
    PORT=$(sed -n 's/PORT //p' "$W/mock.txt")
    [ -n "$PORT" ] || { echo "the mock server did not start" >&2; exit 1; }
    DEVICE="${LUMI_SIMULATOR:-$(xcrun simctl list devices available | sed -n 's/^ *\(iPhone[^(]*[^( ]\) (.*/\1/p' | tail -n 1)}"
    echo "simulator: $DEVICE"
    TEST_RUNNER_LUMI_TEST_ORIGIN="http://127.0.0.1:$PORT" xcodebuild test -project "$IOS/Lumi.xcodeproj" -scheme Lumi \
        -destination "platform=iOS Simulator,name=$DEVICE" -derivedDataPath "$IOS/build/derived" \
        -resultBundlePath "$W/result.xcresult" ARCHS=arm64
    exec 3>&-
    exit 0
fi

core aarch64-apple-ios iphoneos
if [ "$MODE" = "--core" ]; then
    core aarch64-apple-ios-sim iphonesimulator
    echo "Ready: open ios/Lumi.xcodeproj in Xcode."
    exit 0
fi

WORK="$IOS/build/release"
IPA="$ROOT/dist/Lumi-iOS-$VERSION-unsigned.ipa"
rm -rf "$WORK" "$IPA"
xcodebuild build -project "$IOS/Lumi.xcodeproj" -target Lumi -configuration Release -sdk iphoneos \
    SYMROOT="$WORK/sym" OBJROOT="$WORK/obj" CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY=
APP="$WORK/sym/Release-iphoneos/Lumi.app"
strip -x "$APP/Lumi"
[ "$(lipo -archs "$APP/Lumi")" = arm64 ] || { echo "not an arm64 program" >&2; exit 1; }
for f in config_template.ini common_old.onnx.xz Info.plist Assets.car; do
    [ -f "$APP/$f" ] || { echo "missing in the app: $f" >&2; exit 1; }
done
mkdir -p "$WORK/Payload" "$ROOT/dist"
cp -R "$APP" "$WORK/Payload/"
cp "$ROOT/LICENSE" "$ROOT/THIRD_PARTY_NOTICES.md" "$ROOT/PRIVACY.md" "$WORK/Payload/Lumi.app/"
(cd "$WORK" && zip -qry -9 "$IPA" Payload)
ls -l "$IPA"
