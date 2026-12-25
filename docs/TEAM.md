# Working on Zoomer in parallel

Read `PROMPT.md` for the design. These rules keep parallel work from colliding.

| Area | Owns | Touches lightly |
|---|---|---|
| Audio | `client/src/audio*`, `client/assets/` | nothing else |
| Menus | `client/src/menu*`, `settings.rs`, `hud.rs` | `main.rs`, `input.rs` |
| Multiplayer | `crates/protocol`, `crates/server`, `client/src/net*` | `main.rs`, `scene.rs`, `sim` |

- Shared contracts: `settings.rs` (Settings, Screen, MatchSetup), `net.rs`
  (Session, Request), `audio.rs` (GameEvent). Add fields if you must; do not rename
  or remove any.
- Only one program may use the steering wheel. Never apply force or open the wheel
  in automated runs: `--screenshots <dir>` already leaves it alone. The owner may be
  playing, so never kill a running `zoomer.exe`.
- Bevy is 0.20 and shaders are WESL. Check the sources in the Cargo registry instead
  of relying on memory.
- Look: flat poster colors, Kanit italic type, dark panels with one amber accent. Signs have the type of their place, see `crates/client/src/signs`.
  Read [LOOK.md](LOOK.md) before you draw anything in the world, [SCREEN.md](SCREEN.md) before you put anything on the
  screen, and [DONE.md](DONE.md) before you say it is done.
