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
3. Online: choose **Multiplayer**, **Play on this server**, then **Open a lobby**. Your friends see it in the
   list or type its code. Up to four can play, six in a race or on the Downhill, and everyone needs the same version.
   That is on `zoomer.naremore.com`, where anybody may play, so give your lobby a password if you want to be among yourselves, or
   [run a server of your own](docs/SERVER.md).

It runs on Windows 10 and 11, on Macs with Apple silicon and on Linux, where it has hardly been played yet. `Read me first.txt` in the
download has the rest, also what to do if something goes wrong.

## The idea

<img src="docs/pictures/golf.jpg" width="100%" alt="The giant pink ball rolls down the highway, with an old station wagon behind it">

There is a giant golf ball on the highway. Hit it with your car, chase it through traffic, and get it into the hole at
the end of the road. Few strokes are good. So is being fast. Hitting a bus is neither.

Or leave the ball at home and do something else:

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/cut-up.jpg" width="100%" alt="A blue muscle car boosts down a busy highway"><br><b>Race and Cut Up</b><br>First one home wins. Or never arrive at all: Cut Up has no end, only traffic, and it pays for every gap you squeeze through.</td>
    <td width="50%" valign="top"><img src="docs/pictures/getaway.jpg" width="100%" alt="A police car squeezes between two trucks on a beach road, with the robber 142 yards ahead"><br><b>Getaway</b><br>One of you runs with the loot, the others are the police. Then somebody else is the robber.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/putt-palace.jpg" width="100%" alt="A pink ball on the green, in front of a windmill"><br><b>Mini Golf</b><br>Nine holes at Putt Palace, by golf cart. There is a windmill, of course, and a volcano.</td>
    <td width="50%" valign="top"><img src="docs/pictures/downhill.jpg" width="100%" alt="A tiny green race car rolls down a mountain without an engine"><br><b>Downhill</b><br>Four rounds down a mountain without engines, in whatever is drawn for you.</td>
  </tr>
</table>

**Party Night** mixes golf, races, mini golf and Cut Up into five short events, and whoever is last picks a silly rule for the next one.

## Car Meet

No clock and no finish line. Park, show what you drive, and walk around with your friends.

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/casino.jpg" width="100%" alt="The slot machines of a casino, with an armadillo asleep on the largest one"><br><b>The Lucky Lie</b><br>Blackjack, poker and 42 slot machines, for style points. They can't be bought, only driven for.</td>
    <td width="50%" valign="top"><img src="docs/pictures/mall.jpg" width="100%" alt="Cars parked in front of a mall at dusk"><br><b>Fairway Mall</b><br>A parking lot at dusk, as it should be.</td>
  </tr>
</table>

## Ten courses

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/long-drive.jpg" width="100%" alt="A straight highway along the coast at sunset"><br><b>Long Drive</b><br>Dead straight and flat out.</td>
    <td width="50%" valign="top"><img src="docs/pictures/coast-bends.jpg" width="100%" alt="A car drifting through a bend above the sea"><br><b>Coast Bends</b><br>Seven bends to drift through.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/rough-side.jpg" width="100%" alt="A green lowrider on a street with neon signs at night"><br><b>Rough Side</b><br>City blocks by night, and steel plates to bounce the ball off.</td>
    <td width="50%" valign="top"><img src="docs/pictures/midnight-spiral.jpg" width="100%" alt="A low teal sports car slides under the ramps of the spiral at night"><br><b>Midnight Spiral</b><br>Up the spiral, sideways down the mountain.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/beach-boulevard.jpg" width="100%" alt="A station wagon with surfboards on a beach road with palms and hotels"><br><b>Beach Boulevard</b><br>Round the cove, or straight over the boardwalk.</td>
    <td width="50%" valign="top"><img src="docs/pictures/quarry-drop.jpg" width="100%" alt="A school bus in the air above a quarry"><br><b>Quarry Drop</b><br>Ramps and ledges, all the way to the bottom. Buses fly too.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/movie-studio.jpg" width="100%" alt="The foot of a giant mole comes down on the road in front of the car"><br><b>Movie Studio</b><br>One film set after the other, and all of them are filming.</td>
    <td width="50%" valign="top"><img src="docs/pictures/final-approach.jpg" width="100%" alt="A jet skims over the runway right behind a car"><br><b>Final Approach</b><br>Through an airport and onto the runway. It is in use.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/divot-downs.jpg" width="100%" alt="A blue muscle car slides over loose dirt in front of a full stand at night"><br><b>Divot Downs</b><br>A dirt oval under floodlights. Three laps, sideways, or over the jumps in the middle.</td>
    <td width="50%" valign="top"><img src="docs/pictures/bunker-hill.jpg" width="100%" alt="A dirt bike in the air above a track of red clay"><br><b>Bunker Hill</b><br>Motocross on red clay. Dirt bikes only.</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/pictures/rain.jpg" width="50%" alt="Rain, gray sky and spray behind the car"><br><b>Any of them in the rain</b><br>Less grip. More to look at.</td>
  </tr>
</table>

