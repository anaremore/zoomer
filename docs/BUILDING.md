# Building it

[PROMPT.md](../PROMPT.md) is the full design. [TEAM.md](TEAM.md) is for working on several things at once.
You need a current [Rust](https://rustup.rs) (GitHub builds with 1.99.1), a C compiler and CMake. On Linux also
`pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`, or what they are called there.
If SDL says that XCURSOR or the like is missing, add `libxcursor-dev libxi-dev libxss-dev libxtst-dev libxrandr-dev`.

    cargo run                       # play: starts at the main menu
    cargo run -- --bot              # watch the computer play
    cargo run -p wheel_test         # check a wheel and its force feedback
    cargo run -- --fake-lobby       # try the lobby without a server
    cargo run -- --menu-shots DIR   # test every menu and save pictures of them
    cargo test --workspace          # everything that must never break, in under a minute

`cargo run -- --stroll --screenshots DIR` has a bot show all of it,
and with `--doom` as well it shows flying out of a crash, the replay and what comes after.
`--hurt engine=90,front-left=80` starts with those parts broken (0 to 100; also
`front-right`, `rear-left`, `rear-right`, `drivetrain`, `steering`, `nose`, `tail`, `left`, `right`). `--rain` makes it rain.

## What is where

- `crates/sim`: game rules, with no rendering. Tuning values are at the top.
  Rounds must go the same way on every computer, to the last bit, so use `exact.rs` instead
  of the standard sine and the like. After changing the rules or a course, raise `RULES`
  and run `BLESS=1 cargo test --release -p sim same_on_every_computer`. Without `BLESS`
  this checks a computer against the others.
  The numbers of every car are in `garage.rs`, and what all cars share is at the top of `car.rs`.
  `cargo run --release -p sim --example handling` measures how they all drive, before and after
  a change: turning, braking, lane changes, and whether a person who reacts as late as people do
  can hold a drift on a wheel, a gamepad and a keyboard. `-- coupe wheel drift` picks from that.
- `crates/identity`: the player's key, and signed records of rounds.
- `crates/client`: the game window, input and wheel feel.
- Shop: `ITEMS` in `crates/client/src/shop.rs` is the list of everything style points buy.
  To add something, add one entry after the last of its kind, with its shape in `trim.rs`,
  `people/parts.rs`, `people/glasses.rs`, `people/moves.rs`, `audio/horn.rs` or `epic`.
  `Shelf::aisle` says which tab of the page its kind is on. The page, saving, and showing it to the other players
  follow from there. `cargo run -- --showroom FILE --car 0 --wear "gold flames donut"` takes a picture.
- What is earned and not sold: `FEATS` in `crates/client/src/feats.rs` has a line for each, with the name of its
  counter in the settings file, the item, what to do, how often, and what counts. The item itself is an
  `earned` one in `ITEMS`. Never change what a counter is called or means.
- What moves: `crates/client/src/epic` holds the hole shows (`blasts.rs`), the roof buddies
  (`buddies.rs`) and the bobble heads (`bobbles.rs`). Each is a table of parts and a function that says
  where they are at a moment. The place on the roof and on the dashboard is found by itself for every car.
  `cargo run -- --reel DIR --items "blast_kraken buddy_rex+bobble_goat" --scene end --moments "0.5 1 2"`
  takes pictures of them in motion. Scenes: `shop`, `end`, `line`, `drive`, `hood` and `cockpit`.
  With `--time` it prints how long frames take.
- Trying something from the shop starts a round of its own. Its points don't count, nothing is
  recorded, and what was worn before comes back after it.
- Other players get to see how often somebody cut up traffic (exact up to 99, then in hundreds), and the looks of the last player they beat,
  only if the bobble head that shows it is on. The game sends nothing of it otherwise.
- Legendary cars: `Road::legend` says which belongs to a course, `crates/client/src/legends`
  holds the bodies of three of them and all five drivers, `people/lines.txt` what they say.
  After changing any car, `cargo run --release -p sim --example balance -- 24` has the bot
  drive every car on every course and prints how far each is from the average.
- `crates/wheel`: SDL3 wheel input and force feedback, with a hard force limit.
- `crates/protocol`: the messages. Raise `VERSION` whenever they, the course or
  the rules change; mismatched players are told to update.
- `crates/server`: rooms, in memory only, and leaderboards in a file if you want them. [SERVER.md](SERVER.md) has the rest.

Drivers are in `crates/client/src/people`. To add a hat, or any other part, add one
entry with its shape to the end of its table in `parts.rs`. What people say is in
`lines.txt`, and the ready-made drivers are in `cast.rs`. `--driver 0` to `--driver 5`
picks one of those from the command line.

## Tests

Write a test only for what would really hurt and nothing else would notice: safety of the
wheel, cheating, hostile messages, passwords, lost saves, wrong scores, computers that
disagree. Not for looks, wording, sounds, how a car feels, or numbers that are there to be
tuned, and not with real time to wait for. Look at those in the game instead.

`cargo run --release -- --along --race --steady --road 1` has the bot drive a course in a hidden window
and prints how long frames take on every 100 m of it. `--at 1000 --until 1300` does only that part.
Nothing else should be running, and a laptop without a fan has to be cool.
On a Mac hidden runs ask for full speed, as macOS slows down hidden programs after half a minute.

    cargo run -p server             # a server on port 8080
    cargo test -p protocol -p server
    cargo test -p zoomer net::      # a whole match over a bad network, about 30 s

Two windows, no hands: start a server, then
`zoomer --net-create --net-server ws://127.0.0.1:8080` prints a room code for
`zoomer --net-join CODE --net-server ws://127.0.0.1:8080`. The bot drives both, and
the wheel is left alone. `net/auto.rs` lists more switches,
such as `--net-voice` to talk with a made up voice.

## Pictures for the README

    scripts/pictures.sh             # all of them, in docs/pictures
    scripts/pictures.sh spiral      # one, or all whose names begin like that

`scripts/pictures.txt` says what is in each: the car, the place, the moment and where the camera is, in words that
`crates/client/src/postcards.rs` explains. After a
change to how the game looks, run it again and look at them before you commit. It needs ffmpeg, and Python with Pillow.

## Downloads for a release

1. Raise `version` in `Cargo.toml`, run `cargo check` for the lockfile, and get both on `main`.
2. Push a tag with the same number, `git tag v0.1.0 && git push origin v0.1.0`, or choose Actions, Release, Run
   workflow. GitHub then makes the game and the server for Windows, Mac and Linux, in about an hour. It unpacks and
   starts each of them, and checks that all six come from the same commit.
3. They wait in a draft that only owners of the repository see, with their SHA-256 sums. Try them. Whatever else
   belongs to it, such as a signature, is added now: `gh release upload v0.1.0 FILE`. Then publish it on the releases page.
   If you let it run again, delete the draft from before.

- The version is in one place, `Cargo.toml`. GitHub stops if the tag or one of the programs says something else.
- The files have the same names in every release. Each has one folder in it that can be replaced as a whole:
  `Zoomer` or `Zoomer-server`, and for the Mac `Zoomer.app` in that. Nothing in it belongs to the player.
- A copy from there knows its tag (`protocol::RELEASE`). One that was built from the source has none.

- `scripts/download.sh` makes both for the computer it runs on, in `target/download`, and `scripts/smoke.sh` tries them.
  On Windows they run in Git Bash. They need cargo-about 0.9.3 (`cargo install cargo-about --locked`), and Python on Windows.
  On Linux: `musl-tools libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev cmake`, and
  `rustup target add x86_64-unknown-linux-musl`, as the server for Linux needs nothing of the system it runs on.
  The game needs the glibc of the Linux it was built on, so build it on an old one: Ubuntu 22.04 has 2.35.
- `--version` says of the game and of the server which version, protocol, rules and commit it is.
- `scripts/check_exe.py` stops it if the program needs a library that a clean Windows doesn't have, opens
  a console window, or names a folder of whoever built it.
- `scripts/licences.sh` collects the licences of all libraries. It stops at one that isn't in
  `release/about.toml`, so look whether a new one goes together with ours before you add it there.
- These copies are built with `--profile player --features player`. They have no console: what they would say is in
  `zoomer.log` next to the settings, and that of the time before in `zoomer-before.log`. Automated runs
  write to whoever started them, as always.

## An app for macOS

    scripts/mac-app.sh              # makes target/Zoomer.app
    ditto -c -k --keepParent target/Zoomer.app Zoomer-mac.zip

- The app holds all it needs and runs from any folder. It is for the kind of Mac it was made on.
  The version comes from `Cargo.toml`.
  The first time takes a while: it builds in a folder of its own, `target/app`, so that the program
  doesn't name the folders of whoever built it.
- `MUSIC=music scripts/mac-app.sh` puts the tracks of that folder inside. Without them the game
  also looks for a folder `music` next to the app.
- It is signed ad hoc, without a certificate from Apple. So macOS stops a downloaded copy the first time:
  open it once, then allow it under System Settings, Privacy & Security.
- `crates/client/icon/icon.py` draws all the icons.
