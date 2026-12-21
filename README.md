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
