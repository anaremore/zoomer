<img src="crates/client/icon/icon.png" width="128" alt="A road shaped like a Z at sunset, with a hot pink golf ball">

# Zoomer

Online highway golf at 155 mph: your car is the club, the road is the hole, and the traffic
doesn't care. Two to four friends, or alone against the clock.

## Download

**[Get the newest version](https://github.com/anaremore/zoomer/releases)**, for Windows 10 and 11 or for a Mac with
Apple silicon. Unpack the zip and open Zoomer. There is no installer and no account.

- The game isn't signed, so your computer warns you the first time.
  Windows says "Windows protected your PC": choose **More info**, then **Run anyway**.
  macOS says it could not check Zoomer: choose **Done**, then open System Settings, Privacy & Security,
  scroll down and choose **Open Anyway**.
- Multiplayer, Open a lobby. Friends see it in the list, or type its code. Everyone needs the same version.
- Keyboard, gamepad and steering wheel all work, and Settings, Buttons changes what every button does.
- There is no music in it. `Read me first.txt` in the zip says how to add your own, and where to look if
  something goes wrong.

## Build it yourself

[PROMPT.md](PROMPT.md) is the full design.

    cargo run                       # play: starts at the main menu
    cargo run -- --bot              # watch the computer play
    cargo run -p wheel_test         # check a wheel and its force feedback
    cargo run -- --fake-lobby       # try the lobby without a server
    cargo run -- --menu-shots DIR   # test every menu and save pictures of them
    cargo test --workspace          # everything that must never break, in under a minute

Settings are saved in `%APPDATA%\Zoomer\settings.toml` on Windows, `~/.config/zoomer`
on Linux and `~/Library/Application Support/Zoomer` on macOS. The file `identity.key`
next to it is who you are to servers: keep it to yourself, and keep a copy. Rounds that
wait to be handed in are in `leaderboards`, and your friends in `friends.txt`. `--player DIR` uses
another folder for all of these, and automated runs have none without it.

Drivers are in `crates/client/src/people`. To add a hat, or any other part, add one
entry with its shape to the end of its table in `parts.rs`. What people say is in
`lines.txt`, and the ready-made drivers are in `cast.rs`. `--driver 0` to `--driver 5`
picks one of those from the command line.

**F12** saves a picture of the game in the folder `Zoomer` among your pictures, in the menus too. On most Mac
keyboards that is fn and F12. Like everything else it can be changed in Settings, Buttons.

A gamepad shakes with slides, the shoulder, boosts and hits. How much is in Settings,
Controls.

Out of the car: **C**, the wheel's arrow pad up, or D-pad down on a gamepad gets you out
at any speed, back in, and into any vehicle slower than about 16 mph, whoever drives it.
On foot: W A S D or the left stick, the mouse or the right stick to look, Shift or B to
run, Space or A to jump, and hold E or X beside a broken car to repair it. The pedals
walk too. `cargo run -- --stroll --screenshots DIR` has a bot show all of it,
and with `--doom` as well it shows flying out of a crash, the replay and what comes after. Tires are
repaired at the wheel, the engine and steering at the hood, the gears at the back.
`--hurt engine=90,front-left=80` starts with those parts broken (0 to 100; also
`front-right`, `rear-left`, `rear-right`, `drivetrain`, `steering`, `nose`, `tail`, `left`, `right`). `--rain` makes it rain.

- `crates/sim`: game rules, with no rendering. Tuning values are at the top.
  Rounds must go the same way on every computer, to the last bit, so use `exact.rs` instead
  of the standard sine and the like. After changing the rules or a course, raise `RULES`
  and run `BLESS=1 cargo test --release -p sim same_on_every_computer`. Without `BLESS`
  this checks a computer against the others.
- `crates/identity`: the player's key, and signed records of rounds.
- `crates/client`: the game window, input and wheel feel.
- Shop: `ITEMS` in `crates/client/src/shop.rs` is the list of everything style points buy.
  To add something, add one entry after the last of its kind, with its shape in `trim.rs`,
  `people/parts.rs` or `audio/horn.rs`. The page, saving, and showing it to the other players
  follow from there. `cargo run -- --showroom FILE --car 0 --wear "gold flames donut"` takes a picture.
- Legendary cars: `Road::legend` says which belongs to a course, `crates/client/src/legends`
  holds the bodies of three of them and all five drivers, `people/lines.txt` what they say.
  After changing any car, `cargo run --release -p sim --example balance -- 24` has the bot
  drive every car on every course and prints how far each is from the average.
- `crates/wheel`: SDL3 wheel input and force feedback, with a hard force limit.

Write a test only for what would really hurt and nothing else would notice: safety of the
wheel, cheating, hostile messages, passwords, lost saves, wrong scores, computers that
disagree. Not for looks, wording, sounds, how a car feels, or numbers that are there to be
tuned, and not with real time to wait for. Look at those in the game instead.

`cargo run --release -- --along --race --steady --road 1` has the bot drive a course in a hidden window
and prints how long frames take on every 100 m of it. `--at 1000 --until 1300` does only that part.
Nothing else should be running, and a laptop without a fan has to be cool.
On a Mac hidden runs ask for full speed, as macOS slows down hidden programs after half a minute.

### Downloads for a release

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

### An app for macOS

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
- `crates/client/icon/icon.py` draws all the icons. Run it on a Mac, as only that makes `icon.icns`.

## Multiplayer

    cargo run -p server             # a server on port 8080
    cargo test -p protocol -p server
    cargo test -p zoomer net::      # a whole match over a bad network, about 30 s

- `crates/protocol`: the messages. Raise `VERSION` whenever they, the course or
  the rules change; mismatched players are told to update.
- `crates/server`: rooms, in memory only, and leaderboards in a file if you want them (see below). `PORT` sets the port (8080).
  `TRUST_PROXY=1` takes player addresses from `X-Forwarded-For`; set it only when
  the server can't be reached except through its proxy. Players connect to
  `/play`, and `/health` is the health check.
- Settings > Player holds the address of the server to play on. For a server on your own PC, use `ws://127.0.0.1:8080/play`.
- `docker build -t zoomer-server .` builds only the server.
- `/play` is the game, `/lobbies` the live list of lobbies, `/boards` the leaderboards, and
  `/health` the health check.
  Behind Cloudflare, the last address in `X-Forwarded-For` is Cloudflare's own, and then
  (only then) `CF-Connecting-IP` says who the player is.

### Your own server

Without any setting a server is public, everyone can open lobbies, and up to 1000 people
can play. To change that, set `ZOOMER_CONFIG` to JSON like this, or to the path of a file
with it. Everything can be left out:

    {
      "name": "Coast club",
      "welcome": "Races every Tuesday at eight",
      "max_players": 40,
      "modes": ["race"],
      "lobbies": [
        {"name": "Coast race", "course": "Coast Bends", "mode": "race", "count": 3},
        {"name": "Club night", "course": "Long Drive", "traffic": "heavy", "password": "change me"}
      ]
    }

| Key | Without it | What it does |
| --- | --- | --- |
| `address` | none | How players reach this server, such as `zoomer.example`. Needed for friends and for the leaderboards of matches. |
| `strike` | none | Numbers of records to take off the leaderboards, such as `[17, 42]`, at the next start. |
| `name` | none | Shown above the list of lobbies and in every lobby. Up to 24 characters. |
| `welcome` | none | A line below the name. Up to 100 characters. |
| `password` | none | For the whole server. Without it nobody sees more than the name, and the number of lobbies and players in `/health`. 1 to 32 characters. |
| `listed` | `true` | Public or private: whether others may be told about this server. There is no such list yet, so for now it only shows in `/health`. |
| `max_players` | 1000 | People in lobbies at once, 2 to 10000. The next one is told that the server is full. |
| `players_per_lobby` | 4 | 2 to 4. A lobby of your own can have its own number. |
| `max_per_address` | 16 | Connections from one address, 3 to 10000. A player uses one, one more for voice, and one while looking for a lobby. Raise it for a LAN party. Friends don't count here: they have up to 8 from one address of their own. |
| `players_may_create` | `true` | Whether players can open lobbies. |
| `max_player_lobbies` | 200 | How many of those there can be, 0 to 5000. |
| `player_passwords` | `true` | Whether those can have a password. |
| `courses`, `modes`, `traffic`, `damage`, `weather` | all | Lists of what can be played in those: `["Coast Bends"]`, `["golf", "race"]`, `["light", "medium", "heavy", "none"]`, `["off", "normal", "brutal"]`, `["clear", "rain", "surprise me"]`. |
| `voice`, `chat` | `true` | `false` turns it off everywhere, ready-made phrases included. |
| `idle_minutes` | 30 | A player's lobby where nobody does anything closes after this, 1 to 1440. |
| `reconnect_seconds` | 15 | How long a lost player can come back, 5 to 120. |
| `match_minutes` | 10 | The longest match, 2 to 60. |
| `results_seconds` | 30 | How long lobbies of your own show the results, 5 to 600. |
| `lobbies` | none | Lobbies that are always there, up to 100. |
| `max_bots` | 8 | Computer opponents on the whole server, 0 to 1000. 0 means none anywhere. |
| `player_bots` | `true` | Whether players can have some in their own lobbies. |

- Of a lobby only `name` and `course` are needed. `mode` is golf (if left out) or race,
  `traffic` light, medium (if left out), heavy or none, `damage` off, normal (if left out) or
  brutal, `weather` clear (if left out), rain or surprise me, and `voice` everyone, nearby or
  off (who hears whom during a match). `password` and `players_per_lobby` work as above, and
  `count` makes several, with a number after the name. The lists of courses, modes,
  traffic, damage and weather are only for the players' lobbies.
- These lobbies have no host. A match starts 5 seconds after everyone in the lobby is
  ready, if there are at least two. At the results it goes on as soon as everyone wants to
  play again, or back to the lobby after `results_seconds`. Whoever does nothing for 3
  minutes between matches is let go. They never close, and start fresh when everyone has left.
- `"bots": 2` puts computer opponents into a lobby, 0 to 3 of them, and `skill` says how good
  they are: easy, normal (if left out) or hard.
- Passwords are never logged or sent to anybody, and after 10 wrong ones an address can
  only try one a minute. The game remembers the server's password until it is closed.
- With a mistake in it the server doesn't start, and says what to fix.

### Leaderboards

They are off until `ZOOMER_BOARDS` is the path of a file in a folder that lasts. The server
makes the file, and next to it `identity.key`, the server's own key, which signs the traffic of the
week. Both have to survive updates. One server at a time may use them.

1. Make a volume. 1 GB is enough for good: the file never grows beyond 768 MB, and SQLite
   needs a little room next to it while it writes.
2. Mount it at `/zoomer-data` in the container. The server runs as user and group 65532, who must be able to
   write there. A new Docker volume does that by itself. For a folder of the host:
   `chown 65532:65532 FOLDER`. On Kubernetes: `fsGroup: 65532`.
3. Set `ZOOMER_BOARDS=/zoomer-data/boards.db`.
4. Set `"address"` in `ZOOMER_CONFIG` to what players connect to, without `/play`. They sign it when they
   come in, so that no server in between can pose as them. Without it, or if it differs from
   what is in the game's settings, matches go on as always but get on no board. Rounds played
   alone don't need it.
5. Start it. The log says `leaderboards in /zoomer-data/boards.db`, and `/health` says `boards on`. If the
   file can't be used it says `boards broken`, the log says why, and matches go on without.

With Docker:

    docker volume create zoomer-boards
    docker run -d --name zoomer -p 8080:8080 -v zoomer-boards:/zoomer-data \
      -e ZOOMER_BOARDS=/zoomer-data/boards.db -e ZOOMER_CONFIG='{"address": "zoomer.example"}' zoomer-server

A backup, also while the server is running. The folder must be new, and it holds the server's
key, so keep it as safe as a password:

    docker exec zoomer /zoomer-server --boards /zoomer-data/boards.db backup /zoomer-data/backup-1
    docker cp zoomer:/zoomer-data/backup-1 .

Don't copy `boards.db` itself while the server runs: it may be in the middle of writing. The
image has no shell, so remove old backups from the volume with another one:
`docker run --rm -v zoomer-boards:/zoomer-data alpine rm -r /zoomer-data/backup-1`.

To go back to a backup, stop the server, and put both files of the backup in the place of the ones in the
volume. Remove `boards.db-journal` if there is one, as it belongs to the old file:

    docker stop zoomer
    docker run --rm -v zoomer-boards:/zoomer-data -v "$PWD/backup-1:/from:ro" alpine sh -c \
      'rm -f /zoomer-data/boards.db-journal && cp /from/* /zoomer-data/ && chown 65532:65532 /zoomer-data/*'
    docker start zoomer

The server never replaces a damaged file, since it might be the only copy. Move it away to begin anew,
or go back to a backup.

To look after the records, also while the server is running:

    zoomer-server --boards FILE list                  # the top 10 of every board, with numbers
    zoomer-server --boards FILE strike NUMBER         # takes one record away
    zoomer-server --boards FILE strike-player NUMBER  # everything by that player, now and later

What counts, and why it can't be forged, is in PROMPT.md under leaderboards.
`cargo run --release -p server --example boards -- PORT play` hands in rounds to a server on your own PC,
and `flood 20` in place of `play` measures a match while others hand in all they can.

### Friends

Friends is in the main menu, in the lobby, at the results and in the pause menu.

- To add somebody, send them your friend code (Copy my code), or ask for theirs and paste it with
  Ctrl+V or the Paste button. Or choose a player in a lobby or at the results. They are a friend
  once they say yes, which can be days later.
- The list shows who is here and where. Choose a friend to join them or to invite them to your lobby. A
  lobby with a password asks for it, unless its host invited you. An invitation is for one player,
  once, and for 5 minutes.
- Whoever you turn down only sees that there is no answer yet. Whoever you block can't
  see you, ask you or invite you, and you don't read or hear them. They aren't told, and the
  list of those you blocked is where you undo it.
- "Appear offline" and the small notices are in Settings, Player. Notices never show while driving.
- Two people with the same name have a short number behind it. The word "friend" next to a player means
  that it really is them, whatever anybody else calls themselves.

For server owners: friends need `"address"` in `ZOOMER_CONFIG`, for the same reason as the leaderboards
of matches. `/health` says `friends on` or `friends off`. With `ZOOMER_BOARDS` a question
waits up to 30 days for somebody who isn't there. Without it both have to be there at some time. The
server keeps no lists of friends. From this version on the file of the leaderboards has a new layout. It is changed
by itself at the first start, and older servers can't open it after that, so make a backup before.

### Voices

Voice chat is off until a player turns it on under Settings > Voice, and the microphone
stays closed until then. Hold V, press in the right stick of a gamepad or hold R3 or L3 on
the wheel to talk, or choose to just speak. In the lobby and at the results everyone hears
everyone. For the match the host picks everyone, nearby cars, or off. Left and right on a player in
the lobby or the pause menu turn them up and down, and choosing them has a way to mute them.

Voices are Opus at 24 kbit/s over a WebSocket of their own (`/voice`), so the game never
waits for them. What is more than 0.4 s old is thrown away. The server passes the bytes on
and keeps nothing. Headphones are best, as there is no echo cancellation.

### How it stays in sync

A match is a seed, a mode, a road and a start time on the
server's clock. Every client counts 1/240 s steps from that start, and undisturbed
traffic is integer math on the step number, so it matches to the last bit on every
platform and is never sent.

- Your car, your ball and your collisions run on your machine and never wait.
- Other cars are drawn where they are now: the last of 60 updates a second is played
  forward to the present (`Car::ahead`), and wrong guesses are blended away.
- The server runs the traffic that was hit or had to brake (`server/src/traffic.rs`).
  Clients report what they ran into, and hear only what they could not have guessed.
- Anyone can hit any ball that has left its tee. The first hit to reach the server
  counts, and costs the ball's owner nothing.
- Every vehicle has a number, the players' own cars too (after the traffic), and a player
  drives one of those numbers or walks. A car with nobody in it is one more disturbed
  vehicle on the server. Opening a door is a request: the first to reach the server keeps
  the car, and everyone hears the same. Walking itself never waits (`sim/src/foot.rs`).
- A driver's look is a few bytes that only the game understands. It goes out on joining
  and after a change of clothes, along with the rest of the room.
- Nothing queues. Every message holds the latest of each thing, and something newer
  replaces what has not been sent yet (`Play` and `News` in the protocol).

### Bots

A lobby with bots is never empty: whoever comes alone can start right away. For example:

    {
      "lobbies": [
        {"name": "Sunday drive", "course": "Long Drive", "mode": "race", "traffic": "light", "bots": 2, "skill": "easy"},
        {"name": "Coast sprint", "course": "Coast Bends", "mode": "race", "bots": 2},
        {"name": "Spiral masters", "course": "Midnight Spiral", "mode": "race", "bots": 3, "skill": "hard"},
        {"name": "Nineteenth hole", "course": "Long Drive", "traffic": "light", "bots": 2, "skill": "easy"}
      ]
    }

- They come with the first person and go with the last. Without people none drive, and that
  costs nothing. They are always ready, but never start a match among themselves.
- People come first. Everyone who joins gets a seat as long as fewer than `players_per_lobby`
  people are there. If bots have filled the lobby, one of them leaves, in the middle of a
  match if need be. With one bot less than there is room for, that is rare.
- A bot that finishes first doesn't start the last minute for the others. Once all people
  are done, bots have 20 seconds left, and 30 in golf.
- They play by the same rules as people, on the same road and with the same checks. `skill`
  is how late they react, how fast they dare to go and how often they don't pay attention.
- They are marked as bots everywhere. They are on no leaderboard and win no cars. A match of
  one person against bots only doesn't count for the leaderboards of matches.
- All of them share one thread that steps back behind the matches (`server/src/bots`). If it
  gets too busy, they think less often. Lobbies of players get half of `max_bots`, so that
  there are always some left for your own. `/health` says how many there are.
- On a desktop core one bot costs about 0.4% in a race and 0.8% in golf, in heavy traffic
  0.9% and 1.5%.

Computer drivers never get on the leaderboards. Two windows, no hands: start a server, then
`zoomer --net-create --net-server ws://127.0.0.1:8080` prints a room code for
`zoomer --net-join CODE --net-server ws://127.0.0.1:8080`. The bot drives both, and
the wheel is left alone. `net/auto.rs` lists more switches,
such as `--net-voice` to talk with a made up voice.

## Licence

The code is under the [MIT License](LICENSE). The typeface, Kanit, is under the
[SIL Open Font License](crates/client/src/fonts/Kanit-OFL.txt). Music is not part of this
repository and not covered by the licence.
