# Music

The songs of the game. It shuffles each folder and crossfades between them. The copies that players
download have them inside the program. A player's own `music` folder, next to the settings, works the
same way: tracks in one of these folders play instead of the songs here.

| Folder | Plays |
|---|---|
| `menu/` | in the menus |
| `coast/` | on coastal courses |
| `city/` | in Cut Up, while it goes through the city |
| `drift/` | on Midnight Spiral |
| `street/` | on Rough Side |
| `beach/` | on Beach Boulevard |
| `quarry/` | on Quarry Drop (empty: what `beach/` has) |
| `dirt/` | on Divot Downs (empty: what `quarry/` has) |
| `motocross/` | on Bunker Hill (empty: what `quarry/` has) |
| `studio/` | on Movie Studio (empty: what `coast/` has) |
| `airport/` | on Final Approach (empty: what `beach/` has) |
| `downhill/` | in Downhill (empty: what `beach/` has) |
| `mall/` | at the Fairway Mall, where players ask DJ Mulligan for them by name. Your own tracks there play instead, only for you |
| `casino/` | at The Lucky Lie (empty: what `studio/` has) |
| `bunker/` | at The Lucky Lie, while the player digs in the bonus round of a slot machine: it should loop (empty: the casino's own) |
| `jackpot/` | there, once, when somebody in the room wins big: 7 to 8 seconds long |
| `getaway/` | in Getaway, on every course (empty: the music of the course) |
| `party/` | between the events of a Party Night (empty: what `menu/` has) |
| `party-winner/` | once, at the podium of a Party Night, before `party/` goes on |
| `cut-up/` | in Cut Up, shuffled with `coast/`, `city/` or `beach/`, whatever the road looks like |
| `putt/` | at Putt Palace (empty: what `beach/` has) |
| `putt-evening/` | at Putt Palace from hole 6 on, when it gets dark (empty: `putt/` carries on) |
| `finish/` | once, in the slow motion at the finish: 7 to 8 seconds long |
| `results/` | after holing out (empty: the course music carries on) |

- Formats: `.ogg` (Vorbis, not Opus), `.mp3`, `.wav` and `.flac`, at any sample rate.
- A folder that is empty here is silent. Files that cannot be read are skipped.
- The game looks for `music/` in the folder of the settings, which is where players put it, beside the program and in the folder it was
  started from, so it works both in a release zip and with `cargo run`. On macOS that is
  beside `Zoomer.app`.
- New files are picked up the next time a folder starts playing.
- Tracks play at the level they were mastered at. Aim for about -15 LUFS, so they
  match each other and the effects.

The songs were made for Zoomer and may be shared freely. Only `.ogg` files go into the repository.