## What else is in it

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/bikes.jpg" width="100%" alt="A rider on a motorcycle with the front wheel in the air"><br><b>Four motorcycles.</b> They lean, fit between two cars, and throw you off. Wheelies, endos and flips earn points, if you land them.</td>
    <td width="50%" valign="top"><img src="docs/pictures/drift.jpg" width="100%" alt="A low green sports car slides through a bend and leaves green smoke"><br><b>Drifts, near misses and jumps</b> earn style points in every mode. In golf they take strokes off as well.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/crash.jpg" width="100%" alt="A crash on the highway"><br><b>Big crashes.</b> Cars roll over, and you fly out and get to see it again in slow motion. Then you haunt the traffic for a while.</td>
    <td width="50%" valign="top"><img src="docs/pictures/on-foot.jpg" width="100%" alt="The driver walks along the beach beside their station wagon"><br><b>You can get out.</b> At any speed. Repair your car, put it back on its wheels, borrow somebody else's, or stop the traffic by standing in it. This doesn't always work.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/match.jpg" width="100%" alt="A sports car, a small race car and a motorcycle at the start of a race on the beach road, under green lights"><br><b>Matches for up to six,</b> with voice chat, friends, emotes, and bots for empty seats. Everybody may hit everybody's ball.</td>
    <td width="50%" valign="top"><img src="docs/pictures/hole.jpg" width="100%" alt="A huge orange tentacle comes out of the hole and reaches for the pink ball"><br><b>Something lives in the hole,</b> and you get to own it once you have finished the first five courses, in golf and as a race. Fireworks are for sale.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/shop.jpg" width="100%" alt="The shop: a hot dog in sunglasses dances on the roof of a sports car"><br><b>Seven cars and a shop.</b> Style points buy paint, horns, a hot dog that dances on your roof, and a helicopter that drops you off at the start. The best things have to be earned. Nothing in the shop makes you faster, except that three of the bikes cost points too, and one of those does.</td>
    <td width="50%" valign="top"><img src="docs/pictures/cockpit.jpg" width="100%" alt="The view from the driver's seat of a lowrider at sunset, with a pineapple dancing on the dashboard"><br><b>Made for a steering wheel,</b> with force feedback, three pedals, and paddles that shift. A gamepad or a keyboard does it too.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/pictures/tuned.jpg" width="100%" alt="A lime green sports car, very low, with its wheels leaning in"><br><b>Your car, your way.</b> Mix a color of your own, let the car down and lean the wheels in. It gets you there no faster, only better looking.</td>
    <td width="50%" valign="top"><img src="docs/pictures/driver.jpg" width="100%" alt="A bearded driver made of felt, with a beanie and glasses, at the wheel of a small race car"><br><b>Your driver, too.</b> Seven of them to start with, and then faces, eyes, hair and clothes to choose from. They look where you look, and talk when you talk.</td>
  </tr>
</table>

There is music for every mode, and a commentator who is not impressed. The **leaderboards** are for this week's traffic
and for good, and the best rounds played alone can be watched. A few legendary cars turn up in the traffic on some nights. Whoever
steals one and finishes in it gets to keep it.

## Controls

| | Keyboard | Gamepad | Wheel (G29) |
| --- | --- | --- | --- |
| Gas, brake, steer | W S, A D | triggers, left stick | pedals, wheel |
| Handbrake | Space | A | clutch or square |
| Shift, if you want to | Q and E | X and B | paddles |
| Boost | Shift | RB | cross |
| Lob the ball | Ctrl | LB | L2 |
| Lean on a bike | K and I, or pull the mouse with its left button held | left stick, back or ahead | triangle, then gas or brake |
| Move your weight on a bike | | right stick (hold X to look around) | |
| Camera | Tab | Y | circle |
| Get out, in, or steal | C | D-pad down | arrow pad up |
| Horn | F | left stick click | R2 |
| Wave, dance | hold ` | hold the right stick | hold plus |
| All of them | H | Settings, Buttons | Settings, Buttons |

Everything can be changed in Settings, Buttons. **F12** saves a picture, and **F10** the last ten seconds as a video for your friends.

## More

- [Playing](docs/PLAYING.md): on foot, friends, voice chat, your own music, where things are saved
- [Your privacy](docs/PRIVACY.md): what the game sends, to whom, and what others can see
- [Running a server](docs/SERVER.md): settings, lobbies that are always there, bots, leaderboards
- [Building it](docs/BUILDING.md): what is where, tests, pictures, releases
- [PROMPT.md](PROMPT.md): the full design
- [Report a problem](https://github.com/anaremore/zoomer/issues)

## For parents

The casino plays for style points, which no money can buy, and Settings, Player turns its cards and slots off.
On a server, players can write to each other and, once they turn it on, talk. On `zoomer.naremore.com` that can be anybody. Nobody reads along, but everybody can be muted, blocked or reported.
Crashes and punches are cartoonish, without blood, and some signs joke about bars.

## Licence

The code is under the [MIT License](LICENSE). The typeface, Kanit, is under the
[SIL Open Font License](crates/client/src/fonts/Kanit-OFL.txt), and so are
[those on the signs](crates/client/src/fonts/Signs-OFL.txt). The songs in [music](music) were made
for Zoomer and may be shared freely.
