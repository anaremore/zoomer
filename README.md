# Zoomer

Online highway golf at 155 mph. [PROMPT.md](PROMPT.md) is the full design.

    cargo run                       # play: starts at the main menu
    cargo run -- --bot              # watch the computer play
    cargo run -p wheel_test         # check a wheel and its force feedback
    cargo run -- --fake-lobby       # try the lobby without a server
    cargo run -- --menu-shots DIR   # test every menu and save pictures of them
    cargo test --workspace          # rules, bot, menu, settings and force safety tests

Settings are saved in `%APPDATA%\Zoomer\settings.toml` on Windows, `~/.config/zoomer`
on Linux and `~/Library/Application Support/Zoomer` on macOS.

Drivers are in `crates/client/src/people`. To add a hat, or any other part, add one
entry with its shape to the end of its table in `parts.rs`. What people say is in
`lines.txt`, and the ready-made drivers are in `cast.rs`. `--driver 0` to `--driver 5`
picks one of those from the command line.

Out of the car: **C**, the wheel's arrow pad up, or D-pad down on a gamepad gets you out
at any speed, back in, and into any vehicle slower than about 16 mph, whoever drives it.
On foot: W A S D or the left stick, the mouse or the right stick to look, Shift or B to
run, Space or A to jump, and hold E or X beside a broken car to repair it. The pedals
walk too. `cargo run -- --stroll --screenshots DIR` has a bot show all of it.

- `crates/sim`: game rules, with no rendering. Tuning values are at the top.
- `crates/client`: the game window, input and wheel feel.
- `crates/wheel`: SDL3 wheel input and force feedback, with a hard force limit.

## Multiplayer

    cargo run -p server             # a server on port 8080
    cargo test -p protocol -p server
    cargo test -p zoomer net::      # whole matches over a bad network, about 2 min

- `crates/protocol`: the messages. Raise `VERSION` whenever they, the course or
  the rules change; mismatched players are told to update.
- `crates/server`: rooms, in memory only. `PORT` sets the port (8080).
  `TRUST_PROXY=1` takes player addresses from `X-Forwarded-For`; set it only when
  the server can't be reached except through its proxy. Players connect to
  `/play`, and `/health` is the health check.
- Settings > Player holds the address of the server to play on. For a server on your own PC, use `ws://127.0.0.1:8080/play`.
- `docker build -t zoomer-server .` builds only the server.

How it stays in sync: a match is a seed, a mode, a road and a start time on the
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

Two windows, no hands: start a server, then
`zoomer --net-create --net-server ws://127.0.0.1:8080` prints a room code for
`zoomer --net-join CODE --net-server ws://127.0.0.1:8080`. The bot drives both, and
the wheel is left alone. `net/auto.rs` lists more switches.
