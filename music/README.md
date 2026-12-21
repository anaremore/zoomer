# Music

Drop tracks into these folders. The game shuffles each folder and crossfades
between them.

| Folder | Plays |
|---|---|
| `menu/` | in the menus |
| `coast/` | on coastal courses |
| `city/` | on city courses |
| `results/` | after holing out (empty: the course music carries on) |

- Formats: `.ogg` (Vorbis, not Opus), `.mp3`, `.wav` and `.flac`, at any sample rate.
- An empty or missing folder is silent. Files that cannot be read are skipped.
- The game looks for `music/` beside the program and in the folder it was
  started from, so it works both in a release zip and with `cargo run`.
- New files are picked up the next time a folder starts playing.
- Tracks are played at the level they were mastered at, so keep them about
  equally loud.

Tracks are not committed to the repository.
