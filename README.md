<p align="center">
  <img src="docs/pictures/banner.jpg" width="100%" alt="Zoomer: a sports car at sunset, chasing a giant pink golf ball down a busy highway">
</p>

<p align="center">
  <img src="crates/client/icon/icon.png" width="72" alt="An angular Z with a pink shard behind it"><br><br>
  <b>Online highway golf at 155 mph.</b><br>
  Your car is the club, the road is the hole, and the traffic doesn't care.
</p>

<p align="center">
  <a href="https://github.com/anaremore/zoomer/releases/latest/download/Zoomer-windows-x64.zip"><b>Download for Windows</b></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/anaremore/zoomer/releases/latest/download/Zoomer-mac-apple-silicon.zip"><b>Mac</b></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/anaremore/zoomer/releases/latest/download/Zoomer-linux-x64.tar.gz"><b>Linux</b></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/anaremore/zoomer/releases">all versions</a>
</p>

## Play

1. Download it, unpack it, open Zoomer. No installer, no account. It is free.
2. Windows may warn you while the game is still new: **More info**, where it names Austin Naremore as the publisher,
   then **Run anyway**. A Mac always stops it once, as Apple hasn't checked it: **Done**, then System Settings, Privacy & Security, scroll down, **Open Anyway**.
   Or on a Mac paste this into Terminal, which puts the game into Applications without any warning
   ([what it does](scripts/get-mac.sh)). It trusts what this page on GitHub offers, without Apple's or your own second look:
   ```sh
   curl -fsSL https://raw.githubusercontent.com/anaremore/zoomer/main/scripts/get-mac.sh | sh
   ```
3. With friends: one of you [runs a server](docs/SERVER.md), and everybody types its address once, in **Multiplayer**.
   Then **Open a lobby**. The others see it in the list or type its code. Up to four can play,
   and everyone needs the same version.

It runs on Windows 10 and 11, on Macs with Apple silicon and on Linux, where it has hardly been played yet. `Read me first.txt` in the
download has the rest, also what to do if something goes wrong.

## The idea

<img src="docs/pictures/golf.webp" width="100%" alt="The car hits the giant ball, which flies off over the traffic">

There is a giant golf ball on the highway. Hit it with your car, chase it through traffic, and get it into the hole at
the end of the road. Few strokes are good. So is being fast. Hitting a bus is neither.

Or leave the ball at home and **race**. Or rob a bank: in **Getaway** one of you runs with the loot, the others are the
police, and then somebody else is the robber. Or take the engines out: **Downhill** is four rounds down a mountain, in whatever is drawn
for you.

## Five courses

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/long-drive.jpg" width="100%" alt="A straight highway along the coast at sunset"><br><b>Long Drive</b><br>Dead straight and flat out.</td>
    <td width="50%" valign="top"><img src="docs/pictures/coast-bends.jpg" width="100%" alt="A car drifting through a bend above the sea"><br><b>Coast Bends</b><br>Seven bends to drift through.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/rough-side.jpg" width="100%" alt="A police car on a street with neon signs at night"><br><b>Rough Side</b><br>City blocks by night, and steel plates to bounce the ball off.</td>
    <td width="50%" valign="top"><img src="docs/pictures/midnight-spiral.jpg" width="100%" alt="A muscle car slides under the ramps of the spiral at night"><br><b>Midnight Spiral</b><br>Up the spiral, sideways down the mountain.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/beach-boulevard.jpg" width="100%" alt="A golf cart on a beach road with palms and hotels"><br><b>Beach Boulevard</b><br>Round the cove, or straight over the boardwalk.</td>
    <td width="50%" valign="top"><img src="docs/pictures/rain.jpg" width="100%" alt="Rain, grey sky and spray behind the car"><br><b>Any of them in the rain</b><br>Less grip. More to look at.</td>
  </tr>
</table>

## What else is in it

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/drift.webp" width="100%" alt="A car sliding sideways through a bend, with smoke from its tires"><br><b>Drifts, near misses and cutting up traffic</b> earn style points. In golf they take strokes off as well.</td>
    <td width="50%" valign="top"><img src="docs/pictures/crash.webp" width="100%" alt="The replay of a crash that threw the driver out of the car"><br><b>Big crashes.</b> You fly out, and get to see it again in slow motion. Then you haunt the traffic for a while.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/match.jpg" width="100%" alt="A yellow sports car chasing the car of another player, with a name above it"><br><b>Matches for up to four,</b> with voice chat, friends, and bots for empty seats. Everybody may hit everybody's ball.</td>
    <td width="50%" valign="top"><img src="docs/pictures/hole.jpg" width="100%" alt="A huge orange tentacle comes out of the hole and reaches for the pink ball"><br><b>Something lives in the hole,</b> and you get to own it once you have finished every course. Fireworks are for sale.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/shop.jpg" width="100%" alt="The shop: a hot dog in sunglasses dances on the roof of a police car"><br><b>Seven cars, four bikes and a shop.</b> Style points buy paint, horns, a hot dog that dances on your roof, and a helicopter that drops you off at the start. The best things have to be earned. Nothing in the shop makes you faster, but three of the bikes in the garage cost points too, and one of those does.</td>
    <td width="50%" valign="top"><img src="docs/pictures/on-foot.jpg" width="100%" alt="The driver flies over the roof of a car on the beach road"><br><b>You can get out.</b> At any speed. Repair your car, borrow somebody else's, or stop the traffic by standing in it. This doesn't always work.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/cockpit.jpg" width="100%" alt="The view from the driver's seat, with the hands on the wheel"><br><b>Made for a steering wheel,</b> with force feedback, three pedals and paddles. A gamepad or a keyboard does it too.</td>
    <td width="50%" valign="top"><img src="docs/pictures/finish.jpg" width="100%" alt="A battered pink car crosses the finish line. The commentator says: Home. With most of the car."><br><b>Leaderboards</b> for each course. The commentator is not impressed.</td>
  </tr>
</table>

The leaderboards are for this week's traffic and for good, and every round on them can be watched. A few
legendary cars turn up in the traffic on some nights. Whoever steals one and finishes in it gets to keep it.

## Controls

| | Keyboard | Gamepad | Wheel (G29) |
| --- | --- | --- | --- |
| Gas, brake, steer | W S, A D | triggers, left stick | pedals, wheel |
| Handbrake | Space | A | clutch or square |
| Boost | Shift | RB | right paddle |
| Lob the ball | Ctrl | LB | left paddle |
| Camera | Tab | Y | circle |
| Get out, in, or steal | C | D-pad down | arrow pad up |
| Horn | F | left stick click | cross |
| All of them | H | Settings, Buttons | Settings, Buttons |

Everything can be changed in Settings, Buttons. **F12** saves a picture, and **F10** the last ten seconds as a video for your friends.

## More

- [Playing](docs/PLAYING.md): on foot, friends, voice chat, your own music, where things are saved
- [Your privacy](docs/PRIVACY.md): what the game sends, to whom, and what others can see
- [Running a server](docs/SERVER.md): settings, lobbies that are always there, bots, leaderboards
- [Building it](docs/BUILDING.md): what is where, tests, pictures, releases
- [PROMPT.md](PROMPT.md): the full design
- [Report a problem](https://github.com/anaremore/zoomer/issues)

## Licence

The code is under the [MIT License](LICENSE). The typeface, Kanit, is under the
[SIL Open Font License](crates/client/src/fonts/Kanit-OFL.txt), and so are
[those on the signs](crates/client/src/fonts/Signs-OFL.txt). The songs in [music](music) were made
for Zoomer and may be shared freely.
