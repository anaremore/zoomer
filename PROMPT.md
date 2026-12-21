# Build "Zoomer": an online A-to-B traffic-weaving racer

Build a native desktop multiplayer game in Rust, inspired by the No Hesi servers
for Assetto Corsa: high-speed highway driving through dense traffic, where close
passes are rewarded and crashes hurt. The twist is that it is a point-to-point
race. Everyone starts at A, and first to B wins.

Three things matter most: how good the driving feels, real force feedback on
steering wheels, and a smooth frame rate. When something has to give, cut
content, not those.

My wheel: Logitech G29 (900 degrees, three pedals, paddle shifters). Friends' wheels: [MODELS, OR "NONE"].

## Platforms
- Windows is the primary platform. Linux is supported. macOS is best effort, and
  force feedback is not required there.
- Friends download a zip, run it, and enter a room code. No installer or account.
- The game and server compare protocol versions and show a clear "update needed"
  message when they don't match.

## Core loop
1. Create a room and get a short code. Friends enter it to join.
2. Pick a car and color, then ready up. The host picks route and traffic density.
3. Synchronized countdown, then race A to B in about 3-4 minutes.
4. Results: finish order, time, top speed, near misses, best combo. One-click rematch.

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
  - Subtle road texture, curbs, scrapes, and short impact jolts.
- Update from a dedicated thread, independent of frame rate, at the highest rate
  the device handles reliably. Never let a slow device call block the game.
- Settings: overall strength, separate gains for each component above, minimum
  force, smoothing, and invert direction. Show a live force graph with clipping.
- Safety: start at low strength, enforce a hard force and rate-of-change limit,
  and ramp in after spawning. Zero all forces on pause, focus loss, respawn,
  disconnect, exit, and panic. A watchdog zeroes force if physics stops updating.
- Detect device capabilities at runtime. Without force feedback, the game must
  still be fully playable.

## Traffic and risk
- Near misses, scored by closeness and relative speed, build a combo and charge
  a boost meter. Slow driving drains the combo and a crash resets it. Clean,
  risky weaving should therefore be the fastest way to B.
- Slipstreaming behind traffic and players also charges boost.
- Light scrapes cost speed. Hard hits cause a crash, then a respawn within about
  2 seconds at reduced speed with brief invulnerability.
- Traffic drives in believable lanes and speeds, and signals before changing
  lanes. It must never spawn in view or form an impassable wall.

## Routes
- Two routes of roughly 10-12 km: a night city expressway (tunnels, bridges,
  sweeping curves) and a sunset coastal highway.
- One-way, 3-4 lanes, with varying width, elevation, and curvature.
- Define each as a spline plus data. Generate road, barriers, and scenery from it
  in streamed chunks. Give roads, traffic, and players a shared track coordinate
  system (distance along the route, lateral offset).

## Tech
- Rust stable and the current stable Bevy release. Pin versions and commit the
  lockfile. Bevy's API changes between releases, so check docs for the pinned
  version instead of relying on memory. Keep third-party plugins to a minimum.
- One Cargo workspace: `sim` (vehicle, traffic, scoring; no Bevy dependency),
  `protocol`, `client`, and `server`.
- The server is a small headless binary with in-memory rooms and no database or
  rendering dependencies, shipped as a Docker image.
- Set up fast incremental builds early. Hot-reload the tuning file so handling
  and force feedback can change without recompiling.

## Networking (2-8 players)
- Everyone connects out to one dedicated server, so nobody else needs port
  forwarding. Use an encrypted, maintained UDP-based transport, with unreliable
  messages for car state and reliable messages for events.
- Each client simulates its own car, so input and force feedback have no network
  delay. Send state at 30 Hz and render remote cars from an interpolation buffer,
  with brief extrapolation when packets are late.
- Synchronize clocks with the server. Traffic is a deterministic function of room
  seed and server time, so all players see the same cars without streaming them.
  Make it identical across Windows, Linux, and macOS by using integer or
  fixed-point math, or a portable math library. Send only exceptions, such as a
  traffic car that has been hit.
- The server owns room state, race start, finish order, and rematches. It rejects
  malformed messages and impossible speeds or teleports. This is for friends, so
  no further anti-cheat is needed.
- Player cars pass through each other by default, since contact at these speeds
  feels bad with latency. Fade nearby cars so they don't block the view.
- Handle late join (spectate), a 15-second reconnect window, and host migration.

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
- Give each route a small fixed palette. City: deep blue and violet night, with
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
- Before building out the first route, make one short, fully polished stretch of
  road as the visual target. Show me screenshots and get my approval.
- Minimal HUD in bold, slanted type on dark panels with one accent color: speed, gear, boost, combo, position, progress bar with all players.
- Procedural engine audio tied to RPM, plus wind, tire, pass-by, and tunnel sound.
- Create assets in code or use CC0 assets and record their sources. No real car
  brands, logos, or No Hesi branding.

## Build order
Work in this order. From step 2 on, keep the game playable, and commit after each.
1. Wheel test: a minimal Bevy window that reads my wheel and pedals and plays a
   safe, adjustable constant force through SDL3. Stop and let me test it. If it
   doesn't work on my hardware, solve that before building anything else.
2. One car on a test road with physics-driven force feedback. Tune until driving
   is fun with no other features. Stop and let me play.
3. One full route with streaming, then deterministic traffic and collisions.
4. Near misses, combo, boost, crash and respawn, finish: a complete solo race.
   Stop and let me play.
5. Rooms, clock sync, remote cars, and the full multiplayer race loop.
6. Second route, remaining cars, audio, visual polish.
7. Performance pass, release builds for each platform, server Docker image.

## Verification
Don't call a step done because it compiles. Run it.
- Unit test traffic determinism, near-miss scoring, race state transitions, and
  the force feedback limits, zeroing conditions, and watchdog.
- Compare traffic checksums between Windows and Linux in CI.
- Test that traffic never overlaps itself and always leaves a passable gap, across
  many seeds and every density.
- Run the real game, take screenshots, and fix what looks wrong.
- Log force output over a scripted drive, and check for spikes, oscillation, and
  clipping before asking me to try it on the wheel.
- Run two or more clients through a full race with 100 ms latency, jitter, and 2%
  packet loss. Confirm that they agree on traffic and results.
- Write a bot that can finish a race, and use it for soak and load tests.
- Measure against the performance budgets and report actual numbers, naming the
  hardware. Say plainly what you could not test, such as wheels you don't have.

## Out of scope
Browser and mobile versions, VR, accounts, progression, currency, matchmaking,
chat, free roam, police, damage modeling, and installers or auto-update.

## How to work
Make reasonable decisions yourself and note the important ones in the README. Ask
me only if something blocks you or would change the core design. Keep tuning
values (handling, force feedback, traffic, scoring) in one config file with a live
debug panel so I can adjust the feel. Finish with instructions to run locally,
host the server, and send the game to friends.
