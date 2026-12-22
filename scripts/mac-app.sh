#!/bin/sh
# Makes Zoomer.app out of a release build, for the kind of Mac this runs on:
#
#     scripts/mac-app.sh [FOLDER]     # target/Zoomer.app, or in FOLDER
#
# MUSIC=music puts the tracks of that folder inside. The app is signed ad hoc, without a
# certificate from Apple, so whoever downloads it has to allow it once under System Settings,
# Privacy & Security.
# ZOOMER_TRIAL=1 makes one that takes updates from a pretend release: see docs/BUILDING.md.
# To pack it: ditto -c -k --norsrc --noextattr --keepParent target/Zoomer.app Zoomer-mac.zip
set -eu
out=$(mkdir -p "${1:-$(dirname "$0")/../target}" && cd "${1:-$(dirname "$0")/../target}" && pwd)
[ -z "${MUSIC:-}" ] || MUSIC=$(cd "$MUSIC" && pwd)
cd "$(dirname "$0")/.."

# The program must not tell everybody the folders of whoever built it. In a folder of its own,
# as other flags would build everything anew each time.
build=${CARGO_TARGET_DIR:-target}/app
hide="-ffile-prefix-map=$HOME=/home"
# The oldest macOS it runs on. Without this the C libraries are made for the Mac that builds.
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
# SDL asks which macOS it is on with a function of clang's own library, which Rust leaves out.
asks=$(clang --print-runtime-dir)/libclang_rt.osx.a
CFLAGS="${CFLAGS:-} $hide" CXXFLAGS="${CXXFLAGS:-} $hide" OBJCFLAGS="${OBJCFLAGS:-} $hide" \
    RUSTFLAGS="--remap-path-prefix=$HOME=/home -Clink-arg=$asks" \
    cargo build --profile player --features "player${ZOOMER_TRIAL:+,trial}" --locked -p zoomer --target-dir "$build"
program=$build/player/zoomer
if strings -a "$program" | grep -q "$HOME"; then
    echo "The program has names of folders under $HOME in it." >&2
    exit 1
fi
version=$(cargo pkgid -p zoomer | sed 's/.*[#@]//')
oldest=$(otool -l "$program" | awk '$1 == "minos" { print $2; exit }')

# Put together somewhere else, so that a failure leaves the last good one alone.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
inside=$work/Zoomer.app/Contents
mkdir -p "$inside/MacOS" "$inside/Resources"
cp "$program" "$inside/MacOS/Zoomer"
cp crates/client/icon/icon.icns "$inside/Resources/Zoomer.icns"
[ -z "${MUSIC:-}" ] || cp -R "$MUSIC" "$inside/Resources/music"
cat > "$inside/Info.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Zoomer</string>
    <key>CFBundleDisplayName</key><string>Zoomer</string>
    <key>CFBundleIdentifier</key><string>game.zoomer.Zoomer</string>
    <key>CFBundleExecutable</key><string>Zoomer</string>
    <key>CFBundleIconFile</key><string>Zoomer</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>$oldest</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.racing-games</string>
    <key>LSSupportsGameMode</key><true/>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSMicrophoneUsageDescription</key><string>For talking to the other players. Zoomer only listens after you turn voice chat on.</string>
    <key>NSLocalNetworkUsageDescription</key><string>For playing on a server in your own network.</string>
</dict>
</plist>
END
plutil -lint -s "$inside/Info.plist"
xattr -cr "$work/Zoomer.app"
codesign --force --sign - "$work/Zoomer.app"
codesign --verify --strict "$work/Zoomer.app"
rm -rf "$out/Zoomer.app"
mv "$work/Zoomer.app" "$out/"
echo "$out/Zoomer.app, version $version, for macOS $oldest and later on $(uname -m)"
