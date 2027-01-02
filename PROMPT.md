# Build "Zoomer": online highway golf at 150 mph

Build a native desktop multiplayer game in Rust. You drive a fast car through
dense highway traffic, and the car is your golf club. Hit a giant ball down the
road, chase it through traffic, and get it into the hole at the end. Being fast
matters, and so does using few hits.

Each road is a self-contained course, like one hole of golf, with its own tee,
par, hazards, and finish.

Three things matter most: hitting the ball feels great and predictable, driving
feels great with real force feedback on a wheel, and the frame rate is smooth.
When something has to give, cut content, not those.

My wheel: Logitech G29 (900 degrees, three pedals, paddle shifters). Friends' wheels: unknown.

## Platforms
- Windows is the primary platform. Linux is supported. macOS is best effort, and
  force feedback is not required there.
- Friends download a zip, run it, and enter a lobby code. No installer or account.
- GitHub builds the downloads and puts them into a draft of a release (`.github/workflows/release.yml`): the game
  and the server, each for Windows x64, Macs with Apple silicon and Linux x64, all from one commit. They
  need nothing installed, have no console window, and don't say who built them. They aren't
  signed, so the first start needs a click more. "Read me first" in the zip explains it.
- For the Mac `scripts/mac-app.sh` makes `Zoomer.app`. It is signed ad hoc: without a paid
  certificate from Apple, friends have to allow it once in the system settings.
- Both update themselves from the releases, the game after asking and the server while nobody is there
  (`crates/update`). They only take what the owner signed on their own PC, with the same kind of signature as
  players have, so the account on GitHub is not enough to send anybody a program. What was built from
  the source never replaces itself, nor does a server in a container.
- The game and server compare protocol versions and show a clear "update needed"
  message when they don't match, with the address of the downloads.

## Core loop
1. Create a lobby and get a short code. Friends enter it to join.
2. Pick a car, color, and ball. The host picks one course or a round of several,
   and traffic density.
3. Everyone tees off together after a countdown, each with their own ball, on the
   same road in the same traffic.
4. Hole out. After the first player finishes, the rest get a limited time.
5. Scorecard after each course, running total for the round, one-click rematch.

## Driving
- It should feel like a real sim: weight shifts under the brakes, tires slip before
  they grip, power slides the back out, and slides are caught on the wheel.
- The nose goes where it is pointed. At the limit the car runs a little wide, and the
  driver changes that: lifting off or braking into a bend tucks the nose in, power widens
  the line or brings the back round. At highway speed it stays calm with any steering.
- A drift can be started with power, the handbrake, a gear change, a lift or a flick, held
  with gas and countersteer, and lost by flooring it. A decent player can hold one all the
  way up Midnight Spiral after some practice, on a wheel, a gamepad or a keyboard. No rails.
- "Steering and stability" in Settings: Relaxed, Normal or Sim. Normal slows down how fast
  a slide grows and countersteers in part, never all of it. Relaxed does more of both and
  holds the gas back when the wheels spin. Sim does nothing for a steering wheel, and only
  a little countersteering for thumbs and keys. None of them say how far a slide goes.
- The tires (`car.rs`): grip falls gently past its best, and is shared between pulling,
  braking and cornering. Weight moves on springs, and the same numbers lean the body and
  the camera. What differs from car to car is in `garage.rs`, with what each number does.
- The handbrake starts slides and whips the car round. Holding it with the gas at a
  standstill gives launch control. Turning round takes one move inside the road.
- The gravel shoulder slows cars down, so it is never a fast lane.
- Use a custom vehicle model at a fixed timestep of at least 240 Hz with render
  interpolation, not a general physics engine. Model front tire slip angle,
  lateral force, load, and self-aligning torque, since force feedback needs them.
- Everyone picks automatic or manual gears before every round, next to the car. The automatic is
  the default, and the last choice stays.
- Automatic gearbox, with an optional manual on Q and E, the paddles or an H-pattern
  shifter. Cars have reverse.
- Five views: behind the car (default), further back, cockpit with the steering wheel
  and the driver's arms, dashboard only, and hood. Convey speed through FOV,
  subtle shake, wind audio, and roadside detail. Include a reduced-motion setting.

## The start

- Players line up on a grid (`grid(slot)` in the sim), three side by side and the others behind
  them. Those have 13 m further to go, so chance decides the places in the first match, and then
  the winner of the last one starts at the back. Mini golf, Getaway and meets have places of their own. Traffic
  going their way is held in a queue behind the grid and none is ahead of them until
  everyone has gone, so no traffic ever drives through a waiting car.
- Crossing the line plays a short slow-motion cinematic made in the game, about four
  seconds: a low camera at the line as the car comes past, then a close pass around the
  car and driver as it rolls on, then the result. In golf the camera is at the hole as the
  ball drops. Any confirm button skips it. The clock stops at the line, so it never costs
  time, and online it only plays for whoever finished: the match goes on for the others.
- The finish makes a point of the style being banked: the round's points count up large
  during the close pass, split into near misses, drifts and the rest, then drop into the
  player's saved total. In golf it also shows the strokes they took off.
- Alone, the result is a card on the right (`results.rs`), never over the driver's face, in the order of
  what matters: the result, large; how it compares with the player's best; one next goal (the place above on the board, else
  the target of the course, else nothing); the style; at most two lines of news; and what to do next as real
  buttons, "Go again" first. A number that isn't known is never shown. Text on it always wraps inside the card.
- Personal bests last: one for each course, mode, amount of traffic and version of the rules, in the settings
  file. Rounds with the bot, replays, things tried on and altered starts don't count.
- The tip about a course's legendary car shows after the first finish there and then after every fifth, and
  never next to better news.
- Before the countdown a 7 second cinematic shows the cars: along the front bumpers,
  down the side, then down over the waiting traffic to behind the player's car.
  Solo players can skip it. Restarting skips it. Online it always plays, in step for
  everyone, as part of the server's countdown.
- Characters must be visible sitting in their cars here, above all in multiplayer.
- The front tires turn with the wheel, also while waiting on the grid.

## Input
- F12, unless the player chose something else, saves a picture of the game as it is on screen, in the folder "Zoomer" among the player's own
  pictures. They are numbered, and none is ever overwritten.
- F10, unless the player chose something else, saves the last 10 seconds as a video in the same folder. It is drawn anew when
  nobody drives, so it never costs a frame: the ordinary view, slow motion from outside for the moment itself, and a title
  at the end. No names, no chat, and never a voice.
- Keyboard, gamepad, and steering wheel, hot-swappable mid-race. All controls are
  rebindable, with a live input display in settings.
- Settings, Buttons lists everything there is to do, each kind of device apart, with up to two
  places for each. Choose one and press the new key, button, paddle, pedal or stick. If something
  else had it, the two change places, and the page says so. The same press again takes it away.
- Finding the way in the menus never changes: arrow keys, Enter and Esc, the arrow pad and A, the wheel's
  dial, cross and Options. So nobody can lock themselves out, whatever device they have.
  Whoever has nothing to press waits 10 seconds, and everything stays as it was.
- All hints on screen say what the button is really called: by the player's keyboard layout, and as
  it is printed on an Xbox, PlayStation or Switch gamepad, or on the wheel.
- The settings only hold what differs from the usual. Whatever can't be read there is the usual again.
- Keyboard: smoothed steering and gas, with less steering angle at speed.
- Looking around the car: drag with the right mouse button, the right stick on a
  gamepad, or the arrow pad on the wheel. The view returns by itself while driving.
- Tab changes the view, Y on an Xbox controller, circle on the wheel. The rest of the
  gamepad: triggers for gas and brake, A handbrake, RB boost, LB lob, B and X gears up and down,
  so that nothing takes the thumb off the steering, left stick click horn, D-pad up siren, Menu pause.
- Gamepad: analog steering and triggers, adjustable deadzone and response curve,
  and rumble.
- Wheel: guided setup (turn left/right, press each pedal, pull each paddle) that
  detects axes, inverted or combined pedals, and resting positions. Support pedals
  and shifters that appear as separate USB devices. Save per device.
- Wheel steering is direct: no smoothing or speed-based steering reduction, except with
  "Relaxed". It is finer around the middle than towards the end. Offer
  rotation range, linearity, and pedal deadzone settings.

