# Zoomer

Online highway golf at 250 km/h. [PROMPT.md](PROMPT.md) is the full design.

    cargo run                       # play the golf prototype
    cargo run -- --bot              # watch the computer play
    cargo run -p wheel_test         # check a wheel and its force feedback
    cargo test -p sim -p wheel      # rules, bot and force safety tests

- `crates/sim`: game rules, with no rendering. Tuning values are at the top.
- `crates/client`: the game window, input and wheel feel.
- `crates/wheel`: SDL3 wheel input and force feedback, with a hard force limit.
