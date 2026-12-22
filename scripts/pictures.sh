#!/bin/sh
# Takes the pictures and clips of the README again, in docs/pictures:
#
#     scripts/pictures.sh             # all of them
#     scripts/pictures.sh spiral      # one, or all whose names begin like that
#
# What is in each is in scripts/pictures.txt. The others come from the walk
# through the menus (shop), from the pictures of what moves (hole), and from a real match between three
# copies of the game (match and finish). Look at those two: nobody can say beforehand who will be in view.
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
            -c:v libwebp_anim -quality 62 -compression_level 4 -loop 0 "$out/$name.webp"
        ;;
    *-[0-9][0-9][0-9]) ;;
    banner) python scripts/banner.py "$picture" "$out/banner.jpg" ;;
    *) still "$picture" "$name" ;;
    esac
done

if wanted shop; then
    "$game" --menu-shots "$raw/menus" > "$raw/menus.log" || { grep FAIL "$raw/menus.log"; exit 1; }
    still "$raw/menus/shop-buddy.png" shop
fi

if wanted hole; then
    "$game" --reel "$raw/reel" --items blast_kraken --scene end --moments 0.8 --size 1600x900 > "$raw/reel.log" 2>&1
    still "$raw/reel/blast_kraken-end-01.png" hole
fi

if wanted match || wanted finish; then
    PORT=$port HOST=127.0.0.1 "$raw/zoomer-pictures-server$end" > "$raw/server.log" &
    server=$!
    trap 'kill $server 2> /dev/null || true' EXIT
    sleep 1
    for player in Robin Jo Sam; do
        car=0
        part="--net-join first"
        case $player in
        Robin) part="--net-create --net-players 3" car=1 ;;
        Jo) car=4 ;;
        esac
        mkdir -p "$raw/$player"
        # shellcheck disable=SC2086
        "$game" $part --net-server ws://127.0.0.1:$port/play --race --road 4 --net-name $player --net-car $car \
            --net-shots "$raw/$player" --size 1600x900 > "$raw/$player.log" 2>&1 &
        last=$!
        sleep 5
    done
    wait $last
    sleep 5
    still "$raw/Sam/3.png" match
    still "$raw/Robin/cheer-0-0.png" finish
fi
ls -l "$out"