## Force feedback
- Use SDL3's haptic API through its Rust bindings for wheels. Use it alongside
  Bevy's window, and use one library for all controller input if that avoids
  conflicts over devices. Keep it behind a small trait so a vendor SDK or raw
  DirectInput can replace it.
- Drive the wheel mainly with one continuously updated constant-force effect,
  computed from the physics rather than from canned animations:
  - Self-aligning torque that builds with cornering load and goes light as the
    front tires lose grip, so I can feel the limit.
    In a slide it pulls into the countersteer. Up to 5 degrees it only pulls to the
    middle, or a wheel that is let go of at speed starts to swing by itself.
  - Damping and friction for stability at speed and when nearly stopped.
  - Subtle road texture, curbs, scrapes, short impact jolts, and a
    thump on ball hits that scales with power.
- Update from a dedicated thread, independent of frame rate, at the highest rate
  the device handles reliably. Never let a slow device call block the game.
- Settings: overall strength, separate gains for each component above, minimum
  force, smoothing, and invert direction. Show a live force graph with clipping.
- Safety: start at low strength, enforce a hard force and rate-of-change limit,
  and ramp in after spawning. Zero all forces on pause, focus loss, respawn,
  disconnect, exit, and panic. A watchdog zeroes force if physics stops updating.
- Detect device capabilities at runtime. Without force feedback, the game must
  still be fully playable.

## Modes
- Golf is the main mode, described below. Race is the second: no ball, and the first
  car to the end of the course wins.
- Both use the same courses, traffic, cars, near misses, boost, and style. In Race,
  style never changes the result; it only builds boost and lifetime style.
- Planned: pursuit modes, with police against runners. The police car and its siren
  are already in the game for this.
- The host picks the mode for each match. New modes must reuse the same courses.

## Cars

Players pick a car before a round: coupe, muscle car, pickup, golf cart, ice cream
van, bus or police car. More can be added in `sim/src/garage.rs`. Each differs in size, speed,
grip, hitting power and how hard a knock it survives. These seven are
unlocked from the start. Special cars are unlocked by stealing one on the road and
finishing a race in it. Every car should stay within 8% of the average bot score in both
modes, so a silly car is never a wrong choice. No test holds them to it, so measure it with the
bot after changing a car. Decided: the bus may stay 5-6% slower since damage came. Every car has its own engine and horn sound, and
the police car also has a siren with flashing lights. Other players hear them too.

Each of the first five courses has one legendary car that belongs to its theme and is found nowhere else. Quarry
Drop, Movie Studio and Final Approach have none, and a new course doesn't need one. For those cars:
- Exactly one drives in the traffic of its course, not in every round, at a different
  place each time. It has its own body, paint, engine, horn and a small light or shine
  that gives it away from afar. The commentator hints when it is near.
- Its driver does not give it up lightly: they flee, dodge and trash talk. Steal it and
  finish the round in it to unlock it for good. Decided: dents and broken parts don't
  matter, as long as it still drives to the finish.
- A chase takes about 15 seconds: with somebody close behind, the driver loses their nerve,
  stops for 8 seconds and then drives on. They never flee near the finish. Traffic slows
  players down more than one would think, so the car has to start close to the grid.
- Knocked off the road it stays where it stopped until somebody takes it, unlike other
  wrecks: one careless bump must not take it away from everyone.
- It stays within the same 8% balance as the rest. What makes it special is looks,
  sound and one odd trait, never an advantage online.
- The course menu shows it as a black outline on the turntable until it is unlocked.
- Players must see which cars count. Decided: getting into an ordinary car says "Just
  borrowed", where a special one says to finish in it to keep it. The results say which car
  was unlocked, or hint that this course still has a special one to find. Ordinary traffic,
  the everyday lowriders too, can't be kept.
- Online the server places it, so everyone sees the same one and can fight over it.
- Long Drive: "The Albatross", a salt-flat speed record car, long as a bus. Coast Bends:
  "La Bogetta", a tiny 1960s open racer from Porto Bogey with a wicker picnic basket. The
  rough side of town: "The Shot Caller", a candy-paint lowrider that hops on its
  hydraulics. Midnight Spiral: "The Dogleg", a wide white drift car with a lime light
  underneath. Beach Boulevard: the "Sandpiper", a wood-panelled surf wagon whose boards
  fly off the roof.

Collisions are real physics for everything on the road: position, angle, speed and
weight decide who goes where, and wrecks can take others with them. A bus shoves cars
and vans aside, and trucks stop nearly everyone. Paint and other cosmetics come later.

## Golf
- The ball is a solid object. Where it meets the bodywork and how fast decide where it
  goes, so small changes in line change the shot. No snapping, no guaranteed shots.
- The ball is never reset. Miss it and you turn round and go back through oncoming
  traffic. Every road is two-way for this reason.
- Score per course is your time plus 5 seconds per stroke. Lowest wins, so the
  first to finish doesn't always win. Show par as a target score.
- The car is the club. Speed at impact sets power, and contact point and heading
  set direction. A big drive needs a fast run-up through traffic. A putt needs a
  gentle tap.
- Two shots: a low drive by default, and a lob while holding a button, for
  clearing traffic, barriers, and gaps.
- The ball is about 1.5 m across, always easy to spot, and barely slows the car.
  A full-power drive should take roughly 8-12 seconds to catch.
- Predictable beats realistic. Show the predicted path and landing area as you
  approach, with adjustable aim assist. The same hit always gives the same result.
- Every hit is one stroke. The ball ignores your car briefly after a hit, so one
  contact can't count twice and pushing it along costs a stroke each time.
- A ball that slows down rolls to the outer edge of the right lane and rests there,
  clear of traffic and gravel, where a car can get a good run at it.
- At the hole, reward a controlled approach: the ball drops only below a speed
  limit, shown clearly, with a forgiving catch area.
- Players can hit each other's balls for as long as the owner is still playing. It
  costs the owner no stroke, whichever way the ball goes. Sabotage is part of the game.

## Traffic
- Traffic is the moving hazard, for the car and the ball. The ball bounces off
  vehicles believably, can be punted forward by a truck, and can land in a pickup
  or open trailer and ride along until hit or dropped.
- The ball never affects traffic, which keeps traffic identical for everyone.
- Near misses and slipstreaming charge a boost meter, which means longer drives. A
  crash halves it. Weaving through traffic is how you earn power.
- Near misses also earn style points: more for higher closing speed, a smaller gap,
  and longer streaks. So does cutting up: changing lanes less than a second before running
  into somebody and passing them cleanly. Later pays more, and so does a gap between two. Clean drifts earn style too, once the handling supports real
  slides. Contact ends a streak. Every 2,500 points takes one stroke off, up to 3
  per course.
- Rubs, clips and gentle bumps move both cars and cost some speed, and can be caught.
  Only a fast, square hit is a crash, with a respawn within about 1.5 seconds and brief
  invulnerability. A crash costs time, not a stroke, and leaves the ball where it is.
- Vehicles keep believable lanes and speeds, and signal before changing lanes.
  They never spawn in view or form an impassable wall, and no vehicle may appear
  in a ball's path without time to see it.

## Courses
- Eight courses and two dirt tracks, each with a theme of its own: see the table in docs/LOOK.md. Road shape and
  width follow the theme.
- Decided: every course is 3,000 m, a drive of about 1 to 2.5 minutes. Traffic flows both ways, on
  three lanes each. Courses are fully enclosed, with clear edges.
- One art style for the whole game (ink lines, printed shade, flat poster colors), but
  every course is a place of its own, with its own setting, landmarks, buildings, people,
  palette and time of day. The harbor town, Porto Bogey, belongs to Coast Bends only.
- Give every course one memorable idea, such as a banked curve that feeds the
  ball, a tunnel to bank shots through, a ramp over a gap, a fork with a risky
  shortcut, crosswind on a bridge, or a steep downhill.
- Holes fit the road: a toll booth lane, an off-ramp funnel, a drain in a plaza,
  the open back of a moving truck.
