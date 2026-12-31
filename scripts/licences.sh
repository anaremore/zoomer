#!/bin/sh
# Writes the licences of everything in the game or the server into FILE:
#
#     scripts/licences.sh client|server FILE
#
# Needs cargo-about (cargo install cargo-about --locked). It stops if a library has a licence
# that isn't in release/about.toml, or none.
set -eu
what=$1
out=$2
cd "$(dirname "$0")/.."

cargo about generate --locked --fail -c release/about.toml -m "crates/$what/Cargo.toml" -o "$out" release/licences.hbs

part() {
    printf '\n----------------------------------------------------------------------------------------\n%s\n\n' "$1" >> "$out"
    shift
    cat "$@" | tr -d '\r' >> "$out"
}

part "The Rust standard library: https://github.com/rust-lang/rust
Under the MIT License, as above, or the Apache License 2.0." /dev/null

# These aren't Rust, so cargo-about doesn't see them.
source_of() {
    version=$(sed -n "/^name = \"$1\"/{n;s/^version = \"\(.*\)\"/\1/p;}" Cargo.lock | tr -d '\r')
    ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"$1-$version" | head -n 1
}
aws=$(source_of aws-lc-sys)
part "AWS-LC, for encryption and signatures: https://github.com/aws/aws-lc" "$aws/aws-lc/LICENSE"
if [ "$what" = server ]; then
    part "musl, the C library in the server for Linux: https://musl.libc.org
Copyright (c) 2005-2020 Rich Felker, et al. Under the MIT License, as above." /dev/null
    exit 0
fi
opus=$(source_of opusic-sys)
part "Opus, for voice chat: https://opus-codec.org" "$opus/opus/COPYING"
part "What the lip sync model learned from: https://github.com/deanco-oy/oxivrm" crates/lipsync/THIRD-PARTY-NOTICES.md
sdl=$(source_of sdl3-src)/SDL
part "Simple DirectMedia Layer (SDL) 3, for the steering wheel and gamepads: https://libsdl.org" "$sdl/LICENSE.txt"
part "HIDAPI, a part of SDL: https://github.com/libusb/hidapi" "$sdl/src/hidapi/LICENSE-orig.txt"
part "Kanit, the typeface: https://github.com/cadsondemak/kanit" crates/client/src/fonts/Kanit-OFL.txt
part "The typefaces of the signs, all from https://github.com/google/fonts: Alfa Slab One, Bangers, Barlow Condensed,
Bungee, Gochi Hand, Limelight, Pacifico, Righteous, Rye, Saira Stencil One, Shrikhand and Tilt Neon" crates/client/src/fonts/Signs-OFL.txt
part "Fira Mono, a typeface that comes with Bevy: https://github.com/mozilla/Fira
Digitized data copyright (c) 2012-2015, The Mozilla Foundation and Telefonica S.A.
with Reserved Font Name Fira. Under the SIL Open Font License 1.1, as above." /dev/null
