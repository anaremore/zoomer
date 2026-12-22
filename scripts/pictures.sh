#!/bin/sh
# Takes the pictures and clips of the README again, in docs/pictures:
#
#     scripts/pictures.sh             # all of them
#     scripts/pictures.sh spiral      # one, or all whose names begin like that
#
# What is in each is in scripts/pictures.txt. The match and the shop are the exceptions: they come
# from a real match between two copies of the game, and from the walk through the menus. Look at that
# of the match: nobody can say beforehand who will be in view.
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
for picture in "$raw"/*.png; do
    [ -f "$picture" ] || continue
    name=$(basename "$picture" .png)
    wanted "$name" || continue
    case $name in
    *-000) # The first of a clip. Every third of 60 frames a second.
        name=${name%-000}
        ffmpeg -v error -y -framerate 20 -i "$raw/$name-%03d.png" -vf "scale=720:-2:flags=lanczos" \
            -c:v libwebp_anim -quality 62 -compression_level 6 -loop 0 "$out/$name.webp"
        ;;
    *-[0-9][0-9][0-9]) ;;
    banner) python scripts/banner.py "$picture" "$out/banner.jpg" ;;
    *) still "$picture" "$name" ;;
    esac
done

if wanted shop; then
    "$game" --menu-shots "$raw/menus" > "$raw/menus.log" || { grep FAIL "$raw/menus.log"; exit 1; }
    still "$raw/menus/shop-wheels.png" shop
fi

if wanted match; then
    PORT=$port HOST=127.0.0.1 "$raw/zoomer-pictures-server$end" > "$raw/server.log" &
    server=$!
    trap 'kill $server 2> /dev/null || true' EXIT
    sleep 1
    here="--net-server ws://127.0.0.1:$port/play --race --road 1"
    "$game" --net-create $here --net-name Robin --net-car 1 --net-shots "$raw/match" > "$raw/match.log" &
    sleep 4
    "$game" --net-join first $here --net-name Jo --net-car 4 > "$raw/match-2.log" || true
    wait $!
    still "$raw/match/pick.png" match
fi
ls -l "$out"