- One city course runs through the rough side of town: modern-day Los Angeles at night,
  never the 1920s. Wide boulevard under a freeway overpass, liquor store, pawn shop,
  motel and taco truck neon, chain-link, barred windows, murals, palms, sodium lamps,
  sneakers on the wires, a helicopter searchlight sweeping the road. A street crew owns
  the block: lowriders that bounce on hydraulics and cruise slowly in packs, boomboxes
  and phones out on the corner, lookouts, and a boss with a gold putter. They take it
  personally when their cars get hit: they honk, trash talk and give chase. Play it for
  laughs and swagger. The crew is invented and mixed, with its own colors and golf-themed
  name, never a real gang or an ethnic joke. No drugs, no shootings.
- One course is the drift course: a city like Tokyo at night, full of lit
  signs, that climbs from crowded crossings up a spiral parking garage or ramp and down a
  mountain pass of linked hairpins. Every bend is built to be taken sideways, clean
  drifts earn more style here, and close passes along the wall pay best. A crowd with
  phones lines the hairpins and jumps back. Its memorable idea is the spiral, which can
  carry a well-hit ball all the way round. Its legendary car is a drift car with
  underglow. The place, crews, signs and cars are invented, with nothing from the films.
- The beach is Beach Boulevard: noon, white sand and turquoise water, hotels on one side
  and the sea on the other. Its memorable idea is a shortcut: the road swings inland round
  a cove, and a narrow boardwalk runs straight across, past the pier and its wheel. It is
  up to four seconds faster, if you stay on the planks. Beside them is sand, which slows
  cars and balls far more than gravel does.
- The course menu shows a live flyover of the chosen course and a map of its bends.
- Define each course as a spline plus data (width, banking, hazards, traffic, tee,
  hole, par). Generate road, barriers, and scenery from it. Give roads, traffic,
  cars, and balls a shared track coordinate system.

## Tech
- Rust stable and the current stable Bevy release. Pin versions and commit the
  lockfile. Bevy's API changes between releases, so check docs for the pinned
  version instead of relying on memory. Keep third-party plugins to a minimum.
- One Cargo workspace: `sim` (vehicle, ball, traffic, scoring; no Bevy dependency),
  `protocol`, `client`, and `server`.
- The server is a small headless binary with in-memory rooms and no database or
  rendering dependencies, shipped as a Docker image.
- Set up fast incremental builds early. Hot-reload the tuning file so handling
  and force feedback can change without recompiling.

## Networking (2-4 players)
- Lag is the enemy: fast, small netcode comes before convenience. Your own car, hits
  and force feedback never wait for the network, and everything else is predicted.
- Everyone connects out to one dedicated server on Clank, a hosting platform that
  exposes only HTTPS. Use secure WebSockets with compact binary messages, and
  provide a health check endpoint. If the platform can expose UDP, send positions as
  unreliable datagrams instead, so one lost packet never holds up the next, and keep
  WebSockets as the fallback. Never let old position updates queue up behind
  new ones: keep only the latest when a connection is slow.
- Each client simulates its own car and its own ball, so driving, hits, and force
  feedback have no network delay. Send state at 20-30 Hz and render others from an
  interpolation buffer, with brief extrapolation when updates are late. Send each
  hit as an event so other players see the shot cleanly.
- When you hit someone else's ball you see it move at once. The server orders the hits
  on each ball, and everyone settles on that result without a visible jump.
- Synchronize clocks with the server. Traffic is a deterministic function of course
  seed and server time, so all players see the same vehicles without streaming
  them. Make it identical across Windows, Linux, and macOS by using integer or
  fixed-point math, or a portable math library. Traffic vehicles recover from
  crashes locally. Vehicles that were hit or had to brake are the exception: the server
  simulates those and sends them to everyone.
- The server owns room state, start times, strokes, scores, and rematches. It
  rejects malformed messages and impossible movement. This is for friends, so no
  further anti-cheat is needed.
- The lobby shows with bars how good everybody's connection is, and milliseconds only for a poor one. A match shows
  nothing of it until one gets bad. The server measures it.
- Contact between player cars is an option of the lobby, off unless the course wants it (`Road::contact`). Only
  between two with a good connection, it changes over only while they are apart, and nobody can wreck another player.
  A hit bounces both cars at once in both games. Whoever tells the server first decides how it was, and the other
  one only gets what they haven't felt yet. Leaning needs no messages: each game pushes its own car out of what
  overlaps, more gently the older the news. `sim/src/contact.rs` and `server/src/contact.rs` have the numbers.
- Otherwise player cars pass through each other. Fade nearby ones and other players' balls so they never block the
  view. Cars that are solid now don't fade, and have a filled box beside the name instead of an empty one.
- Mini golf (`Road::PuttPalace`): the server says which hole is on and since which step, and has the last word on
  the cards. Both are part of the room, which is always sent whole, so no single message matters and whoever comes
  back knows how it stands. Everybody plays the same hole with a ball of their own. Ten strokes or its time (`Hole::limit`) end
  it. Whoever is done is on foot until the next one. Fewest strokes wins, and time only breaks a tie.
  `Road::ALL` are the courses for a drive, with records and legendary cars, and `Road::EVERY` all that can be chosen
  for golf or a race: see `Road::plays`. The dirt tracks are only for races and have no leaderboard yet: Divot Downs, an
  oval with a second route over the jumps in its middle, and Bunker Hill, the motocross track, on the dirt bike.
- Cut Up (`Road::CutUp`): an endless highway where traffic gets denser and faster. Near misses, cuts and
  fast overtakes give points times a combo, which runs out when nothing happens. One crash ends the run, a touch only
  the combo. Three touches of cars or walls set the points back to zero, and the run is worth its best stretch. A run follows from its seed and inputs alone, so that a server can check it later.
  The road is the same 4 km again and again, and each lap has another scenery: coast, city, the mountain of Midnight
  Spiral, canyon, Beach Boulevard, Rough Side. A run can begin in any of them (`Setup::begins`), which changes
  nothing but what is seen.
  In a match everybody rolls up side by side into the same traffic, for five minutes. Whoever is out watches the
  others or goes again beside the nearest friend, as often as they like, and the best single run wins. Everybody has
  a window of their own on that traffic, on the server too, as friends may end up kilometers apart. Points are the
  word of each game, but never more than the way it drove and passed others can have been worth.
- Getaway (`Setup::chase` in the client, `Mode::Getaway` on the wire): one robber against police, on the courses for a drive
  and on the endless highway, which is closed at both ends then and has ordinary traffic, all going the same way.
  A match has a round for everybody, bots too, in which they are the robber. The robber wins by pulling up beside their
  van, which comes after about a minute, or by staying free for 130 seconds. Whoever is slow or on foot near the police,
  or boxed in, is busted once the bar is full. Hard hits, crashes and spikes cost bags of loot. Another car hides the robber for some
  seconds, if nobody saw them change. The server is the referee: nobody tells it that they got away, and a
  robber who goes quiet counts as cornered. Alone it is the same server, inside the game.
- Hitting others' balls is an option of the lobby, on unless somebody turns it off. In mini golf that only works
  between two with a good connection, as contact does. A hit costs nobody a stroke, and a ball that drops counts.
- Handle late join (spectate until the next course), a 15-second reconnect window,
  and host migration.

## Performance budgets
- 144 fps at 1440p on a mid-range gaming PC at high settings, and 60 fps at 1080p
  on integrated laptop graphics at low settings.
- Judge smoothness by 1% lows, not only averages. No visible hitches from chunk
  streaming or shader compilation; warm up shaders during loading.
- Physics and force feedback keep their rate when the frame rate drops.
- Minimize input latency. Offer uncapped, capped, and vsync modes.
- Use instancing, LODs, pooling, and faked or baked lighting. Provide low, medium,
  and high presets with auto-detection.
- Include a toggleable overlay: fps, 1% lows, frame time, physics rate, force
  feedback rate, ping.
- Done on a Mac (MacBook Air M3, 1600x900, a whole drive of Coast Bends by the bot): Porto Bogey, the
  town from 1200 to 1700 m, was drawn with all its 709,000 triangles from any distance, for shadows
  too. Now it has simpler versions from 110 m on, which look the same. Median 7.2 ms before and 6.4
  after, 95% under 10.0 and 8.7, 99% under 10.3 and 9.1. In the town itself 10.2 and 9.0. In full
  screen 14.3 and 12.3 there. Loading takes 0.2 s longer.
- Any big piece of scenery made by hand needs simpler versions: `afar` in `courses.rs`. The other
  four courses have no such spot.
