#!/bin/sh
# Makes what people download, for the kind of computer this runs on, in target/download:
#
#     scripts/download.sh [game|server]     # both, if you don't say which
#
# Windows (in Git Bash) and Mac: a zip each. Linux: a tar.gz each. It stops if a program needs
# a library that a clean computer doesn't have, or names the folders of whoever built it.
# Needs what building the game needs, and cargo-about for the licences. The server for Linux
# also needs musl-gcc (musl-tools). The names are the same in every release, and each has one folder
# inside, Zoomer or Zoomer-server, with nothing of the player's in it: a newer one can take its place.
# scripts/smoke.sh then tries what came out.
set -eu
cd "$(dirname "$0")/.."
root=$PWD
which=${1:-game server}
out=$root/target/download
# In a folder of its own, as other flags would build everything anew each time.
build=$root/target/app
ZOOMER_COMMIT=${ZOOMER_COMMIT:-$(git rev-parse HEAD)$([ -z "$(git status --porcelain)" ] || echo -changed)}
export ZOOMER_COMMIT
# ZOOMER_TRIAL=1 makes copies that take updates from a pretend release: see docs/BUILDING.md.
trial=${ZOOMER_TRIAL:+,trial}
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
mkdir -p "$out"

fail() {
    echo "$1" >&2
    exit 1
}

papers() {
    cp LICENSE "$1/LICENSE.txt"
    cp "release/Read me first, $2.txt" "$1/Read me first.txt"
    sh scripts/licences.sh "$2" "$1/Licences of libraries.txt"
}

windows() {
    home=$(cygpath -w "$HOME")
    here=$(cygpath -w "$root")
    cargo=$(cygpath -w "${CARGO_HOME:-$HOME/.cargo}")
    # The last that fits counts. The number has Windows look for the libraries it needs only among its own,
    # and not first next to the program. With a slash, Git Bash would take that flag for a file.
    CARGO_ENCODED_RUSTFLAGS=$(printf '%s\037%s\037%s\037%s\037%s' '-Ctarget-feature=+crt-static' \
        '-Clink-arg=-DEPENDENTLOADFLAG:0x800' \
        "--remap-path-prefix=$home=home" "--remap-path-prefix=$cargo=cargo" "--remap-path-prefix=$here=zoomer")
    export CARGO_ENCODED_RUSTFLAGS
    # The same for C and C++. AWS-LC uses the short names of folders, such as CARGO~1.
    export CL="/d1trimfile:$here\\ /d1trimfile:$cargo\\ /d1trimfile:$(cygpath -d "$cargo")\\ ${CL:-}"
    # With a target the flags are not used for what only runs while building.
    target=x86_64-pc-windows-msvc
    folder=$work/$start
    mkdir "$folder"
    if [ "$1" = game ]; then
        set -- zoomer "$folder/Zoomer.exe" --features "player$trial"
        kind=window
    else
        set -- server "$folder/zoomer-server.exe" ${trial:+--features trial}
        kind=console
    fi
    package=$1 program=$2
    shift 2
    cargo build --profile player "$@" --locked -p "$package" --target $target --target-dir "$(cygpath -w "$build")"
    cp "$build/$target/player/$(basename "$program" | tr Z z)" "$program"
    python=$(command -v python || command -v python3) || fail "Python is needed to check the program."
    "$python" -I scripts/check_exe.py $kind "$(cygpath -w "$program")" "$home" "$(cygpath -d "$home")" "$here" "$cargo"
}

mac() {
    [ "$(uname -m)" = arm64 ] || fail "The download is for Apple silicon."
    # The oldest macOS both run on.
    export MACOSX_DEPLOYMENT_TARGET=11.0
    folder=$work/$start
    mkdir "$folder"
    if [ "$1" = game ]; then
        CARGO_TARGET_DIR=$root/target sh scripts/mac-app.sh "$folder"
        program=$folder/Zoomer.app/Contents/MacOS/Zoomer
    else
        hide="-ffile-prefix-map=$HOME=/home"
        CFLAGS="${CFLAGS:-} $hide" RUSTFLAGS="--remap-path-prefix=$HOME=/home" \
            cargo build --profile player ${trial:+--features trial} --locked -p server --target-dir "$build"
        program=$folder/zoomer-server
        cp "$build/player/zoomer-server" "$program"
        # Apple silicon runs nothing without a signature, even if it is nobody's.
        codesign --force --sign - "$program"
        if strings -a "$program" | grep -F "$HOME"; then fail "The program names the folders above."; fi
    fi
    # Only what macOS itself has.
    if otool -L "$program" | tail -n +2 | grep -vE '^[[:space:]]+(/usr/lib/|/System/Library/)'; then
        fail "The program needs the libraries above, which not every Mac has."
    fi
}

