## What is new

- An eye beside every password field shows what you typed, so that a slip doesn't lock your friends out.
- The password of a lobby stands in the lobby for whoever has typed it, hidden until you press the eye.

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
