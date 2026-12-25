#!/bin/sh
# Tries the downloads that scripts/download.sh made, the way a player gets them: unpacked into
# an empty folder, and without anything from this one's surroundings.
#
#     scripts/smoke.sh
#
# The game only has to say its version, as not every computer that builds has a graphics card.
# The server has to start and to answer. What both said goes into target/about, a file each.
set -eu
cd "$(dirname "$0")/.."
root=$PWD
about=$root/target/about
work=$(mktemp -d)
server=
trap '[ -z "$server" ] || kill "$server" 2> /dev/null || true; rm -rf "${work:?}"' EXIT
mkdir -p "$about"
port=${SMOKE_PORT:-18321}

fail() {
    echo "FAIL: $1" >&2
    exit 1
}

# Only what the system itself needs to start a program.
clean() {
    ${become:-} env -i HOME="$work" PATH="$path" ${SYSTEMROOT:+SYSTEMROOT="$SYSTEMROOT"} "$@"
}

path=/usr/bin:/bin
case $(uname -s) in
MINGW* | MSYS*)
    path=$(cygpath -S):$(cygpath -W)
    unpack() { "$(cygpath -S)/tar.exe" -x -f "$(cygpath -w "$1")" -C "$(cygpath -w "$work/in")"; }
    ;;
Darwin) unpack() { ditto -x -k "$1" "$work/in"; } ;;
*) unpack() { tar -xzf "$1" -C "$work/in"; } ;;
esac

tried=0
for file in "$root"/target/download/Zoomer-*; do
    [ -f "$file" ] || continue
    rm -rf "${work:?}/in"
    mkdir "$work/in"
    unpack "$file"
    case $file in
    *-mac-*) ! unzip -l "$file" | grep -E '/\._|__MACOSX' || fail "the updater can't use a zip with the files above" ;;
    esac
    name=$(basename "$file" | sed 's/\.zip$//;s/\.tar\.gz$//')
    folder=$work/in/$(echo "$name" | sed -E 's/-(windows|mac|linux)-.*//')
    # So that a newer one can take the place of the whole folder.
    [ "$work/in/$(ls -A "$work/in")" = "$folder" ] || fail "$name should have only $(basename "$folder") at its top"
    for paper in "Read me first.txt" LICENSE.txt "Licences of libraries.txt"; do
        [ -s "$folder/$paper" ] || fail "$name has no $paper"
    done
    case $name in
    Zoomer-server-*) ;;
    *-mac-*)
        for paper in LICENSE.txt "Licences of libraries.txt"; do
            [ -s "$folder/Zoomer.app/Contents/Resources/$paper" ] || fail "the app has no $paper in it"
        done
        codesign --verify --strict "$folder/Zoomer.app" || fail "the app was changed after it was signed"
        ;;
    esac
    case $name in
    Zoomer-server-*) program=$folder/zoomer-server ;;
    *-mac-*) program=$folder/Zoomer.app/Contents/MacOS/Zoomer ;;
    *-linux-*) program=$folder/zoomer ;;
    *) program=$folder/Zoomer ;;
    esac
    [ -f "$program" ] || program=$program.exe
    [ -x "$program" ] || fail "$name has no program that can be started"
    said=$(clean "$program" --version | tr -d '\r')
    echo "$said"
    echo "$said" | grep -Eq '^[A-Za-z-]+ [0-9.]+, protocol [0-9]+, rules [0-9]+, commit [0-9a-f]{40}(-changed)?, release (none|v[0-9.]+)$' || fail "$name doesn't say its version"
    echo "$said" > "$about/$name.txt"
    case $name in
    Zoomer-server-*)
        # Or an old one would answer for it.
        ! curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$port/health" || fail "something else is on port $port"
        # With exec it is the server itself that is stopped below, and not a shell around it.
        (become=exec; clean PORT="$port" HOST=127.0.0.1 "$program") > "$work/server.log" 2>&1 &
        server=$!
        tries=0
        until answer=$(curl -fsS --max-time 2 "http://127.0.0.1:$port/health" 2> /dev/null); do
            tries=$((tries + 1))
            [ $tries -lt 30 ] || { cat "$work/server.log"; fail "$name doesn't answer"; }
            kill -0 "$server" 2> /dev/null || { cat "$work/server.log"; fail "$name stopped"; }
            sleep 1
        done
        [ "$(echo "$answer" | head -n 1)" = ok ] || fail "$name says $answer"
        clean PORT="$port" "$program" --healthcheck || fail "$name doesn't find itself healthy"
        kill "$server"
        wait "$server" 2> /dev/null || true
        server=
        echo "$name answers: $(echo "$answer" | tr '\n' ' ')"
        ;;
    esac
    tried=$((tried + 1))
done
[ $tried -gt 0 ] || fail "nothing in target/download"
echo "$tried downloads tried, all well"
