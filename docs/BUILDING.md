# Building it

[PROMPT.md](../PROMPT.md) is the full design. [TEAM.md](TEAM.md) is for working on several things at once.
You need a current [Rust](https://rustup.rs) (GitHub builds with 1.99.1), a C compiler and CMake. On Linux also
`pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`, or what they are called there.
If SDL says that XCURSOR or the like is missing, add `libxcursor-dev libxi-dev libxss-dev libxtst-dev libxrandr-dev`.

    cargo run                       # play: starts at the main menu
    cargo run -- --bot              # watch the computer play
    cargo run -p wheel_test         # check a wheel and its force feedback
    cargo run -- --fake-lobby       # try the lobby without a server
    cargo run -- --menu-shots DIR   # test every menu and save pictures of them
    cargo test --workspace          # everything that must never break, in under a minute
    python scripts/check.py         # what your change can have broken: its tests, then the menus

`cargo run` compiles the game itself without optimizing, so that a change is there in seconds. It is slower for it, so
measure and play with `--release`.
`scripts/check.py` shows only the pictures of the menus that changed, before on the left and after on the right. If they are right,
`python scripts/check.py --accept` keeps them to compare with. `all` checks everything, as before a merge.

Tests are few on purpose. A new one is only worth it if a break would be silent and costly: cheating, privacy, lost
data, broken updates, or games that no longer agree. Nothing that anybody sees or hears within a minute of playing.
`cargo test -p zoomer flicker -- --ignored` looks for surfaces that fight, after changes to what things look like.

`cargo run -- --stroll --screenshots DIR` has a bot show all of it,
and with `--doom` as well it shows flying out of a crash, the replay and what comes after.
`--menu-shots DIR --menu-part putt` walks only through mini golf, `--menu-part cut-up` through Cut Up, `--menu-part getaway` through Getaway,
`--menu-part party` through an evening of Party Night, `--menu-part downhill` through Downhill, `--menu-part tuning` through the page about tuning, `--menu-part today` through today's drive,
`--menu-part signal` through the signs of a bad connection, `--menu-part six` through a lobby of six, `--menu-part wheel` through mixing colors, `--menu-part solo` through the first start and playing alone, `--menu-part pages` through everything without a part of its own,
and `--menu-part rest` through all but mini golf. `--menu-part ends` shows only the ends of rounds,
best with `--size 3440x1440` and the like. Several go together with commas: `--menu-part ends,today`. Text that runs over the edge of its box or of the screen is a failure.
A walk has a clock of its own and waits for other threads (`crates/client/src/exact.rs`), so its pictures are the same each time.
What is made on another thread goes through `exact::aside`, and what rolls dice at the start asks `exact::chance`.
`--postcards scripts/cards.txt --into DIR` photographs every course, and `python scripts/course_cards.py DIR`
cuts the pictures on the cards of the events (`crates/client/src/courses`) out of those.
`--hurt engine=90,front-left=80` starts with those parts broken (0 to 100; also
`front-right`, `rear-left`, `rear-right`, `drivetrain`, `steering`, `nose`, `tail`, `left`, `right`). `--rain` makes it rain.
`--no-effects` is without motion blur, speed lines and paper, `--bass` holds the speakers at a hard beat, and `--page` has the page that waits for the graphics card in hidden runs too.
`--diagrams DIR` draws the part diagram of every car, whole and broken, as bare dots (`crates/client/src/diagram.rs`).

`--clips DIR` makes a clip in a hidden run and exits, for example with `--bot`, `--stroll --doom` or `--road 5`.
`crates/client/src/clips/rehearsal.rs` says how to choose the moment. `ffprobe FILE` tells what is in it.

## What is where

- `crates/sim`: game rules, with no rendering. Tuning values are at the top.
  Rounds must go the same way on every computer, to the last bit, so use `exact.rs` instead
  of the standard sine and the like. After changing the rules or a course, raise `RULES` (or `BIKE_RULES`, if only motorcycles ride differently)
  and run `BLESS=1 cargo test --release -p sim same_on_every_computer`. Without `BLESS`
  this checks a computer against the others.
  The numbers of every car are in `garage.rs`, and what all cars share is at the top of `car.rs`.
  `cargo run --release -p sim --example handling` measures how they all drive, before and after
  a change: turning, braking, lane changes, and whether a person who reacts as late as people do
  can hold a drift on a wheel, a gamepad and a keyboard. `-- coupe wheel drift` picks from that.
- Putt Palace, the putting course: the holes, their physics and the round are in `crates/sim/src/putt.rs`, whose top
  says what is what. `cargo run --release -p sim --example putt` draws the nine and tries thousands of shots at each,
  and `--example putt_cup` shows which balls drop into the cup and what the tide of hole 8 does.
  How hard they are for people is a question for the bots: `cargo test --release -p server --lib nine_holes -- --ignored --nocapture`
  plays them with all three skills in some seconds, and says what took how many strokes and why. See `bots/putt/tests.rs`.
  It is not in `Road::ALL`, as it is only for mini golf and has a card of its own among the events: `cargo run -- --road 5`.
  Its look is in `crates/client/src/palace` and is built from the holes, so what changes there changes here too: `ground.rs`
  is the felt and the walls, `props.rs` what stands on a hole, `tee.rs` its tee, `park.rs` the land around it, `shows.rs`
  what moves, and `quirks.rs` the small surprises. A hole gets its theme by name: see `Theme`.
- Cut Up, the endless highway: the road, its traffic and the score are in `crates/sim/src/cutup.rs`, whose top says how
  a road without an end fits in here. What it looks like is in `crates/client/src/highway`: `mod.rs` lays it 100 m at a time
  and takes it away behind the car, `build.rs` is what stands along it, one scenery a lap, three of them made of the
  parts of Midnight Spiral, Beach Boulevard and Rough Side, `show.rs` the score and the card at the end,
  and `watch.rs` all that friends add. What the server makes of a match of it is in `crates/server/src/rooms/cutup.rs`.
  It is in neither `Road::ALL` nor `Road::EVERY`, as it is a mode of its own and no course for the others:
  `cargo run -- --road 6 --race`.
  `--endless` keeps a run going after a crash, for looking at it and for measuring.
- Getaway, one robber against police: the rules and the referee are in `crates/sim/src/chase.rs`, how bots drive it in
  `bot/pursuit.rs`, and the rounds of a match in `crates/server/src/rooms/chase.rs`. What is on the screen and on the road
  for it is in `crates/client/src/getaway`. Alone there is a server inside the game: `crates/server/src/home.rs`.
  How fair it is: `RUNS=8 cargo test --release -p server --lib chases -- --ignored --nocapture` has bots play it on every
  course and counts who wins. `ROAD`, `PLAYERS`, `SKILL`, `DENSITY` and `KIND` (the robber's car) pick what to play.
  `cargo run -- --net-alone --road 0 --net-shots DIR --net-rounds 2` plays rounds by itself, with pictures of what happens.
- Car Meet, the lot in front of a mall: everything solid there is in the tables at the top of `crates/sim/src/meet.rs`, who comes and
  goes is in `crates/server/src/rooms/lot.rs`, and what it looks like in `crates/client/src/lot`. The cars in `LENT` are vehicles that
  anybody can try, and `Traffic::tidy` puts them back. Whoever rides along is on foot with `Act::Riding`: the
  server says who still has a seat (`offer_seats` in `lot.rs`), and `seat::within` is what they see. It is in neither `Road::ALL` nor
  `Road::EVERY`: `cargo run -- --road 10 --race`.
- Phil's odd jobs at the mall are only in the client: `crates/client/src/lot/jobs`. The rules, places and times are in `mod.rs`, what he
  says under `[phil]` in `people/lines.txt`. Nothing of it is sent. To see one: `job=2,1` in a list of postcards.
- DJ Mulligan's songs are `SONGS` in `crates/protocol/src/dj.rs`, with their lengths, and `music/mall/mall1.ogg` is the first one. Another one goes
  at the end of both, and a test compares the lengths. The server keeps the line (`crates/server/src/rooms/dj.rs`), and the list to pick from is
  `crates/client/src/lot/dj.rs`. The prices of a tip and the waits are in the first file too. The server only says which tip he took, and
  the game of whoever gave it pays then. To see it: `dj=2 points=500` in a list of postcards, and `dj=1` to `dj=7` for the rest.
- The Lucky Lie, the casino: `crates/sim/src/casino.rs` says what is solid, `crates/client/src/lot/casino` what it looks like. The rules of
  the games are in `crates/protocol/src/{cards,poker,slots}.rs`, the server deals in the files of the same names in `crates/server/src/rooms`, and
  `crates/client/src/lot/casino/table.rs` is the buttons and the money for all of them: `cargo run -- --net-alone --road 11 --race`. What
  those at the tables do about a hand is in `moods.rs` beside it.
- Downhill, four rounds without engines: the road, its bales, ramps and giant balls are the tables at the top of
  `crates/sim/src/downhill.rs`, and how bots drive it is in `bot/hill.rs`. `cargo run --release -p sim --example downhill` has the
  bot take everything on wheels down it, `-- golf fore` with a ball and a twist. The rounds are those of Party Night
  with other rules, in `crates/server/src/rooms/night.rs`. What it looks like is in `crates/client/src/hill`: `ground.rs`
  is the mountain and the road, `props.rs` what stands there, `shows.rs` what moves and is heard.
  It is in neither `Road::ALL` nor `Road::EVERY`: `cargo run -- --road 9 --race`. `--net-alone --road 9` plays all rounds.
- Quarry Drop: the ledges, jumps and blasts are the tables at the top of `crates/sim/src/quarry.rs`, where the height of
  everything is measured from the haul road beside the ledges. `cargo run --release -p sim --example quarry -- 3` has the
  bot take every car down it and prints speed, distance and landing for each jump. After changing a jump, look there first.
  Its look is in `crates/client/src/quarry` and follows from those tables: `ground.rs` is the rock and the roads,
  `props.rs` what stands about, `machines.rs` what works there, `shows.rs` what moves and is heard.
- How cars fly, land, lie on their side and are heaved back is in `crates/sim/src/tumble.rs`, for all roads that are
  `hilly`. `cargo run --release -p sim --example tumble` has the bot race every car there and counts what they come down
  on, `-- exits` sends them off a lip straight and across, and `-- trace` prints one such flight. How it is drawn is in
  `crates/client/src/tumbling.rs`, and how others hear of it in `crates/protocol/src/tilt.rs`. In a match,
  `--net-tip 20` turns a car over after so many seconds.
- Wheelies, endos and flips are in `crates/sim/src/tricks.rs`, with what they pay, and what each bike is good at is
  `Stunt` in its `CarSpec`. `cargo run --release -p sim --example tricks` has somebody with slow hands try all of them on
  every bike and prints how long they stay up, which jumps are long enough for a flip, and the points of a minute of it.
  Look there after changing any number. `trick=` in a list for `--postcards` films one.
- How the bikes ride is in `crates/sim/src/bike.rs`. `cargo run --release -p sim --example feel -- hold brake falls races` has
  hands that are late and clumsy try them: how far a slide goes for how long a brake, when braking drops them, how far from
  the bike the rider ends up, and how whole races go. Look there after changing any number.
- Movie Studio: which film is where, the falling fronts, the feet, the ramps and the paper stars are the tables at the top
  of `crates/sim/src/studio.rs`. All that moves there depends on nothing but the tick. Traffic keeps to the outer lanes.
  Its look is in `crates/client/src/studio`: `mod.rs` has the colors and the light of each film, which changes in the dark
  of the hangars, `sets.rs` the sets, `props.rs` what a film crew has, `cast.rs` the people, `shows.rs` what moves and is
  heard, and `credits.rs` what the screen behind the hole says.
- Final Approach: the belt and its suitcases, the wind of the engine, the jet and its wheels, the ramps and the roofs are the
  tables at the top of `crates/sim/src/airport.rs`. All of it depends on nothing but the steps since the
  green light (`World::beat`), in a round of 24 s, so that a ranked round alone and a match meet the same jet. `LANDS` says
  when the jet is down (the client draws it a little above the runway, see `SKIMS`), and `cargo run --release -p sim --example bots -- 20 coupe airport race` tells how many bots see it from
  close by. Without `race` it compares their strokes with par. Traffic keeps to the outer lanes. Its look is in
  `crates/client/src/airport`: `mod.rs` has the light, from before sunrise to the morning behind the cargo plane, `hall.rs`, `apron.rs`,
  `hull.rs` and `runway.rs` the places, `jet.rs` the planes and `shows.rs` what moves and is heard.
- Divot Downs, the dirt oval: `crates/sim/src/dirt.rs`, whose top has the oval, the numbers of the way through its middle, its jumps and
  its bank. It has two routes, and each is a `Road` of its own in the same place: the Long Game (`DivotDowns`) is the oval alone, and in
  the Short Game (`ShortGame`) every lap goes through the middle. Only the first is in `Road::EVERY`. `Road::routes` and `Road::listed`
  lead from one to the other. The middle has a stretch of `s` of its own, far past the last lap. Whoever drives in gets
  other numbers from one tick to the next (`dirt::between`) and stays in the same place. So `s` does not say who is ahead there: ask
  `Road::progress`. `cargo run --release -p sim --example dirt -- coupe dirtbike` has the bot drive both and prints the times.
  Its track is drawn in `crates/client/src/dirt/mod.rs`, and the lawn, the club, the stand, the lamps and the night in `downs.rs`.
- Bunker Hill, the motocross track, which hands everybody the dirt bike: `crates/sim/src/motocross.rs` has the bends, hills, jumps and banks,
  and how fast the bot dares to jump (`LANDS`). The same example with `hill` rides it. Drawn in `crates/client/src/dirt/hill.rs`.
- `crates/identity`: the player's key, and signed records of rounds.
- `crates/client`: the game window, input and wheel feel.
- Today's drive is not in the main menu yet: see `OPEN` in `crates/client/src/daily.rs`. The cards are `DECK` there, and the date alone decides which one it is. Two versions with
  other cards would split the players, so only change them in a release that raises `RULES` or `VERSION`. After that, and after
  changes to the rules, a course or a car, `cargo test --release -p zoomer daily -- --ignored --nocapture` has the bot drive
  every card three times and prints how long it took. If it doesn't get to the end of one, change that card and not the test.
- What it looks like in the vehicles from the road: `crates/client/src/cabins.rs`. A `Cabin` says what somebody really sits
  in, and its colors. A `CarKind` does not, as a limousine and a lowrider are both a `Sedan` to the rules.
- Shop: `ITEMS` in `crates/client/src/shop.rs` is the list of everything style points buy.
  To add something, add one entry after the last of its kind, with its shape in `trim.rs`,
  `people/parts.rs`, `people/glasses.rs`, `people/moves.rs`, `audio/horn.rs` or `epic`.
  A few horns are files that `audio/horns/make.py` makes.
  `Shelf::aisle` says which tab of the page its kind is on, and with it whether it stays on the car (Car and Extras) or goes
  along from car to car. `Settings::outfit_in` says what shows in a car. The page, saving, and showing it to the other players
  follow from there. `cargo run -- --showroom FILE --car 0 --wear "gold flames donut"` takes a picture.
- Colors that players mix: `menu/dial.rs` has the wheel, in the shop and on the page of the driver, and
  `protocol/src/dye.rs` which colors there are. A car keeps the last one behind what it has on, as `mix_409AA4` in the settings file, and clothes
  have `#409AA4` in place of a name. In a list for postcards `wear=mix_409AA4` puts one on.
- Tires: `crates/client/src/tires.rs` draws those of all cars, and the traffic has plain ones. `wear=tires_slick`, `tires_drift` or
  `tires_offroad` puts others on in a postcard. How they drive is in `crates/sim/src/tires.rs`, and `tread.rs` has the picture on the page. At speed `spun.rs` takes away whatever repeats on its way round.
- Springs: `crates/client/src/springs.rs` says how soft each car and bike is, and how far its wheels travel. It is only drawn.
- Tuning: `crates/client/src/tuning.rs` says how low each car goes and how its wheels lean, and `menu/tuning.rs` is the page. The
  car's entity comes down with all that is on it (`Lows` has by how much right now), and its wheels go up by as much in its own
  space. What stands on the road beside a car has to take that into account. The choice travels in `Wear` as a `Tune`, and
  of height and camber `crates/sim` knows nothing. A new or changed car: `cargo test -p zoomer how_low -- --ignored --nocapture` finds its
  numbers for `fit`, and a test checks that no tire goes through the metal. `--wear "tune_slammed tune_leans_lots"` shows it.
  Those in `Tune::lifts` can be lifted, which is the same with a car that comes down by less than nothing. `lift.rs` has their
  larger wheels and what is under them: in one with the car where it stands still, and in seven parts that follow the wheels
  where it drives.
- Tires: `crates/sim/src/tires.rs` has the numbers of the four kinds. Street has to stay as it is to the last bit, or all
  leaderboards start anew. `cargo run -p sim --example handling -- tires` measures how each kind holds, and `-- slides` how long it can be
  kept sliding. A recording says which it was driven on, and the boards take only street (`Unfit::Tires`). The picture on the page is
  `crates/client/src/tread.rs`.
- What is earned and not sold: `FEATS` in `crates/client/src/feats.rs` has a line for each, with the name of its
  counter in the settings file, the item, what to do, how often, and what counts. The item itself is an
  `earned` one in `ITEMS`. Never change what a counter is called or means.
- What moves: `crates/client/src/epic` holds the hole shows (`blasts.rs`), the roof buddies
  (`buddies.rs`) and the bobble heads (`bobbles.rs`). Each is a table of parts and a function that says
  where they are at a moment. The place on the roof and on the dashboard is found by itself for every car.
  `cargo run -- --reel DIR --items "blast_kraken buddy_rex+bobble_goat" --scene end --moments "0.5 1 2"`
  takes pictures of them in motion. Scenes: `shop`, `end`, `line`, `drive`, `hood` and `cockpit`.
  With `--time` it prints how long frames take.
- Emotes: the poses are in `crates/client/src/people/gestures.rs`, and at the wheel in `people/seat.rs`. The pictures
  of them are drawn in `emotes/pictures.rs`. New ones and new dances also count in `protocol::GESTURES` and `DANCES`.
  `cargo run -- --emotes DIR --moments "0.6 1.4"` takes pictures of all of them at the wheel, with `--on-foot` standing, and
  with `--open` of the wheel. `--only "wave dance:robot"` picks some.
- Whoever is thrown through the air is a rag doll (`crates/client/src/ragdoll`), at most six at once. That is only how
  it looks: players are pulled to where the rules have them, and nothing of it is sent. `flung=`, `meets=` and `evict`
  of `--postcards` stage it. `cargo test --release -p zoomer what_it_costs -- --ignored --nocapture` measures them.
- Clips are in `crates/client/src/clips`. The last seconds of the world are kept (`keep`), and drawn again from there
  while nobody drives (`draw.rs`), with sound that is mixed anew (`audio/tape.rs`). What counts as a moment, what it
  is called and how it is filmed is in `cut.rs`. The encoders are those of the system: Media Foundation on Windows,
  AVFoundation on macOS, an installed `ffmpeg` on Linux. Whatever draws the world must be in the set `Cast`, and what
  is laid over it in `Told`, or it shows the wrong one while a clip is made. A clip and the replay of a crash are an
  older world, so a system in `Cast` that remembers something of the round puts that aside with `film::Aside`.
- Car doors are in `crates/client/src/doors`. A door is cut out of the finished shape of a car, with its paint and
  dents, and only while somebody uses it (`swing.rs`). A new car needs a line in the table of `door` in `mod.rs`: where
  the seams are, and which kind of door it has. How people get in and out is in `entry.rs`, as places over time.
  `cargo run -- --doors DIR --only "0:out 0:in:back van:steal"` takes a picture of every third frame, and
  `rehearsal.rs` says what else it can do. `hood` cuts out the hood in the same way.
- Words and numbers on cars are in `crates/client/src/livery.rs`. They are drawn flat, and `Hull::wear` or `livery::sides` bends
  them onto the metal. `ink` picks a color that can be read on the paint, `parted` leaves room for the gap between two doors, and
  `plain` is for traffic, with fewer triangles. Look at words on a field dented too (`hurt=left=95,tail=95`): they need the
  distance `OVER`, and large flat metal under them `finer`.
- Repairs are in `crates/client/src/mend`. `acts.rs` says who has what in which hand and how far the part is, all from
  how much is done, so the rules alone decide how long it takes. `tools.rs` draws what they work with.
  `cargo run -- --repairs DIR --only "0:front-left=90 1:engine=90:near"` takes pictures, see `rehearsal.rs`.
- Whoever stands about is in `crowd.rs`, and `crowd.wesl` moves them, so that they cost the processor nothing. It works out
  every joint once for each picture, and their corners look it up, so a new move costs next to nothing either. With
  `strolls` somebody walks to another place and back, `both` makes it two, and `ring` puts two or three together who talk.
  `whoever_walks_has_room` in `lot/mod.rs` says what stands in their way.
- What goes with a car or a ball while it drives is there too: `smoke.rs`, `balls.rs`, `entrance.rs` and `midas.rs`.
  They work on `crowd.rs`, a list of who is in sight and what they have on. Anything in the air
  is a puff from `puffs.rs`, of which there are never more than a few hundred. Paint that moves is a surface
  of its own in `shaders/living.wesl`. Lists for `--postcards` with `slide=` and
  `act=intro` are the quickest way to look at these.
- Trying something from the shop starts a round of its own. Its points don't count, nothing is
  recorded, and what was worn before comes back after it.
- Other players get to see how often somebody cut up traffic (exact up to 99, then in hundreds), and the looks of the last player they beat,
  only if the bobble head that shows it is on. The game sends nothing of it otherwise.
- Legendary cars: `Road::legend` says which belongs to a course, `crates/client/src/legends`
  holds the bodies of three of them and all five drivers, `people/lines.txt` what they say.
  After changing any car, `cargo run --release -p sim --example balance -- 24` has the bot
  drive every car on every course and prints how far each is from the average.
- `crates/wheel`: SDL3 wheel input and force feedback, with a hard force limit.
- `crates/protocol`: the messages. Raise `VERSION` whenever they, the course or
  the rules change; mismatched players are told to update.
- `crates/update`: what the updaters of the game and the server share. `crates/release`: the owner's tool that signs a release.
- `crates/server`: rooms, in memory only, and leaderboards in a file if you want them. `signal.rs` says how good
  a connection is, and `crates/client/src/connection.rs` when to show it on the road. [SERVER.md](SERVER.md) has the rest.

Drivers are in `crates/client/src/people`. To add a hat, or any other part, add one
entry with its shape to the end of its table in `parts.rs`. What people say is in
`lines.txt`, and the ready-made drivers are in `cast.rs`. `--driver 0` to `--driver 6`
picks one of those from the command line.

There are two of everybody. From close by (in a car, on foot, those one walks up to) they come from `parts::speaking`: heads and
hair from `heads.rs`, bodies and hands from `fine.rs`, clothes from `clothes.rs`, Gus Woolly from `woolly.rs`. In a crowd and in
traffic it is `parts::build`, with simple heads. Felt is one of the skins: `woolly.rs` sews everything on such a head for Gus,
who is round, and `heads::Mold` presses it into the other shapes, so what is new there fits all of them.
A new part is drawn for both, asks `kit.near()` which one it is for, and
under a hat (`kit.tucked`, `kit.low`, `kit.band`) hair is only what comes out below it. `rig::spawn` has them made on another
thread and keeps those made lately, so they are there a picture or two later. After changes: `flicker heads`, `mouths`, `people` and `clothes`.

Mouths open as loudly as the voice chat that arrives (`Voice::mouth`). Nothing more is sent for it. Which lips go with it
is read from the sound (`voice/lips.rs`, with the copied library in `crates/lipsync`), for everybody who has lips: `parts::has_lips`. The page
of a driver has its rows in the order of `Slot::ROWS`; `Slot::ALL` is the order on the network and in the settings, where new
ones go to the end. In the settings file the beard is still called `face`, and the face `shape`.

## A new course

1. The road, its number, name, par and bends are in `crates/sim/src/road.rs`. The number goes at the end and never changes.
   Put it into `Road::EVERY`, so that `cargo run -- --road N` finds it. The compiler names most other places that need a line.
2. What is dangerous there is a table in a file of its own in `crates/sim/src`, like `quarry.rs` or `airport.rs`, and the bots
   learn about it in `bot.rs`.
3. The look plugs in at `crates/client/src/courses.rs`, whose top says how in eight steps. It lives in a folder of its own.
4. Its songs are a folder in `music`, its film is in `flyover.rs`, and its two cards are in `menu/events.rs`.
5. Into `Road::ALL` last, when everything under "A course" in [DONE.md](DONE.md) is a yes.

## Tests

Write a test only for what would really hurt and nothing else would notice: safety of the
wheel, cheating, hostile messages, passwords, lost saves, wrong scores, computers that
disagree. Not for looks, wording, sounds, how a car feels, or numbers that are there to be
tuned, and not with real time to wait for. Look at those in the game instead.

`cargo run --release -- --along --race --steady --road 1` has the bot drive a course in a hidden window
and prints how long frames take on every 100 m of it. `--at 1000 --until 1300` does only that part.
On the endless highway (`--road 6 --endless`) `--until` is in seconds, and it also prints whether anything grows.
Nothing else should be running, and a laptop without a fan has to be cool.
On a Mac hidden runs ask for full speed, as macOS slows down hidden programs after half a minute.

    cargo run -p server             # a server on port 8080
    cargo test -p protocol -p server
    cargo test -p zoomer net::      # a whole match over a bad network, about 30 s

Two windows, no hands: start a server, then
`zoomer --net-create --net-server ws://127.0.0.1:8080` prints a lobby code for
`zoomer --net-join CODE --net-server ws://127.0.0.1:8080`. The bot drives both, and
the wheel is left alone. `net/auto.rs` lists more switches,
such as `--net-voice` to talk with a made up voice. With `--party` on both it is a whole Party Night
of about 13 minutes, and the lines beginning with `night:` have to be the same in both.

## Sounds of voices

    ZOOMER_WAVS=<folder> ZOOMER_SAID=<48 kHz mono WAV> cargo test -p zoomer voices_takes -- --ignored

writes what they are like when somebody passes, far away, in a tunnel, after a crash and so on, with each of the three settings.
`voices_cost` prints how long that takes. Where voices come from is in `audio/around.rs`, what is done to them in `audio/voices.rs`.

## Sounds of Putt Palace

    ZOOMER_WAVS=<folder> cargo test -p zoomer putt_palace_takes -- --ignored --nocapture

writes each of them to a WAV, and half a minute of five holes with and without something like music.
`audio/caddie.rs` decides what is heard by watching the balls, so the rules needn't report a knock.

## The logo

`crates/client/logo/logo.svg` has its shapes, and everything else is drawn from them: the title of the menu and that on clips
by the game itself (`src/logo.rs`), the rest by Python with Pillow. That file may only use what both can read, which the
top of `logo.py` says. What the icon has besides the Z is in `icon.svg` there. After changing either:

    python crates/client/icon/icon.py crates/client/icon
    python crates/client/logo/logo.py docs/pictures/logo.png
    scripts/pictures.sh banner

The tag line in the menu is `TAG` at the top of `src/logo.rs`, and `SHOW` there turns off how the name comes in.
`cargo run -- --menu-shots DIR --menu-part logo` takes pictures of that, and of the menu over several courses.

## Pictures for the README

    scripts/pictures.sh             # all of them, in docs/pictures
    scripts/pictures.sh spiral      # one, or all whose names begin like that

`scripts/pictures.txt` says what is in each: the car, the place, the moment and where the camera is, in words that
`crates/client/src/postcards.rs` explains. After a
change to how the game looks, run it again and look at them before you commit. It needs ffmpeg, and Python with Pillow.

With `--film` the same cards become films with sound, however slow the computer is. `scripts/trailer.txt` has those of the
trailer, and how to film them.

The silly rules of Party Night have such pictures too. `scripts/rules.txt` says what is in each and how to take them, and
`scripts/rule_cards.py` puts them into the game.

## Downloads for a release

1. Raise `version` in `Cargo.toml`, run `cargo check` for the lockfile, and get both on `main`.
2. Push a tag with the same number, `git tag v0.1.0 && git push origin v0.1.0`, or choose Actions, Release, Run
   workflow. GitHub then makes the game and the server for Windows, Mac and Linux, in about an hour. It unpacks and
   starts each of them, and checks that all six come from the same commit.
   When Windows is built, the run waits for a yes from the owner to sign it: Review deployments, release, Approve and
   deploy. If GitHub had no Mac to spare, "Re-run failed jobs" makes only what is missing.
3. They wait in a draft that only owners of the repository see, with their SHA-256 sums. Write what is new into its text,
   below "What is new". Players see up to 6 lines of it in the game, 90 letters each. Don't start anything from it yet.
4. Sign it, see below. The tool checks the downloads first and then says where they are, so that you can try them before you
   say yes. Then publish it on the releases page. If you let it run again, delete the draft from before.

- The version is in one place, `Cargo.toml`. GitHub stops if the tag or one of the programs says something else.
- The files have the same names in every release. Each has one folder in it that can be replaced as a whole:
  `Zoomer` or `Zoomer-server`, and for the Mac `Zoomer.app` in that. Nothing in it belongs to the player.
  `CONTENTS` in `crates/update/src/unpack.rs` lists every file. From 0.3.0 on, copies refuse to update to a download
  with other files than they know, so put what is new inside the program instead.
- A copy from there knows its tag (`protocol::RELEASE`). One that was built from the source has none.

- `scripts/download.sh` makes both for the computer it runs on, in `target/download`, and `scripts/smoke.sh` tries them.
  On Windows they run in Git Bash. They need cargo-about 0.9.3 (`cargo install cargo-about --locked`), and Python on Windows.
  On Linux: `musl-tools libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev cmake`, and
  `rustup target add x86_64-unknown-linux-musl`, as the server for Linux needs nothing of the system it runs on.
  The game needs the glibc of the Linux it was built on, so build it on an old one: Ubuntu 22.04 has 2.35.
- `--version` says of the game and of the server which version, protocol, rules and commit it is.
- `scripts/check_exe.py` stops it if the program needs a library that a clean Windows doesn't have, opens
  a console window, or names a folder of whoever built it.
- `scripts/licences.sh` collects the licences of all libraries. It stops at one that isn't in
  `release/about.toml`, so look whether a new one goes together with ours before you add it there.
- These copies are built with `--profile player --features player`. They have no console: what they would say is in
  `zoomer.log` next to the settings, and that of the time before in `zoomer-before.log`. Automated runs
  write to whoever started them, as always.

## The public server

`zoomer.naremore.com` is made from the branch `live`, which is always a published release. When you publish one,
`.github/workflows/live.yml` waits until nobody plays, half an hour at most, moves `live` to it, and looks whether `/health`
says the new version. The host builds the server whenever that branch moves, which takes some
minutes, and then changes it, also if somebody has begun to play meanwhile. It needs `ZOOMER_REPORTS_PASSWORD`, as the game
says that players can be reported there.

- If it fails, GitHub writes to you. Look at the host first, then Actions, Live server, Run workflow, with the tag.
- Never push to `live` by hand, and never make it go back: a bad release is replaced by a better one.
- `main` can go ahead as it likes. It never reaches the public server by itself.

## Signing a release

Games and servers only update to a release that its owner signed. The key for that is on the owner's own PC and
nowhere else. Its public half is in `KEYS` in `crates/update/src/lib.rs`. Without one there, nothing updates itself.

Once, in PowerShell or another real terminal (not Git Bash), as it doesn't show the passphrase:

    cargo run --release -p release -- key

This makes `.zoomer-release/release.key` in your home folder, locked with a passphrase, and prints the line for `KEYS`. Commit
that line. The first release that has it can only be got by hand. All after it come by themselves.
Keep a copy of the file somewhere else. If the file or the passphrase is lost, everybody has to get the next release
by hand. If somebody else may have both, make a new key and tell people to get the next release by hand.

For every release, from the commit it was made of:

    git checkout v0.2.0             # or the commit that the draft names
    cargo run --release -p release -- sign v0.2.0

It gets the six downloads of the draft with [gh](https://cli.github.com), compares them with their sums, looks whether anything
is in them that doesn't belong there, and shows everything. GitHub has to vouch that the release workflow made all six from the
commit that is checked out here. Only then, and only on Windows, it starts the two for this computer to ask for their version.
After a yes it writes `zoomer-update.signed`, and after another it puts that into the draft. It never publishes.
`--folder FOLDER` signs files that are here already, after the same checks.

- Your signature says "these files are mine", whoever made them. So look whether the run under Actions was yours
  and the commit is the right one. Try the downloads when the tool asks whether to sign them, and not before: use those in the
  folder that it names.
- Upload nothing new to a release after signing it: the sums wouldn't fit any more, and nobody could update.
- To take back a bad release, publish a better one with a higher number. Nobody goes back to a lower one.
- To change the key, have the old and the new one in `KEYS` for one release, signed with the old one.

To try it all without GitHub, `ZOOMER_TRIAL=1 ZOOMER_RELEASE=v0.2.0 scripts/download.sh` makes copies that take their
updates from `ZOOMER_TRIAL_HOME` (`http://127.0.0.1:PORT/...`) if signed by `ZOOMER_TRIAL_KEY`. `ZOOMER_TRIAL_BROKEN=v0.2.0` makes
that version fail at its start. `Zoomer --trial-update --player FOLDER` updates by itself in a hidden window (with `--show` in one that you see). Such copies say TRIAL in their `--version`. The
signing tool, `scripts/smoke.sh` and GitHub refuse them.

## An app for macOS

    scripts/mac-app.sh              # makes target/Zoomer.app
    ditto -c -k --norsrc --noextattr --keepParent target/Zoomer.app Zoomer-mac.zip

- The app holds all it needs and runs from any folder. It is for the kind of Mac it was made on.
  The version comes from `Cargo.toml`.
  The first time takes a while: it builds in a folder of its own, `target/app`, so that the program
  doesn't name the folders of whoever built it.
- The songs in `music` are inside the program, as they are in every copy for players (`--features player`).
  Any other build reads them from that folder.
- It is signed ad hoc, without a certificate from Apple. So macOS stops a downloaded copy the first time:
  open it once, then allow it under System Settings, Privacy & Security.
- `crates/client/icon/icon.py` draws all the icons, see The logo.