- The jump near 1240 m seen earlier, to twice the frame time, was most likely not the town: macOS slows down
  hidden programs after half a minute, and hidden runs now ask it not to (`awake.rs`).
- `--offscreen` took 4.4 GB on a Mac, as frames were asked for faster than they were drawn. Now it
  waits for them and takes 1.4 GB.

## Look and sound
- Show mph, yards and miles by default, with km/h and meters as a setting.
- Style reference: Quickdrive (https://store.steampowered.com/app/5643690/Quickdrive/).
  Study its store screenshots before starting. Match the level of stylization, but
  don't copy its cars, tracks, HUD layout, name, or assets. Zoomer needs its own
  identity.
- It should look like a moving screen-printed travel poster: low-poly shapes, flat
  colors, two or three hard-edged shading steps, crisp graphic shadows, and a light
  paper grain. No realistic textures or glossy PBR look. Shadows are tinted
  (indigo, plum), never plain gray or black.
- Skies are illustrated: flat layered clouds, a large sun or moon with soft rings,
  and hills that fade in distinct color layers.
- Give each setting a small fixed palette. City: deep blue and violet night, with
  sodium orange, cyan, and magenta light. Coast: warm sunset sky, long shadows,
  dark teal sea. Reserve red for taillights so traffic always reads clearly.
- Convey speed graphically: strong motion blur on nearby scenery and passing
  traffic, a sharp road ahead, and thin white speed lines at the screen edges, from about 150 km/h.
  Motion blur and speed lines are adjustable and can be turned off.
- At night, use lit window grids, pools of light under the lamps, and
  restrained glow. Decided: nothing is mirrored in the road, wet or dry. Keep it graphic, not a bloom-heavy neon look.
- Readability beats style. Traffic, lane gaps, and turn signals must be easy to
  read at 250 km/h, so effects never hide them.
- Cars are original, boxy designs in the spirit of the 1970s and 80s, in solid
  colors. Traffic mixes hatchbacks, wagons, vans, pickups, and trucks with varied
  loads, all recognizable by silhouette.
- The cockpit is a showpiece: chunky low-poly dashboard, working gauges and
  mirrors, and driver's hands that follow the real steering input. Let wheel users
  hide the in-game wheel and hands.
- Decided for dashboards: one thing of its own per car, in its real size. No plates with
  letters stuck on: a word is on a dial or a display, or it is part of the material.
  Exactly one car, the Dogleg, has digits and bars like the 80s instead of needles.
- Before building out the first course, make one short, fully polished stretch of
  road as the visual target. Show me screenshots and get my approval.
- Minimal HUD in bold, slanted type on dark panels with one accent color: speed,
  gear, boost, strokes, time, distance to ball and hole, and a course strip showing
  every player and ball. An off-screen marker always points to your ball.
- The ball is the brightest, simplest shape on screen, with a color per player and a
  short trail.
- Procedural engine audio tied to RPM, plus wind, tire, pass-by, and tunnel sound.
  Ball hits need a deep, satisfying thwack that scales with power.
- Create assets in code or use CC0 assets and record their sources. No real car
  brands or logos.

## Build order
Work in this order. From step 2 on, keep the game playable, and commit after each.
1. Wheel test: a minimal Bevy window that reads my wheel and pedals and plays a
   safe, adjustable constant force through SDL3. Stop and let me test it. If it
   doesn't work on my hardware, solve that before building anything else.
2. Golf prototype: one straight road, a box car, a ball, box traffic, and a hole.
   No art. Tune hits, aiming, and the chase until it is fun. Stop and let me play.
   If it isn't fun, change the rules here, before anything else is built.
3. Proper car handling with physics-driven force feedback, including a distinct
   thump for each ball hit. Stop and let me play.
4. One complete par 4 with curves, streaming, scoring, crash and respawn, and a
   short polished stretch of the final art style.
5. Rooms, clock sync, other players, and a full multiplayer round, deployed to the
   server. Stop and let me play it with friends.
6. The par 3 and par 5, ball riding on vehicles, remaining cars, audio, polish.
7. The other six courses.
8. Performance pass, release builds for each platform, final server image.

## Verification
Don't call a step done because it compiles. Run it.
- Keep tests few and quick. docs/BUILDING.md says what deserves one.
- Unit test traffic determinism, stroke counting, scoring, round state, and
  the force feedback limits, zeroing conditions, and watchdog.
- Compare whole rounds between Windows and Linux (`same_on_every_computer`).
- Test that traffic never overlaps itself and always leaves a passable gap, across
  many seeds and every density.
- Run the real game, take screenshots, and fix what looks wrong.
- Log force output over a scripted drive, and check for spikes, oscillation, and
  clipping before asking me to try it on the wheel.
- Run two or more clients through a full round with 100 ms latency, jitter, and
  brief connection stalls. Confirm that they agree on traffic and scores.
- Test the ball across many speeds, angles, and seeds: identical hits give
  identical results, it never tunnels through anything, and it never gets stuck.
- Write a bot that can play a full round, and use it for soak and load tests and to
  check that every course can be finished near par.
- Measure against the performance budgets and report actual numbers, naming the
  hardware. Say plainly what you could not test, such as wheels you don't have.

## Big crashes (done)
Bumps and glancing hits stay forgiving. Above them are two rarer, bigger outcomes:
- Disabled (done, see below): the car stops working but the driver is fine. They get out and repair it
  on foot, with traffic still passing, then drive on.
- Catastrophic: one hit that costs the car more than 50 m/s (180 km/h) throws the driver
  out, unless damage is off. So does a sudden stop: from more than 40 m/s (90 mph) down by more
  than 36 (80 mph) in one hit, whatever it was. Head-on into any car, a wall or a car that stands
  still does that, but not a slower car going the same way. They tumble down
  the road, everybody watches that for two seconds, and a replay of the last moments
  follows, from another angle each time: the roadside, low on the asphalt, a crane, right behind
  or around them, and never one where something is in the way. Any controller can skip it, it never pauses the world or anyone else, and with
  reduced effects its camera stands still.
- Alone they are then back at the start in their own car, with the clock still running and
  the ball where it was. In a match they are a ghost first, see below.
- Both must be rare for someone driving reasonably well. The bot flies out in a
  quarter of its crashes, in 18 of 100 races.
- Drivers brake for somebody standing on the road, but a vehicle faster than 22 m/s
  (80 km/h) kills them as well. Ragdolls stay cartoonish with no blood, and force feedback
  is off outside the car and during the replay.

## Damage you can feel

Not a full soft-body simulation, but a light version of one: a hit breaks something in
particular, the car drives like it, and the repair fits it.

- Parts: each tire, the engine, the drivetrain, the steering, and the panels.
- What breaks depends on where and how hard the hit was. A curb or a side hit takes a
  tire, a nose hit the engine or the steering, a hit from behind the drivetrain.
- What it feels like: a flat tire pulls to one side and drags (through the wheel too,
  within the force limit). A hurt engine loses power, smokes and misfires. A bent
  drivetrain slips or loses gears. Bent steering needs a correction to go straight.
- Cars stay drivable with one or two of these. Only a pile of them, or a dead engine,
  stops a car.
- Panels dent, hang loose and come off, in steps rather than by simulating metal.
- Repairs are per part: stand at the wheel to change it, at the hood for the engine.
  How long one takes depends on the part and how bad it is, 1.5 to 5 seconds.
- The server only needs a small state per part, so it stays cheap to send, and every
  player sees the same flat tire. It does not believe a car that gets better on the
  road, or a repair that is too quick or done from too far away.
- Small hits stay forgiving: they leave a scratch that is never seen or felt. Hitting
  the ball never breaks anything. Big cars take more than small ones.
- Damage belongs to the car, not the driver: whoever takes it gets it as it is.
- A small diagram next to the speed shows what is broken, only while something is.
- The round's setup has it: Off (cars never break, crashes still spin and stop them,
  and nobody dies),
  Normal, or Brutal (parts break much easier and are felt more). The same for everyone in
  a match, chosen by the host, and servers can restrict it like courses and traffic.
- The numbers are in `sim/src/damage.rs`. All of this is built.

## Planned: on foot
- Whenever someone is out of a car they control their character directly: walk, run,
  jump and look around in third person, on keyboard, controller, or wheel and pedals.
  Repairs happen by walking to the car, never in a cutscene.
