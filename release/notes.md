## What is new

- Leaderboards for Cut Up and Mini Golf, with "Drive this" to take on the run you see.
- Look down in your car: floor, pedals, and your own legs in your own clothes.
- The DJ's song list works with a controller.
- For whoever runs a server: a whole page to look after it, with mutes and Discord notes.

## And also

- No more looking through the back of the Dogleg and other cars with its shape.
- The disco ball rolls instead of sliding.
- The leaderboards offer Zoomer's server if you haven't chosen one yet.
- The Windows taskbar shows the game's icon, whichever folder you start it from.
- If a server bans or mutes you, the game says why and until when.

## A server of your own

Its page at `/admin` is new: who plays what, reports by player, bans and mutes with a reason and an end, records you
can take down, a message to every lobby, and what you did. It has no scripts, keeps only numbers about how busy it
was, and shows nobody's address. It needs a password in the settings, and can write to a Discord channel when something needs you.
[How to set it up](https://github.com/anaremore/zoomer/blob/main/docs/SERVER.md#the-owners-page)

<img src="https://raw.githubusercontent.com/anaremore/zoomer/main/docs/pictures/owner-page.png" width="720" alt="The owner's page: 14 of 100 players, two reported players with their chat, and the lobbies by mode">

## Downloads

| | The game | A server of your own |
| --- | --- | --- |
| Windows 10 or 11 | **`Zoomer-windows-x64.zip`** | `Zoomer-server-windows-x64.zip` |
| Mac with Apple silicon | **`Zoomer-mac-apple-silicon.zip`** | `Zoomer-server-mac-apple-silicon.zip` |
| Linux, x64 | **`Zoomer-linux-x64.tar.gz`** | `Zoomer-server-linux-x64.tar.gz` |

To play you only need the game. Unpack it and open Zoomer. Your computer may warn you the first time:

- Windows may say "Windows protected your PC" while the game is still new. Choose "More info". The publisher has to be
  Austin Naremore. Then "Run anyway".
- macOS says it could not check Zoomer. Choose "Done", then open System Settings, Privacy & Security,
  scroll down and choose "Open Anyway". Or paste this into Terminal, which puts the game into Applications without
  any warning: `curl -fsSL https://raw.githubusercontent.com/anaremore/zoomer/main/scripts/get-mac.sh | sh`
- Linux doesn't ask. It needs glibc 2.35 or newer and a Vulkan driver, and has hardly been played there yet.

Everyone in a match needs the same version, and so does the server. "Read me first" in each download has the rest.
`SHA256SUMS.txt` is for checking that a file arrived as it was made here. `zoomer-update.signed` is for the game and the
server, which update themselves.