linux() {
    folder=$work/$start
    mkdir "$folder"
    hide="-ffile-prefix-map=$HOME=/home -ffile-prefix-map=$root=/zoomer"
    export CFLAGS="${CFLAGS:-} $hide" CXXFLAGS="${CXXFLAGS:-} $hide"
    export RUSTFLAGS="--remap-path-prefix=$HOME=/home --remap-path-prefix=$root=/zoomer"
    if [ "$1" = game ]; then
        program=$folder/zoomer
        cargo build --profile player --features "player$trial" --locked -p zoomer --target-dir "$build"
        cp "$build/player/zoomer" "$program"
        cp crates/client/icon/icon.png "$folder/zoomer.png"
        # Part of every Linux with a desktop, or named in the read-me.
        known='libasound.so.2|libudev.so.1|libwayland-client.so.0'
    else
        program=$folder/zoomer-server
        # With musl nothing of the system is needed at all, not even its C library.
        target=$(uname -m)-unknown-linux-musl
        cargo build --profile player ${trial:+--features trial} --locked -p server --target "$target" --target-dir "$build"
        cp "$build/$target/player/zoomer-server" "$program"
        known=none
    fi
    chmod 755 "$program"
    if strings -a "$program" | grep -F -e "$HOME" -e "$root"; then fail "The program names the folders above."; fi
    needs=$(objdump -p "$program" | awk '$1 == "NEEDED" { print $2 }')
    if [ "$1" = server ]; then
        [ -z "$needs" ] || fail "The server should need no library, but needs $needs."
    else
        echo "needs $needs"
        if echo "$needs" | grep -vxE "$known|lib(c|m|dl|rt|pthread|gcc_s).so.[0-9]|ld-linux-x86-64.so.2"; then
            fail "The program needs the libraries above, which the read-me doesn't name."
        fi
        glibc=$(objdump -T "$program" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -n 1)
        echo "newest glibc in use: $glibc"
        printf 'GLIBC_2.35\n%s\n' "$glibc" | sort -CVr || fail "The read-me says glibc 2.35, but it needs $glibc."
    fi
}

for one in $which; do
    case $one in
    game) start=Zoomer papers=client ;;
    server) start=Zoomer-server papers=server ;;
    *) fail "It is game or server, not $one." ;;
    esac
    case $(uname -s) in
    MINGW* | MSYS*)
        name=$start-windows-x64
        windows "$one"
        papers "$folder" $papers
        rm -f "${out:?}/${name:?}.zip"
        # The tar of Windows, which can write zips. The one of Git can't.
        (cd "$work" && "$(cygpath -S)/tar.exe" -a -c -f "$(cygpath -w "$out/$name.zip")" "$start")
        ;;
    Darwin)
        name=$start-mac-apple-silicon
        mac "$one"
        papers "$folder" $papers
        if [ "$one" = game ]; then
            # Only the app gets into the Applications folder, so it has the licences in it as well.
            cp "$folder/LICENSE.txt" "$folder/Licences of libraries.txt" "$folder/Zoomer.app/Contents/Resources/"
            codesign --force --sign - "$folder/Zoomer.app"
            codesign --verify --strict "$folder/Zoomer.app"
        fi
        rm -f "${out:?}/${name:?}.zip"
        # Without what macOS notes about files. The updater would unpack that as files of their own,
        # and an app with more in it than was signed is refused.
        ditto -c -k --norsrc --noextattr --keepParent "$folder" "$out/$name.zip"
        ;;
    Linux)
        name=$start-linux-x64
        [ "$(uname -m)" = x86_64 ] || fail "The download is for x64."
        linux "$one"
        papers "$folder" $papers
        tar -C "$work" -czf "$out/$name.tar.gz" --owner=0 --group=0 "$start"
        ;;
    *) fail "No downloads for this system." ;;
    esac
done
ls -l "$out"