- A player is a person who may be in a car, not a car. Keep the person, the car and
  the seat separate in the rules, the network messages and the camera. Repairs, riding
  along and pursuit modes all build on that one system.
- Players can get out whenever they like and take any car on the road, throwing its
  driver out. The stolen car drives and hits like its closest match in the garage.
- Everybody goes through a real door: it opens, they climb out or in, and it falls shut, by itself if they are gone
  already. This never takes longer than the rules do, and nobody waits for it. Drivers who are pulled out tumble,
  shake a fist or run for it with their hands up. Always funny, never cruel.
- Done: getting out, walking, stealing, repairing, special cars that are won by finishing
  in one (the taxi, and the surf wagon at the beach). Still to come: seats for passengers.

## Planned: traffic that reacts
- Drivers brake for people on foot, stopped cars and anything else in their lane, and
  steer round if there is room. Someone coming too fast can't stop in time, so stepping
  out is a real risk.
- Stopped cars hold up the ones behind, so a traffic jam can grow and get in every
  player's way. Blocking the road on purpose is a fair tactic. Drivers honk.
- Undisturbed vehicles still follow the shared clock, so they cost no network traffic.
  Once disturbed, a vehicle is simulated by the server and sent to everyone, and it goes
  back to the clock only if it can do so without jumping.

## Planned: people with personality
- Every driver is a character with a look, a temper and a mouth. Start with about six,
  such as a ruthless country club retiree and a cheerful ice cream man who hates everyone.
- Players customize their own: body, skin, hair, face, hat, glasses, top, bottoms, shoes,
  gloves and a celebration. Start with a few fun choices in each. The same person is
  seen on foot, at the results, through the car's window, and as the arms in the cockpit.
- Build it as data: a character is a small list of slots, each naming a part and colors.
  New parts need no new code, unknown parts fall back to a default, and the whole
  outfit fits in a few bytes on the network and in the settings file.
- Trash talk: short lines over a car when something worth mocking happens, such as a
  whiffed ball, a stolen car, a wreck or a last-second overtake. Lines depend on who is
  talking and who they are talking to. A button sends one on purpose.
- A hushed golf commentator covers the whole thing as if it were a serious tournament,
  whatever is on fire. This is the voice of the game.
- Cheeky, never cruel: jokes are about the driving, never about who somebody is. Rare
  lines stay rare, nothing repeats within a round, and it never covers the road. Settings
  turn drivers and commentator off separately.

## Planned: a leap in looks
Keep the poster style and raise the craft. More polygons alone would not do it. In order:
1. Silhouettes: beveled, rounded cars with real proportions, wheels that turn, working
   suspension, brake lights, damage, and visible drivers.
2. Print quality: ink outlines that vary in weight, halftone in the shadows, colors that
   are slightly out of register, and shadow edges that stay clean while moving.
3. Light with intent: a rim of sun on every car, soft contact shadows, haze in layers,
   light through trees, and a time of day for each course.
4. A place worth driving through: cliffs, villages, bridges, boats, billboards with jokes
   on them, and one landmark for each stretch, instead of repeating scenery.
5. Motion: dust, gravel, sparks, spray, leaves, better smoke, and cameras for hits and
   replays.
Finish one 500-yard stretch to final quality first and approve it from screenshots
before spreading it to the rest.

## Weather
- A match option: clear (default), rain, or surprise me. A surprise is decided once a round
  from its seed, so every player gets the same weather.
- Rain takes a little grip from every car alike. It should be felt, and still be easy with a
  wheel, a gamepad and a keyboard. The number is in `sim/src/weather.rs`.
- Dark asphalt, drops in the air, spray behind wheels, a grayer sky in the colors of the
  course, and the sound of rain and wet tires. It is dry in tunnels and under decks.
  Decided: no mirrored lamps and no shiny road, they were too strong before. Cars, holes and
  the ball must stay as easy to see as in clear weather. Reduced effects mean fewer drops.
- A record holds the weather that it was, so a surprise that turned out to be rain counts as
  a round in the rain. Best results in rain and in clear weather are apart.
- To add another kind: `sim/src/weather.rs` for what it does, `client/src/rain.rs` for its look.
- Planned: wipers in the cockpit.

## Planned: house rules
Options for a solo round and for the host of a lobby, the same for everyone in a match and
kept for next time. The defaults are what most people should play first.
- Damage: off, normal (default) or brutal.
- Traffic: light, medium (default), heavy or none.
- Weather: clear (default), rain or surprise me.
- Ideas, not decided: time of day, taking cars from traffic, hitting the balls of others,
  boost, how bad a crash must be to send you back to the start, and several rounds in a
  row with one total score.
- Records only count with the usual rules, or get a board of their own.
  A record holds the setting for damage, so the boards can tell rounds without it apart.

## Ghosts (done)
Part of the big crashes. In a match, a crash that throws the driver out for good makes a
ghost of them instead of sending them straight back to the start.
- There is no health, and cars wear out but people don't. Decided: no
  health bar. One hit is deadly if it is hard enough: a catastrophic crash at the wheel, or
  a fast vehicle on foot. Anything less knocks people over or breaks the car, as now.
- Each player's own game notices the crash. The server counts the deaths and decides when
  somebody is back: not before the ten seconds, not ahead of where the ghost was, and not
  without having died if the speed that was lost says so.
- After the replay the ghost stands where they died and can run around. The door button
  within reach of a passing car, of a player or not, makes them a passenger, and again
  lets them off. Several ghosts can share a car: the free seats first, then the roof.
- Ghosts look see-through, weigh nothing, touch nothing, and can look around and talk to
  whoever they ride with. They can't finish, score or hit a ball.
- Decided: a ghost sees the world in black and white with a 10 second countdown on the
  screen. At zero the color comes back and they are in their own car.
- Decided: they come back where the ghost is. Only cars that were behind
  can pick them up, so it is no shortcut, and in golf their ball stays where it was, so
  riding far away costs them. Riding past the finish doesn't count: they come back before it.
- They come back standing still and facing down the road, blinking and untouchable for
  three seconds, and never inside another vehicle: the nearest free spot behind it instead.
- Decided: the ball is pink in the black and white, also when it has the player's color
  otherwise. The switch is a fade, never a
  flash, and works with motion reduced.
- Decided: the third death in the same match is a DNF. The server counts. The screen says
  how many are left after each one. Whoever is out stays a ghost without a countdown,
  riding along until the match ends, and is listed as DNF below everyone who finished. The
  match ends once everyone has finished or is out, or a minute after the first has finished,
  as always. Golf and race alike.
- Losing the connection for a moment changes nothing about lives or the countdown. Whoever
  leaves is no longer waited for, and whoever joins late waits for the next match, as always.
- Alone there are no ghosts and no DNF: replay, then back to the start.

## Planned: finding a game
- The game offers one server for everybody. Multiplayer asks the first time, that one or an address, and keeps it.
- Lobbies are public by default: anyone can create one, and everyone on the server sees
  it in a list with its name, course, mode, players, ping and whether a match is running.
  Pick one to join. The lobby code stays as a quick way to bring in a friend.
- A password is optional, set by whoever creates the lobby. Locked lobbies stay in the
  list with a lock. The server never logs passwords and limits wrong guesses.
- Whoever runs a server can configure lobbies that are always there, each with a name,
  course, mode, traffic and maybe a password, and how many of them. They stay open when
  empty, have no host, and start by themselves once everyone present is ready. The
  owner can also turn off lobbies made by players.
- Lobby names follow the same rules as player names: short, no control characters.

## Computer opponents online
- Asked for: some lobbies on the owner's server that are always open, where somebody who
  comes alone finds opponents and can start right away.
- Done: a bot is an ordinary player of the server's own (`server/src/bots`). It has a
  `World` of its own, talks to the room through the same checks as everybody, and uses the
  same code for its messages as the game (`protocol/src/share.rs`), so clients show it like
  anybody else. `sim::bot` decides what to do, and `hands.rs` makes it human: it reacts
  late, dares less, strays and dreams. Bots cheat with nothing, and only easy and normal ones
  slow down a little when they are far ahead.
- People come first, with seats as well as with the processor: one bot leaves for whoever
  needs its seat, and all bots together think less often when the server gets busy.
