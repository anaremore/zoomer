#!/bin/sh
# Gets the newest Zoomer for a Mac and puts it into Applications:
#
#     curl -fsSL https://raw.githubusercontent.com/anaremore/zoomer/main/scripts/get-mac.sh | sh
#
# What a browser downloads gets a mark, for which macOS asks about programs that Apple hasn't
# checked. curl doesn't set it, so the game opens right away. It needs no password, changes no
# settings, and touches nothing but Zoomer.app. Run it again for the newest version.
set -eu

fail() {
    echo "$1" >&2
    exit 1
}

# Whether the copy there is open right now. By its exact name, whatever letters the folder has.
is_open() {
    ps -axww -o comm= | grep -qxF -e "$app/Contents/MacOS/Zoomer"
}

# At the end, however that comes. The one from before is put back if nothing took its place.
tidy() {
    if [ -e "$work/old" ] && [ ! -e "$app" ]; then
        mv "$work/old" "$app" || { echo "The Zoomer from before is in $work/old." >&2; return; }
    fi
    rm -rf "${work:?}"
}

# All in here, so that half a script does nothing.
get() {
    # Another place only for trying this out.
    from=${ZOOMER_FROM:-https://github.com/anaremore/zoomer/releases/latest/download}
    zip=Zoomer-mac-apple-silicon.zip

    [ "$(uname -s)" = Darwin ] || fail "This is only for a Mac. The others are at https://github.com/anaremore/zoomer/releases"
    # Also says yes in a terminal that runs as if on an Intel Mac.
    [ "$(sysctl -n hw.optional.arm64 2> /dev/null || echo 0)" = 1 ] || fail "Zoomer needs a Mac with Apple silicon (M1 or later)."
    [ "$(sw_vers -productVersion | cut -d . -f 1)" -ge 11 ] || fail "Zoomer needs macOS 11 or later."

    apps=${ZOOMER_TO:-/Applications}
    # Who is no administrator has a folder of their own.
    if [ -z "${ZOOMER_TO:-}" ] && [ ! -w "$apps" ]; then
        apps=$HOME/Applications
        mkdir -p "$apps"
    fi
    # Its real name, which is the one that running programs have.
    apps=$(cd "$apps" && pwd -P) && [ -w "$apps" ] || fail "Nothing can be put into ${ZOOMER_TO:-$apps}."
    app=$apps/Zoomer.app
    [ ! -L "$app" ] || fail "$app is a link. Move it away first."
    if is_open; then fail "Zoomer is open. Close it and try again."; fi
    # After a power cut in the middle of the last time.
    for work in "$apps"/.zoomer-*; do
        if [ -e "$work/old" ] && [ ! -e "$app" ]; then tidy; fi
    done

    # Next to where it goes, so that it changes places in one step.
    work=$(mktemp -d "$apps/.zoomer-XXXXXX")
    trap tidy EXIT
    trap 'exit 1' HUP INT TERM

    echo "Getting Zoomer..."
    curl -fL --proto-redir =https --retry 3 --progress-bar -o "$work/$zip" "$from/$zip" || fail "The download didn't work. Try again, or get it from https://github.com/anaremore/zoomer/releases"
    curl -fsSL --proto-redir =https --retry 3 -o "$work/sums" "$from/SHA256SUMS.txt" || fail "The download didn't work. Try again, or get it from https://github.com/anaremore/zoomer/releases"
    wanted=$(awk -v name="$zip" '$2 == name || $2 == "*" name { print $1 }' "$work/sums")
    [ -n "$wanted" ] && [ "$(shasum -a 256 "$work/$zip" | cut -d ' ' -f 1)" = "$wanted" ] || fail "The file didn't arrive as it was made. Please try again."
    ditto -x -k "$work/$zip" "$work/new"
    new=$work/new/Zoomer/Zoomer.app
    codesign --verify --strict "$new" || fail "The app is damaged. Please try again."

    # Getting it may have taken a while.
    if is_open; then fail "Zoomer is open. Close it and try again."; fi
    # Ctrl+C has to wait for these two.
    trap '' HUP INT TERM
    if [ -e "$app" ]; then mv "$app" "$work/old" || fail "The Zoomer in $apps can't be replaced."; fi
    mv "$new" "$app" || fail "Zoomer could not be put into $apps."
    trap 'exit 1' HUP INT TERM
    echo "Zoomer is in $apps. Have fun!"
    [ -n "${ZOOMER_TO:-}" ] || open "$app"
}

get < /dev/null
