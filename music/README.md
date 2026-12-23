# Music

Drop tracks into these folders. The game shuffles each folder and crossfades
between them.

| Folder | Plays |
|---|---|
| `menu/` | in the menus |
| `coast/` | on coastal courses |
| `city/` | on city courses |
| `drift/`, `street/`, `beach/` | on courses that are still being built |
| `putt/` | at Putt Palace (empty: what `beach/` has) |
| `putt-evening/` | at Putt Palace from hole 6 on, when it gets dark (empty: `putt/` carries on) |
| `finish/` | once, in the slow motion at the finish: 7 to 8 seconds long |
| `results/` | after holing out (empty: the course music carries on) |

- Formats: `.ogg` (Vorbis, not Opus), `.mp3`, `.wav` and `.flac`, at any sample rate.
- An empty or missing folder is silent. Files that cannot be read are skipped.
- The game looks for `music/` in the folder of the settings, which is where players put it, beside the program and in the folder it was
  started from, so it works both in a release zip and with `cargo run`. On macOS that is
  beside `Zoomer.app`, or inside it: see `scripts/mac-app.sh`.
- New files are picked up the next time a folder starts playing.
- Tracks play at the level they were mastered at. Aim for about -15 LUFS, so they
  match each other and the effects.

Tracks are not committed to the repository.