- Decided: a bot's finish doesn't start the last minute, and people who are done wait 20
  seconds for bots at most, and 30 in golf. Winning against bots alone counts for no leaderboard. Bots never
  type, only say the ready-made phrases, and rarely.
- Still open: bots are poor golfers. Around bends they need many strokes, also the hard ones.

## Planned: identity without accounts
- On first start the game makes a key pair and keeps the secret half on the player's PC.
  There is no sign up, email or password. A player's ID is a hash of the public key, and
  names are only labels, shown with a short tag from the ID when two are alike.
- Entering a server means signing a fresh random challenge that also contains the
  server's address, so a server can't use the answer to pose as the player elsewhere.
- Signatures use ML-DSA-65 (FIPS 204), which is made to resist quantum computers, from a
  maintained library and never our own cryptography. The format carries an algorithm
  number, so it can be replaced later.
- Done: `crates/identity`. The library is AWS-LC through `aws-lc-rs`, which the game already
  contains for its connection. No Ed25519 next to it: AWS-LC is widely used and reviewed, and
  the algorithm number leaves room for a pair. The key is made on first start, in
  `identity.key` beside the settings, readable only by its owner. On Windows that rests on
  the player's profile folder being private. A damaged file is never replaced. Signatures
  say what they are for, so one for a round is no use for entering a server. A public key
  takes 1952 bytes and a signature 3309. The server's
  Docker build needs a C compiler, which the Rust image has.
- Done: proof on entering a server, for the leaderboards. It goes over a connection of its
  own (`/boards`), so joining a match never waits for it. The player signs the challenge,
  a token that only the seat they sit in was given, and the address their game dialled. An
  owner has to write that address in the config (`address`), or nobody can prove anything there.
  Who doesn't prove it plays as always and gets on no board.
- Recovery and other PCs: an encrypted backup file and recovery words. Whoever loses both
  loses the identity, as there is nobody to ask, so the game reminds players to back up.
- Items across servers: the player keeps them, and each comes with a receipt signed by
  the server that gave it, made out to the player's ID. Copying one to somebody else is
  useless. A server decides which other servers' receipts it accepts, by default only the
  official one, since anyone running a server could hand out everything. Items are
  cosmetics, cars and legendary cars, and never make a player faster.
- No trading for now: it would need one place that knows who owns what.
- Friends are done, on one server ("Friends" below). Seeing friends on other servers would
  need one shared service, so that waits.

## Planned: leaderboards
Solo boards, match boards and their page in the game are done, on one server ("What exists"
below). Sharing between servers is still a plan.

- Boards that last, for each course, mode and traffic level, with golf and race apart:
  all time and this week, everyone and friends, and per car. Decided: rounds with damage
  Off or Brutal have boards apart from Normal, as Off is easier. An empty road has boards of
  its own as well. Motorcycles fit between two lanes, so they are ranked apart from cars.
- The entry is a record of the finished round: course, rules version, seed, car, result,
  time and the players' IDs, signed by the server that ran it and by the player.
  Records are never changed, only added, and each names the one before it from the same
  server, so removing or altering an old one is noticed.
- Several servers can keep the boards together. They swap records they lack, and as
  records only ever add up, all end with the same set in any order. No blockchain: there
  is nothing to spend twice, so nobody has to agree on an order.
- A signature proves who reported a result, not that it is true. Every server lists the
  servers it believes, by default only the official one, and shows where a record came from.
- Records travel two ways. A player's game keeps the player's own and offers a server the
  ones it lacks on joining, which works between servers that never met. And servers ask
  the ones they know every few minutes for what is new since last time.
- Servers find each other through a starting server, the official one by default, through
  the servers they already know, and through players, whose games pass on the public
  servers they have been to. The network survives without any one of these. The same list
  is the server browser in the game.
- Public is the default, for servers and for players passing them on, and both can turn it
  off. The server's choice wins: one that isn't public is never mentioned by anybody.
- What is passed around is a note the server signs itself: its key, name, address, and
  the time. A public server makes a new one every 10 minutes. After 30 minutes it leaves
  the browser, and after 7 days every list deletes it, so lists prune themselves and
  nobody can bring back a dead server with an old note. Refuse notes from the future.
- A server is its key, not its address: a newer note replaces the older one, so moving
  leaves nothing behind.
- A note is only a tip. Before listing a server, connect and have it prove its key, a few
  at a time and never inside a private network, so tips can't be used to attack others.
  Ask one that doesn't answer less and less often. Cap the list, per address too, and
  when it is full, keep those with the longest good record.
- Being found is not being trusted: results from unknown servers stay off the main boards
  until the owner approves the server or a replay confirms them. Limit how much and how
  often one server may send, and check every signature before storing anything.
- One global board, and rounds played alone on a player's own PC count too, offline ones
  as well. Such a round is proven by its replay: the game keeps the seed and every input,
  signs that with the player's key, and hands it to any server later. The server plays the
  round again without graphics and works out the time and strokes itself. What the game
  claims is never believed.
- Any other server can check the same replay again, so a solo record needs no trust in
  whoever passed it on. Records of matches rest on the signature of the server that ran
  them, and say so.
- Done: the rules give exactly the same result on every machine. The sine, tangent and
  similar functions differ between systems, so the rules use their own (`exact.rs`: the
  `libm` crate, plain Rust, pinned to one version), and a test fails when the standard ones
  come back. Speed is unchanged. `cargo test --release -p sim same_on_every_computer --
  --nocapture` plays 27 rounds over every course, mode and density in 3 s and compares the
  whole world with hashes in the repository. The same on macOS (arm64) and on Linux (arm64,
  and x86-64 in an emulator). Still to run on real Windows and Linux PCs.
- `RULES` in `record.rs` is the version of the rules. A change to them or to a course fails
  that test until `RULES` goes up and the hashes are written anew, as `proof.rs` explains.
- Solo and group rounds have boards of their own, since others can help or be in the way.
  Decided: solo records use the layout of the week, the same traffic for everyone, so nobody tries
  thousands of layouts for a lucky one. The weekly seed is signed by the starting server.
- A replay proves that a round is possible, not that a person drove it in real time: a
  program could drive, or the game could be slowed down. So anyone can watch the replay of
  a top result, runs of the computer driver are marked, and owners can strike a record.
- Simple math comes first and throws out nearly everything: signature, version, seed,
  length, and whether the time and strokes are possible at all and good enough for the
  board. Only what is left is replayed: one at a time, at low priority, never while the
  server is busy, with a cap on its length and on how many each player may hand in.
- Done: records and replays (`record.rs`). The wheel is rounded to 4095 steps each way and
  each pedal to 63 before the rules use them, so nothing is lost by saving them that way.
  Hands off, that moves the car by under 5 mm in 2 s, and by under 1% of a swerve at the
  limit of grip at 300 km/h. The wheel and pedals count anew at most 60 times a second,
  counted from the last change, so an input waits 12.5 ms at the very most and hardly ever
  with 60 pictures a second. Buttons never wait. Only changes are stored, packed by a
  range coder.
- Matches don't record, so they gain no input lag at all: their results rest on the word of
  the server. Should they ever need a replay, it would have to hold every input at the
  full rate and what the server said about traffic.
- Measured on an Apple M3, one core: 4 minutes replay in 0.06 s in light, 0.1 to 0.2 s in
  medium and 0.7 s in heavy traffic. They take 8 to 10 kB for the computer driver, and 12 to
  19 kB for an imitation of a person with trembling hands. No real wheel was recorded yet:
  `--record FILE` saves a round played alone, and `cargo run --release -p identity
  --example replay FILE` checks it. A signature adds 5.3 kB. A round may last 15 minutes
  and take 128 kB.
- Done: the simple math (`check.rs`), in some 30 us. The least time comes from the engine,
  the length of the course and the inside of its bends: 33 to 40 s for a race, which is 84 to
  91% of a perfect drive on a straight road, and 19 to 22 s for golf, where a ball could fly
  most of the way. Strokes are at least 1 s apart. It must never refuse a real round, so it
  leaves the close calls to the replay. Opening a signed record takes 0.3 ms.
- Decided: solo records have a fixed start, so everyone meets the same traffic. However
  long the introduction was watched, the world is set to the same tick when the countdown
  begins. The check refuses records that started elsewhere. The boards also need the same
  layout for everyone: suggested, one per course, mode and amount of traffic that changes
  every week, with a board for each week next to the best of all time.
