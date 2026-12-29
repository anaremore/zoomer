#!/bin/sh
# Takes the pictures of the README again, in docs/pictures:
#
#     scripts/pictures.sh             # all of them
#     scripts/pictures.sh spiral      # one, or all whose names begin like that
#
# What is in each is in scripts/pictures.txt. The others come from the walk
# through the menus (shop and today), from the pictures of what moves (hole), and from a real match between three
# copies of the game (match and getaway, which you pick yourself). Look at those two: nobody can say beforehand who will be in view.
# Needs ffmpeg, and Python with Pillow for the banner. No window opens, and no settings are touched.
set -eu
cd "$(dirname "$0")/.."
only=${1:-}
raw=target/pictures
out=docs/pictures
port=18411
mkdir -p "$raw" "$out"
cargo build --locked -p zoomer -p server
end=$([ -f target/debug/zoomer.exe ] && echo .exe || true)
# Under names of their own, so that nobody mixes them up with a game somebody is playing.
cp "target/debug/zoomer$end" "$raw/zoomer-pictures$end"
cp "target/debug/zoomer-server$end" "$raw/zoomer-pictures-server$end"
game=$raw/zoomer-pictures$end

wanted() {
    case $1 in "$only"*) return 0 ;; esac
    return 1
}

# Smaller, as nobody sees more in a README: a file of at most 400 kB.
still() {
    for quality in 3 4 5 6 8 10; do
        ffmpeg -v error -y -i "$1" -vf "scale=${3:-1280}:-2:flags=lanczos" -q:v $quality "$out/$2.jpg"
        [ "$(wc -c < "$out/$2.jpg")" -gt 400000 ] || break
    done
}

rm -f "$raw"/*.png
"$game" --postcards scripts/pictures.txt --into "$raw" --only "$only" --size 1600x900 > "$raw/log.txt" 2>&1
# Of a clip the last frame is the picture.
for first in "$raw"/*-000.png; do
    [ -f "$first" ] || continue
    name=${first%-000.png}
    for frame in "$name"-[0-9][0-9][0-9].png; do mv "$frame" "$name.png"; done
done
for picture in "$raw"/*.png; do
    [ -f "$picture" ] || continue
    name=$(basename "$picture" .png)
    wanted "$name" || continue
    case $name in
    banner) python scripts/banner.py "$picture" "$out/banner.jpg" ;;
    *) still "$picture" "$name" ;;
    esac
done

if wanted shop; then
    "$game" --menu-shots "$raw/menus" --menu-part pages > "$raw/menus.log" || { grep FAIL "$raw/menus.log"; exit 1; }
    still "$raw/menus/shop-buddy.png" shop
fi

if wanted today; then
    "$game" --menu-shots "$raw/menus" --menu-part today > "$raw/today.log" || { grep FAIL "$raw/today.log"; exit 1; }
    still "$raw/menus/today.png" today
fi

if wanted hole; then
    "$game" --reel "$raw/reel" --items blast_kraken --scene end --moments 0.8 --size 1600x900 > "$raw/reel.log" 2>&1
    still "$raw/reel/blast_kraken-end-01.png" hole
fi

# Three copies of the game on a server of our own: online KIND CAR CAR CAR SWITCHES
online() {
    kind=$1 a=$2 b=$3 c=$4
    shift 4
    PORT=$port HOST=127.0.0.1 "$raw/zoomer-pictures-server$end" > "$raw/server.log" &
    server=$!
    trap 'kill $server 2> /dev/null || true' EXIT
    sleep 1
    part="--net-create --net-players 3" car=$a
    for player in Robin Jo Sam; do
        mkdir -p "$raw/$kind/$player"
        # shellcheck disable=SC2086
        "$game" $part --net-server ws://127.0.0.1:$port/play "$@" --net-name $player --net-car $car --bot \
            --net-shots "$raw/$kind/$player" --size 1600x900 > "$raw/$kind/$player.log" 2>&1 &
        last=$!
        part="--net-join first" car=$([ $player = Robin ] && echo $b || echo $c)
        sleep 5
    done
    wait $last
    sleep 5
    kill $server 2> /dev/null || true
}

if wanted match; then
    online match 0 19 14 --race --road 4
    still "$raw/match/Robin/0.png" match
fi

if wanted getaway; then
    online getaway 1 6 6 --getaway --road 4
    # Look for one with the police in it.
    ls "$raw/getaway"/*/*.png
fi
ls -l "$out"
