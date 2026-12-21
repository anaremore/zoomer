# Build "Zoomer": online highway golf at 250 km/h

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
- Friends download a zip, run it, and enter a room code. No installer or account.
- The game and server compare protocol versions and show a clear "update needed"
  message when they don't match.

## Core loop
1. Create a room and get a short code. Friends enter it to join.
2. Pick a car, color, and ball. The host picks one course or a round of several,
   and traffic density.
3. Everyone tees off together after a countdown, each with their own ball, on the
   same road in the same traffic.
4. Hole out. After the first player finishes, the rest get a limited time.
5. Scorecard after each course, running total for the round, one-click rematch.

## Driving
- Arcade-sim handling: weighty and stable at 250+ km/h, with quick lane changes,
  progressive grip loss, and recoverable slides.
- Use a custom vehicle model at a fixed timestep of at least 240 Hz with render
  interpolation, not a general physics engine. Model front tire slip angle,
  lateral force, load, and self-aligning torque, since force feedback needs them.
- Three cars with real tradeoffs (acceleration, top speed, agility).
- Automatic gearbox, with optional paddle or H-pattern manual.
- Cockpit (default), hood, bumper, and chase cameras. Convey speed through FOV,
  subtle shake, wind audio, and roadside detail. Include a reduced-motion setting.

## Input
- Keyboard, gamepad, and steering wheel, hot-swappable mid-race. All controls are
  rebindable, with a live input display in settings.
- Keyboard: smoothed steering, with less steering angle at speed.
- Gamepad: analog steering and triggers, adjustable deadzone and response curve,
  and rumble.
- Wheel: guided setup (turn left/right, press each pedal, pull each paddle) that
  detects axes, inverted or combined pedals, and resting positions. Support pedals
  and shifters that appear as separate USB devices. Save per device.
- Wheel steering is direct: no smoothing or speed-based steering reduction. Offer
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
grip, hitting power and how hard a knock it survives. All are unlocked from the
start, and tests keep every car within 8% of the average bot score in both modes, so
a silly car is never a wrong choice. Every car has its own engine and horn sound, and
the police car also has a siren with flashing lights. Other players hear them too.

Weight decides collisions. A bus knocks cars and vans off the road and keeps going,
and a pickup does the same to cars but loses more speed. Trucks stop everyone. Paint and other cosmetics come later.

## Golf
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
- If you pass your ball, it drops back in ahead of you after a moment and costs a
  stroke. Nobody ever has to turn around. Out of bounds works the same way.
- At the hole, reward a controlled approach: the ball drops only below a speed
  limit, shown clearly, with a forgiving catch area.
- Balls pass through other players and their balls by default. A host option,
  "Contact", lets players hit each other's balls.

## Traffic
- Traffic is the moving hazard, for the car and the ball. The ball bounces off
  vehicles believably, can be punted forward by a truck, and can land in a pickup
  or open trailer and ride along until hit or dropped.
- The ball never affects traffic, which keeps traffic identical for everyone.
- Near misses and slipstreaming charge a boost meter, which means longer drives. A
  crash halves it. Weaving through traffic is how you earn power.
- Near misses also earn style points: more for higher closing speed, a smaller gap,
  and longer streaks. Clean drifts earn style too, once the handling supports real
  slides. Contact ends a streak. Every 2,500 points takes one stroke off, up to 3
  per course.
- Contact is forgiving. Side rubs, corner clips, and gentle rear-end bumps cost
  some speed but never stop you. Only a fast, square hit is a crash, with a respawn
  within about 1 second at good speed and brief invulnerability. A crash costs time, not a
  stroke, and leaves the ball where it is.
- Vehicles keep believable lanes and speeds, and signal before changing lanes.
  They never spawn in view or form an impassable wall, and no vehicle may appear
  in a ball's path without time to see it.

## Courses
- Nine courses across two settings, a night city expressway and a sunset coastal
  highway. Build three excellent ones first (a short par 3, a par 4, a long
  par 5), then the rest.
- Each course is 1.5-5 km and takes about 1-2.5 minutes. Traffic flows one way on
  3-4 lanes. Courses are fully enclosed, with clear edges.
- Give every course one memorable idea, such as a banked curve that feeds the
  ball, a tunnel to bank shots through, a ramp over a gap, a fork with a risky
  shortcut, crosswind on a bridge, or a steep downhill.
- Holes fit the road: a toll booth lane, an off-ramp funnel, a drain in a plaza,
  the open back of a moving truck.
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
- Everyone connects out to one dedicated server on Clank, a hosting platform that
  exposes only HTTPS. Use secure WebSockets with compact binary messages, and
  provide a health check endpoint. Never let old position updates queue up behind
  new ones: keep only the latest when a connection is slow.