- A changed game can still lie to an honest server in a match, so impossible movement is
  rejected as today.
- Nothing here may slow down a match or bring a server down. Check the cheap things
  first: size, format, duplicates and known issuer, before any signature or replay. Fetch
  at our own pace instead of accepting floods. Limit by address, by server and in total,
  as IDs cost nothing to make. Keep only what the boards need, so storage is bounded.
  Run it apart from the matches, at low priority, and pause it when the server is busy.
  Test all of this with forged, altered, repeated, oversized and endless input.
- A change to the rules or a course starts a new board. The server keeps the best of the old one,
  but the game no longer shows it.
- Players can hide their name, or take themselves off the boards.
- This is the first thing the server has to keep on disk. Start with one file database on
  one server and backups. Sharing between servers comes after identity works.

### What exists
- The setup page says before a solo round whether it will count, and why not if it won't.
  The traffic pattern "Weekly leaderboard" counts, "New every round" and "Keep the last one" are for fun. The world is set to its
  start when the introduction ends. This changed nothing in the rules.
- The layout comes from one signed random number a week, hashed with course, mode and
  traffic. Damage and weather have boards apart but share the layout. Weeks begin on Monday
  at 00:00 UTC. The game keeps the last number it was given, and rounds are taken for 8 weeks after
  their own. Whoever has never been online has no traffic of the week, so it can't count.
- Mini golf and Cut Up have boards too, only for rounds played alone. Both always count, as there is no traffic to choose.
  Mini golf is for golf carts, ranked by strokes, and time breaks a tie. Cut Up is ranked by points, on one board
  for cars and one for motorcycles. Its runs are short, so a week has 64 layouts for it that come one after the other
  (`Week::next_run`): too many to learn by heart, and too few to look for a lucky one. "Drive this" takes that of the run.
  Downhill has one too, for a run alone against the clock ("Others" set to None): one plain run, no rounds and no
  twists, in a car of one's own. Getaway has none yet.
- Finished rounds wait on the player's disk, apart for each server, until it has answered.
- Players show their name, are "name hidden", or are off the boards (Settings, Player).
  Name is the default. That choice is a card signed by the player, and the newest one
  wins. Going off hides everything at once, and it is deleted after 7 days.
- A board says a player's name, the short tag of the ID, car and result, and the number
  of the record. Whoever watches a record gets the round without the key or signature.
- The server signs only the number of the week for now. Its boards are its own word, over a
  secure connection, and no longer a chain in which each record names the one before.
  Solo rounds stay as the player signed them, so any server can check them again.
- What a round has to pass, the cheapest first: size, limits of the address, version of the
  rules, driver, week and layout, signature, limits of the player, the simple math, whether it is new and good
  enough for the board, and only then a replay. One that drives almost like somebody else's is
  a copy, on the boards of every setting for damage and also if it began a few seconds sooner or later.
  On an empty road, where the best line is much the same for everyone, it takes nearly the very same steering. Half
  a round without a gap is enough if it is the same to within 5 cm. Rounds with less than 10 seconds of steering are
  never copies: flat out in a lane equal rounds both count, and the first stays in front.
- Limits: 8 rounds waiting for each address, 3 for each player, 100 and 4 MB in all; 20 at once and then
  one every 20 s for each address. 3 false ones close the door for an hour. A board keeps 300
  players a week, 1000 of all time, and 100 of older rules. The best 10 can be watched. 256 MB
  of replays, and the file ends at 768 MB.
- Two threads of their own at the lowest priority. A replay runs in slices of 2 ms with rests of
  6 ms during matches, and not at all while the server's clock runs late.
- Measured on a desktop PC in a release build, with the flood on the same machine: 60 senders,
  each connection from another address, handed in 14,730 valid rounds with new keys in 20 s. The
  server took 23 and used 19 MB. An echo in a match took 0.14 ms (median) as before, 99% stayed under
  2.8 ms (0.31 without the flood), and the worst was 5.7 ms.
- Still possible: an ID costs nothing, so one person can be on a board several times,
  and a program can drive. The owner can strike records and players. A changed game can lie in a match
  within what is possible at all.
- SQLite holds it, with every write on the disk before the player hears that it counts. A full
  disk makes results wait, a damaged file closes the boards and is never replaced, and matches
  go on in both cases.
- For sharing later: signed rounds, cards and the number of the week mean the same on any server, and
  the server has a key of its own. Missing are records of matches signed by the server, notes, the
  list of servers and swapping.
- "Players" on the page switches between everyone and friends. The game sends the codes of its
  friends with that question, and the server forgets them after the answer. Friends who hide
  their name are left out, or a list of one friend would say whose hidden result it is.
- A place on a board shows as a badge at the finish and beside the results of a match, and small on the card of a round alone. The higher
  the place, the more it shines: gold with a crown and confetti for the first, then silver, bronze, pink up to
  the tenth, and a plain one below. All time counts for the first three, else the week.

## Friends (done)
- Who is whose friend is up to the players' games, not the server. A friendship is two
  signed letters: a question with a number made up for it, and a yes that repeats that number.
  ML-DSA-65 as everywhere, with purposes of their own for letters and for coming in, so neither is
  any use for the other or for the leaderboards. Forged letters don't open, a yes that nobody asked for counts
  for nothing, and an old yes doesn't fit a new question.
- The friend code is the first half of the ID, 128 bits, and 12 more to notice typos: 28 letters and
  numbers in groups of four, without letters that look alike. A shorter one would have needed a list
  on the server from codes to players, which anybody could search. Finding a second key with
  somebody's code takes 2^128 tries, and every letter is checked against the code it should come from.
- The code finds somebody, and is no secret: whoever has it can ask, and nothing else. It never tells whether
  that player exists or is here. Everyone in a lobby can see the codes of the others, which is what
  adding, blocking and muting by ID need.
- The server gets no list of friends. For each friend a game shows it a tie: a hash of both codes
  and the number of the question. It means something only when the other game brings the same one,
  and only then each is told of the other. So the server learns of a friendship while both are there, and
  of a letter while it passes it on. It writes down letters only.
- If both ask at the same time, neither can know which question the other saw, so such friends have
  two ties, and one that both know is enough.
- Everything somebody hears of a friend comes from one function (`sight` in `friends/hub.rs`). Away,
  appearing offline, removed and blocked all give nothing, so they can't be told apart. A no is never
  sent: the other side keeps seeing "no answer yet". The game remembers a no for 30 days and
  doesn't show new questions from that player until then.
- Appearing offline goes one way: you see your friends, they don't see you. You can't invite then, as
  that would say that you are here.
- Joining a friend is joining a lobby like anybody else, password and all. An invitation is for one player,
  who has to take it on their own proven connection. It works once, for 5 minutes, and gives a pass
  that is good for 20 seconds. It spares the password only if it came from the host. The password itself is
  never sent to anybody. The seat has to be free, as always.
- A connection of its own (`/friends`) on its own thread, and a lock that no match waits for. The game opens it only
  if there are friends or open questions, or once Friends or Multiplayer is opened. Whoever plays alone stays silent.
- Letters to somebody who isn't there wait in the file of the leaderboards, for 30 days at most and until they are
  picked up. Without that file the game sends them again now and then, so they arrive when both are there.
- Limits: 4000 letters in all, 50 for a player and 30 by one. New ones: 30 at once and then one in 5
  minutes for each player, 60 and one a minute for each address, 300 and one a second in all.
  1000 connections, 8 from one address, 40 messages at once and then 2 a second. 100 friends, 20 open questions. Addresses are only
  in memory, to count, and nobody is told them.
- The list is `friends.txt` beside the settings, as text. It is written as a new file that then replaces the old. If it is
  damaged, or by a newer version, a copy is put aside first and what can be read is used.
- Notices only show in menus. What happens on the road waits until then, and is dropped if it isn't true any more.
- Still possible: a key costs nothing, so somebody who is blocked can come back as somebody new. A server could keep note
  of what passes through it. And whoever is in the same lobby sees each other there, blocked or not.

## Emotes
- Asked for: "i'd like to see players be able to use basic emotes or their dances".
- Done: one button, held, opens a wheel of eight, and a tap does the last one again. Everybody has eight gestures, and all
  dances they own. Players choose what is where, on a page of its own behind Driver.
