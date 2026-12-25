# Working on Zoomer

For whoever starts here, person or AI. Read what fits your work before you begin, and only that.

- **Anything:** [PROMPT.md](PROMPT.md) is the design. Look up your part. [BUILDING.md](docs/BUILDING.md) says what is where.
- **Drawn in the world:** [LOOK.md](docs/LOOK.md).
- **Menus, messages, words, sound:** [SCREEN.md](docs/SCREEN.md).
- **Rules, courses, cars:** "What is where" in [BUILDING.md](docs/BUILDING.md), and the top of the file in `crates/sim`.
- **A new course:** the entry of that name in [BUILDING.md](docs/BUILDING.md#a-new-course).
- **Server, network, anything that is sent:** [SERVER.md](docs/SERVER.md) and [PRIVACY.md](docs/PRIVACY.md).
- **Several at once, or a run without hands:** [TEAM.md](docs/TEAM.md). Never touch the wheel or stop a running game.
- **Before you say it is done:** your part of [DONE.md](docs/DONE.md).

Never run `cargo fmt`: the code is laid out by hand. Write like the code around you.
To look at your work use hidden runs: `--offscreen --postcards LIST --into DIR` for the world, `--offscreen --menu-shots DIR`
for pages. [BUILDING.md](docs/BUILDING.md) explains them.

If a page and the game disagree, say so. Don't choose quietly.
