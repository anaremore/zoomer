## What is new

- Multiplayer offers a server where anybody can play. No address to type any more.
- "Drive this" on the leaderboards: the same course, traffic and weather as the round you see.
- Players can be reported, with a reason. Only whoever runs the server sees it.

## And also

- Click into what you typed, or use the arrows, Home and End, to change it in the middle.
- Your own server is still one press away: "Another server". An address you typed before stays as it is.
- If the server can't be reached or is full, the game says so and that you can play alone.
- An invitation to somebody else's server asks first. Whoever runs that server can see your IP address.
- The server needs about a fifth less of the processor.
- The public server changes to a new version when that is published, once nobody plays, or after half an hour.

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
