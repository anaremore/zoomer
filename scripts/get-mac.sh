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
    if [ ! -w "$apps" ]; then
        apps=$HOME/Applications
        mkdir -p "$apps"
    fi
    app=$apps/Zoomer.app
    [ ! -L "$app" ] || fail "$app is a link. Move it away first."
    if pgrep -f "^$app/Contents/MacOS/" > /dev/null; then fail "Zoomer is open. Close it and try again."; fi

    # Next to where it goes, so that it changes places in one step.
    work=$(mktemp -d "$apps/.zoomer-XXXXXX")
    trap 'rm -rf "${work:?}"' EXIT
    trap 'exit 1' HUP INT TERM

    echo "Getting Zoomer..."
    curl -fL --retry 3 --progress-bar -o "$work/$zip" "$from/$zip" || fail "The download didn't work. Is there a line to the internet?"
    curl -fsSL --retry 3 -o "$work/sums" "$from/SHA256SUMS.txt" || fail "The download didn't work. Is there a line to the internet?"
    wanted=$(awk -v name="$zip" '$2 == name || $2 == "*" name { print $1 }' "$work/sums")
    [ -n "$wanted" ] && [ "$(shasum -a 256 "$work/$zip" | cut -d ' ' -f 1)" = "$wanted" ] || fail "The file didn't arrive as it was made. Please try again."
    ditto -x -k "$work/$zip" "$work/new"
    new=$work/new/Zoomer/Zoomer.app
    codesign --verify --strict "$new" || fail "The app is damaged. Please try again."

    if [ -e "$app" ]; then mv "$app" "$work/old"; fi
    if ! mv "$new" "$app"; then
        [ ! -e "$work/old" ] || mv "$work/old" "$app"
        fail "Zoomer could not be put into $apps."
    fi
    echo "Zoomer is in $apps. Have fun!"
    [ -n "${ZOOMER_TO:-}" ] || open "$app"
}

get
