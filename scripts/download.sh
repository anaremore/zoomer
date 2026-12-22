#!/bin/sh
# Makes what people download, for the kind of computer this runs on, in target/download:
#
#     scripts/download.sh
#
# Windows (in Git Bash): a zip with Zoomer.exe. Mac: a zip with Zoomer.app.
# Linux: the server. It stops if a program needs a library that a clean computer
# doesn't have, or names the folders of whoever built it.
# Needs what building the game needs, and cargo-about for the licences.
set -eu
cd "$(dirname "$0")/.."
root=$PWD
out=$root/target/download
version=$(cargo pkgid -p zoomer | sed 's/.*[#@]//')
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
mkdir -p "$out"

fail() {
    echo "$1" >&2
    exit 1
}

papers() {
    cp LICENSE "$1/LICENSE.txt"
    sh scripts/licences.sh "$2" "$1/Licences of libraries.txt"
}

case $(uname -s) in
MINGW* | MSYS*)
    # In a folder of its own, as other flags would build everything anew each time.
    build=$root/target/app
    home=$(cygpath -w "$HOME")
    here=$(cygpath -w "$root")
    cargo=$(cygpath -w "${CARGO_HOME:-$HOME/.cargo}")
    # The last that fits counts.
    CARGO_ENCODED_RUSTFLAGS=$(printf '%s\037%s\037%s\037%s' '-Ctarget-feature=+crt-static' \
        "--remap-path-prefix=$home=home" "--remap-path-prefix=$cargo=cargo" "--remap-path-prefix=$here=zoomer")
    export CARGO_ENCODED_RUSTFLAGS
    # The same for C and C++.
    export CL="/d1trimfile:$here\\ /d1trimfile:$cargo\\ ${CL:-}"
    # With a target the flags are not used for what only runs while building.
    target=x86_64-pc-windows-msvc
    cargo build --profile player --features player --locked -p zoomer --target $target \
        --target-dir "$(cygpath -w "$build")"
    program=$build/$target/player/zoomer.exe

    python=$(command -v python || command -v python3) || fail "Python is needed to check the program."
    "$python" -I scripts/check_exe.py "$(cygpath -w "$program")" "$home" "$here" "$cargo"

    folder=$work/Zoomer
    mkdir "$folder"
    cp "$program" "$folder/Zoomer.exe"
    cp "release/Read me first.txt" "$folder/"
    papers "$folder" client
    name=Zoomer-$version-windows-x64.zip
    rm -f "${out:?}/${name:?}"
    # The tar of Windows, which can write zips. The one of Git can't.
    (cd "$work" && "$(cygpath -S)/tar.exe" -a -c -f "$(cygpath -w "$out/$name")" Zoomer)
    ;;
Darwin)
    [ "$(uname -m)" = arm64 ] || fail "The download is for Apple silicon."
    folder=$work/Zoomer
    mkdir "$folder"
    sh scripts/mac-app.sh "$folder"
    # Only what macOS itself has.
    if otool -L "$folder/Zoomer.app/Contents/MacOS/Zoomer" | tail -n +2 | grep -vE '^[[:space:]]+(/usr/lib/|/System/Library/)'; then
        fail "The program needs the libraries above, which not every Mac has."
    fi
    cp "release/Read me first.txt" "$folder/"
    papers "$folder" client
    name=Zoomer-$version-mac-apple-silicon.zip
    rm -f "${out:?}/${name:?}"
    ditto -c -k --keepParent "$folder" "$out/$name"
    ;;
Linux)
    build=$root/target/app
    hide="-ffile-prefix-map=$HOME=/home -ffile-prefix-map=$root=/zoomer"
    CFLAGS="${CFLAGS:-} $hide" CXXFLAGS="${CXXFLAGS:-} $hide" \
        RUSTFLAGS="--remap-path-prefix=$HOME=/home --remap-path-prefix=$root=/zoomer" \
        cargo build --profile player --locked -p server --target-dir "$build"
    program=$build/player/zoomer-server
    if strings -a "$program" | grep -F -e "$HOME" -e "$root"; then
        fail "The program names the folders above."
    fi
    folder=zoomer-server-$version-linux-$(uname -m)
    mkdir "$work/$folder"
    cp "$program" "$work/$folder/"
    papers "$work/$folder" server
    name=$folder.tar.gz
    tar -C "$work" -czf "$out/$name" --owner=0 --group=0 "$folder"
    ;;
*) fail "No downloads for this system." ;;
esac

ls -l "$out/$name"