- Each client simulates its own car and its own ball, so driving, hits, and force
  feedback have no network delay. Send state at 20-30 Hz and render others from an
  interpolation buffer, with brief extrapolation when updates are late. Send each
  hit as an event so other players see the shot cleanly.
- In Contact mode, the ball's owner decides the result of a hit.
- Synchronize clocks with the server. Traffic is a deterministic function of course
  seed and server time, so all players see the same vehicles without streaming
  them. Make it identical across Windows, Linux, and macOS by using integer or
  fixed-point math, or a portable math library. Traffic vehicles recover from
  crashes locally. The exception is a vehicle knocked off the road by a heavy car:
  send that one hit as an event, since its path follows from the hit alone.
- The server owns room state, start times, strokes, scores, and rematches. It
  rejects malformed messages and impossible movement. This is for friends, so no
  further anti-cheat is needed.
- Player cars pass through each other. Fade nearby cars and other players' balls so
  they never block the view.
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

## Look and sound
- Show mph and yards by default, with km/h and meters as a setting.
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
  traffic, a sharp road ahead, and thin white speed lines at the screen edges.
  Motion blur and speed lines are adjustable and can be turned off.
- At night, use lit window grids, simple stretched reflections on wet road, and
  restrained glow. Keep it graphic, not a bloom-heavy neon look.
- Readability beats style. Traffic, lane gaps, and turn signals must be easy to
  read at 250 km/h, so effects never hide them.
- Cars are original, boxy designs in the spirit of the 1970s and 80s, in solid
  colors. Traffic mixes hatchbacks, wagons, vans, pickups, and trucks with varied
  loads, all recognizable by silhouette.
- The cockpit is a showpiece: chunky low-poly dashboard, working gauges and
  mirrors, and driver's hands that follow the real steering input. Let wheel users
  hide the in-game wheel and hands.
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
- Unit test traffic determinism, stroke counting, scoring, round state, and
  the force feedback limits, zeroing conditions, and watchdog.
- Compare traffic checksums between Windows and Linux in CI.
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

## Planned: big crashes
Bumps and glancing hits stay forgiving. Above them are two rarer, bigger outcomes:
- Disabled: the car stops working but the driver is fine. They get out and repair it
  on foot, with traffic still passing, then drive on.
- Catastrophic: the driver is thrown out of the car. A short replay of the accident
  plays, then they go back to the start of the course with the clock still running.
  That is meant to hurt, so only the very worst crashes do it. The replay can
  always be skipped, and it never pauses the match for anyone else.
- Both must be rare for someone driving reasonably well. Measure how often the bot
  triggers them. A driver standing on the road is safe from traffic, ragdolls stay
  cartoonish with no blood, and force feedback is off outside the car.

## Planned: on foot
- Whenever someone is out of a car they control their character directly: walk, run,
  jump and look around in third person, on keyboard, controller, or wheel and pedals.
  Repairs happen by walking to the car, never in a cutscene.
- A player is a person who may be in a car, not a car. Keep the person, the car and
  the seat separate in the rules, the network messages and the camera. Repairs, riding
  along and pursuit modes all build on that one system.
- Start small: getting out, walking, repairing, and getting into any seat.

## Planned: social
- Riding along: hop into another player's car as a passenger, as many as it has seats
  (the bus has room for everyone). Passengers can look around, honk, and mark a line
  for the shot. Finished players can ride with whoever is still playing, so nobody
  waits at a results screen.
- Quick chat first: one-button phrases and emotes over the car, plus typed chat in the
  lobby and results.
- Proximity voice: friends get louder as they pull alongside, passengers hear each
  other clearly, and the sound has the same doppler and panning as traffic. Opus audio
  goes through the game server. Push to talk by default, with mute and volume for each
  player. The microphone stays closed until the player turns voice on.

## Later
- Golf meets open world: get out anywhere, swap cars, and play holes across a larger
  map. A long-term direction, so don't build for it now beyond the separation above.
- Lifetime style points, saved on each player's PC, buy cosmetics: paint, wheels,
  balls, ball trails, and hit effects. Cosmetics never change how the game plays.

## Out of scope
Browser and mobile versions, VR, accounts, progression, currency, matchmaking,
a course editor, free roam, damage modeling, and installers or auto-update.

## How to work
Make reasonable decisions yourself and note the important ones in the README. Ask
me only if something blocks you or would change the core design. Keep tuning
values (handling, ball, force feedback, traffic, scoring) in one config file with a live
debug panel so I can adjust the feel. Finish with instructions to run locally,
host the server, and send the game to friends.
