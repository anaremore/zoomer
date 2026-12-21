# Zoomer

Online highway golf at 250 km/h. [PROMPT.md](PROMPT.md) is the full design.

    cargo run                       # play: starts at the main menu
    cargo run -- --bot              # watch the computer play
    cargo run -p wheel_test         # check a wheel and its force feedback
    cargo run -- --fake-lobby       # try the lobby without a server
    cargo run -- --menu-shots DIR   # test every menu and save pictures of them
    cargo test --workspace          # rules, bot, menu, settings and force safety tests

Settings are saved in `%APPDATA%\Zoomer\settings.toml` on Windows, `~/.config/zoomer`
on Linux and `~/Library/Application Support/Zoomer` on macOS.

- `crates/sim`: game rules, with no rendering. Tuning values are at the top.
- `crates/client`: the game window, input and wheel feel.
- `crates/wheel`: SDL3 wheel input and force feedback, with a hard force limit.

## Multiplayer

    cargo run -p server             # a server on port 8080
    cargo test -p protocol -p server
    cargo test -p zoomer net::      # whole matches over a bad network, about 90 s

- `crates/protocol`: the messages. Raise `VERSION` whenever they, the course or
  the rules change; mismatched players are told to update.
- `crates/server`: rooms, in memory only. `PORT` sets the port (8080).
  `TRUST_PROXY=1` takes player addresses from `X-Forwarded-For`; set it only when
  the server can't be reached except through its proxy. Players connect to
  `/play`, and `/health` is the health check.
- `docker build -f crates/server/Dockerfile .` builds only the server.

How it stays in sync: a match is a seed, a mode and a start time on the server's
clock. Every client counts 1/240 s steps from that start, and traffic is integer
math on the step number, so it matches to the last bit on every platform. Cars and
balls use ordinary floats, which is fine because each player simulates only their
own. Others are drawn about 0.2 s in the past, from 24 updates a second.

Two windows, no hands: start a server, then
`zoomer --net-create --net-server ws://127.0.0.1:8080` prints a room code for
`zoomer --net-join CODE --net-server ws://127.0.0.1:8080`. The bot drives both, and
the wheel is left alone. `net/auto.rs` lists more switches.