- Only for show. The rules know nothing of it, and nobody is safer, slower or harder to hit because of it.
- One small message when it starts and one when a dance is ended early. The server checks the number and how often, and
  keeps nothing. Whether somebody owns a dance it can't know, as with everything else they wear.
- Decided: it isn't chat, so it works where the chat is off. Whoever is muted or blocked shows no picture over
  their name, but still moves. The quick phrases stay on their own buttons.
- Bots wave back when somebody close waves, mostly, and now and then clap when a ball drops.

## Planned: social
- Riding along: hop into another player's car as a passenger, as many as it has seats
  (the bus has room for everyone). Passengers can look around, honk, and mark a line
  for the shot. Finished players can ride with whoever is still playing, so nobody
  waits at a results screen.
- Chat first: typed chat in the lobby, at the results and during the match, plus
  one-button phrases over the car.
- Voice: in the lobby and at the results everyone hears everyone. For the match the host
  picks everyone, proximity or off. With proximity, friends get louder as they pull
  alongside, passengers hear each other clearly, and the sound has the same doppler and
  panning as traffic.
- Opus audio goes through the game server. Push to talk by default, open microphone as an
  option, with mute and volume for each player and a sign of who is talking. The
  microphone stays closed until the player turns voice on.

## Planned: contact, new courses and downhill
In this order, after the first release:
1. Contact between player cars, as said under Networking, is done. The putting course and downhill need it.
2. Four or five new courses, each with one feature that no other has. To choose from:
   - The putting course: nine short, closed holes on felt with low walls, and no traffic. Real cars on a giant
     mini golf course: windmill, loop, ramp, tunnel, bank shots. Few strokes, played in turns or all at once, with
     one scorecard for the nine. The one most true to golf, and probably the only one with real chances of a hole in one.
   - Quarry Drop: ramps and jumps from ledge to ledge, down to a hole at the bottom. Made: `Road::QuarryDrop`. Air time
     with a landing that breaks nothing pays, and a clean one pays more. The haul road beside the ledges is the safe
     way round every jump, and no gap can hold anybody. It has dump trucks instead of traffic, so no legendary car.
   - Movie Studio: from one film set into the next, and all of them visibly fake. Made: `Road::MovieStudio`. The two lanes
     in the middle belong to the films: fronts that fall over, with a door to fit through, less weight on the moon, the feet
     of a giant mole, a pool to jump and paper stars. The outer lanes are safe but have the traffic. Credits with the names
     of the players at the end.
   - Final Approach: across an airport and onto a runway in use. Made: `Road::FinalApproach`. The two lanes in the middle belong
     to the airport: a baggage belt with suitcases, two ramps, and a jet that tries to land among the cars every 24 seconds and never does. The road
     goes through a cargo plane, and the sun comes up while one is inside.
   - Avalanche Pass: a steep mountain road in snow, with something big coming down behind.
   - Drawbridge Bay: bridges that open, to jump or to wait for.
   - Aircraft Carrier: a short deck, a catapult, and a ball that must not go into the sea.
   - Loop City: loops and corkscrews. Last, after a trial, as cars and balls have to hold on to a road overhead.
   - Small pieces for any of them: car transporters as ramps, half pipe walls, split roads, wind tunnels.
3. Downhill, a third mode: no engine, only gravity, steering and brakes. Three to five short rounds down a steep
   road in cars drawn at random, each round with a twist. Getting down at all counts, and first counts more.
   With contact on. Also as golf, where the ball rolls along. Made: `Road::Downhill`, which is no course
   for the other modes. Four rounds of about 90 seconds on 700 m of height, the last one with double points. The server draws the
   twists and what everybody rolls in, cars and motorcycles. Heavy ones roll a little better, close behind somebody there is
   less wind, and straw bales cost speed. A twist is a rule like those of Party Night: `Rule::HILL`. Alone it is played against bots.

## Planned: motorcycles
- Four to start with. A basic scooter that everybody has from the start, and three to unlock by something
  done in the game: a long, low V-twin cruiser, a crotch rocket, and a dirt bike, which belongs to the ramps
  of Quarry Drop. Invented makes, no real brands. A sidecar with a golf bag in it may come later.
- They fit between two lanes of cars, which is where their near misses come from. In exchange they are light: they
  hit the ball less hard, traffic knocks them over, and a crash throws the rider off, who has to pick the bike up.
- They lean into bends and balance by themselves. Nobody has to hold one upright, with a wheel, gamepad or keys.
- The cruiser is slow to turn and hits hardest, the crotch rocket is the fastest and the least forgiving, the
  dirt bike jumps and lands best and minds grass and sand least, and the scooter forgives everything but is slow.
- Views from the saddle with handlebars and mirrors, riders with helmets, and an engine sound for each.

## Later
- Golf meets open world: get out anywhere, swap cars, and play holes across a larger
  map. A long-term direction, so don't build for it now beyond the separation above.
- Lifetime style points, saved on each player's PC, buy cosmetics: paint, wheels,
  balls, ball trails, and hit effects. Cosmetics never change how the game plays.
- Decided: at the mall somebody has one odd job a day for everybody. It pays once, and there are no streaks:
  whoever misses a day loses nothing.
- The shop has four tabs, Car, Extras, Driver and Ball, with groups under headings, and shows all
  of it, only what is theirs, or what they can afford.
- Decided: a thing is bought once and fits every car, but every car and bike remembers what was put on it. Ball,
  driver and the letters on the plate are the player's, and the same in all of them.
- Decided: next to the ready-made colors there is one wheel to mix any plain color, bought once for all cars and clothes. The
  red of tail lights and the pink of the ball aren't on it, and the server sees to that too.
- Decided: tuning is Tires, Height and Camber. It is free, each car has its own, and friends see it. Height and Camber are for
  looks only, and every car goes as low as it can without a tire going through the metal. The pickup and the golf cart can be
  lifted too, on larger tires with the tread of those they drive on. No engine parts.
- Decided: tires are Street, Slick, Drift and Off-road, and they change how a car drives. Drift tires are the drift setup, and
  there is no other. Everybody drives any of them with friends. Only rounds on street tires count for the leaderboards, and
  street tires drive exactly as cars did before there were others.
- Some things are earned and not sold, such as the gold paint for the best ten on a leaderboard of the week.
  The shop says what to do for them and how far it is. They are for good, and only for looks,
  so only the game itself counts. Bots are nobody to beat, and what the computer drives counts for nothing.
- The expensive ones move, others notice them, and they go off at big moments:
  - Hole shows: fireworks, a jackpot, an abduction and a kraken. In a race they stand beside the line,
    never on the road. Whoever still has to get there sees through them. Whoever is done and
    waits gets to watch those of the others.
  - Roof buddies dance to the music, lean, panic at near misses, and fly off in a crash. They get
    thinner to look through when the car is fast.
  - Bobble heads swing by the real forces of the car. One counts how often you cut up traffic, one is the
    player, and one is the last player they beat.
  - Glasses that spin or light up, and dances that bring their own dance floor.
  - Paint that moves by itself: a galaxy, lava, and liquid chrome.
  - A comet ball with a tail that grows with its speed, and a disco ball that throws spots over the road.
    Both stay in their owner's color.
  - Tire smoke in color, and one kind in which a dragon takes shape the longer a slide goes on. Smoke
    stays low and full of printed holes, and nobody loses sight of their ball behind a dragon.
  - Entrances: down from a helicopter, out of a cloud of bats, or up through the road, all within the
    introduction. They never delay the start, and are skipped with it.
  - The Midas car is for those who own all five legendary cars. Traffic it nearly touches is gold for a
    few seconds, which changes nothing but its color.
  - Everything can be tried for free in a round alone, and shows itself in motion in the shop.
  - No advantage: they hide neither the road nor the ball. No real brands, people or dances.

## Out of scope
Browser and mobile versions, VR, accounts, progression, currency, matchmaking,
a course editor, free roam, soft-body damage, and installers.

## How to work
Make reasonable decisions yourself and note the important ones in docs/. Ask
me only if something blocks you or would change the core design. Keep tuning
values (handling, ball, force feedback, traffic, scoring) in one config file with a live
debug panel so I can adjust the feel. Finish with instructions to run locally,
host the server, and send the game to friends.
