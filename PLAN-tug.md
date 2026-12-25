# Tug of War: build plan

Two teams of two. One golf ball, 5.6 m high, lies in the middle of the highway. Push it through the other
team's goal. First to three goals, or whoever is ahead after four minutes.

Line numbers are those of `6b58675` (`feat/bike-boards`). When it was written, nothing had been built yet.
**"Model"** marks numbers from small Python models made for this plan. One is a line with four cars, delays,
jitter and silences. The other is a flat road with simple drivers and no network. They are good for comparing
ideas and as first values, not as proof. Step 1 replaces them with measurements.

## Where this stands (December 25, 2026)

Paused: Tug of War comes after 0.3.0. Branch `feat/tug`. Steps 1 and 2 are done, bots included, and most of step 3. The rest of this
file is the plan as it was written before that. **Where the two differ, the code and this section are right.** The mode is in no menu, no event,
and no server allows it by itself. To try it: `cargo run --release -- --tug`, on a bad line with `--trouble 75,20,0,1`.
How to measure it is in `docs/BUILDING.md`.

**What became different from the plan**

- The ball weighs 4 t, not 8: with 8 whoever pushed first went on pushing. Goals are 120 m from the middle, not 320: with that hardly anybody
  scored. The next ball falls 7 s after a goal, so everybody can drive back.
- Whoever is alone against two pushes twice as hard. Cars weigh the cube root of their real weight. Tires dig in against the ball.
- Whoever let one in gets a full tank of boost. Cars tip over from hits alone in this mode.
- These three (120 m, 7 s, double strength) stay until a person has tried them.

**Step 3, what is there**

1. Camera (`client/src/tug/crane.rs`): near the ball it goes up and back to look over it, further up if the ball is between it and the car,
   and it is never inside. A test rolls the ball past from 12 sides. Looked at in pictures: pushing, ball behind the car, ball lost.
   With the ball right behind, it still covers part of the car while the camera catches up in a turn.
2. What one sees (`board.rs`, `stage.rs`): score, clock and ball between the goals from one's own side; yellow and turquoise; goals that say
   PUSH IT HERE and KEEP IT OUT; chevrons; a mark that points at a ball out of the picture; a ball with a stripe; names in team colors; a table of
   results with goals. The introduction ends over the ball.
3. Rules for better matches (`sim/src/tug.rs`): a ball held from both sides for 3 s slips out to the side (`SLIPS`), and the next one falls
   30 m into the half of whoever leads, for every goal between them (`LEAD`).
4. Calmer corrections: a spring (`SOFT`) instead of a plain fade.

**Measured** (bots, whole matches; "before" are the rules of step 2)

| | draws | lead changes | three goals |
|---|---|---|---|
| 1v1 before, 60 matches | 35% | 5% | 47% |
| 1v1 with `SLIPS`, without `LEAD`, 100 | 0% | 4% | 69% |
| 1v1 with both, 48 * | 0% | 19% | 75% |
| 2v2 before, 60 | 2% | 10% | 80% |
| 2v2 with `SLIPS`, without `LEAD`, 100 | 0% | 13% | 83% |
| 2v2 with both, 48 * | 0% | 19% | 83% |

\* With 40 s of extra time and 10 m instead of 5 as "in the middle" (`YARD`). Both were taken out again, as `SLIPS` alone leaves no draws. **So exactly the
rules in the code have not been measured yet.** 48 matches are few: a share of 19% may as well be 10 or 30%.

All those draws were one and the same: two equal cars nose to nose on the exact middle, 0:0 for four minutes. Two friends in the same car
would get that too. Extra time and a wider middle don't help against it.

How much the ball trembles, for one player at 150 ms: 44 m/s² before, 15 now; for the three others 22 to 25 before, 9 to 11 now. Four at 75 ms: 14 before, 7 now.
Corrections are about as large as before. With one at 150 ms the screens are a little further apart: 1.4 to 1.6 m instead of 1.1 to 1.3. Softer still (`SOFT` 6) gives 11, but then it is 2.1 m.

**Left of step 3, in this order**

1. `RUNS=100` of `tug_matches`, `tugs` and `tug_on_all_lines` with the rules as they are. Try `LEAD` 0, 30, 45 and 60. Lead changes can't get much over 37% among
   equal teams, as a match goes to three goals. Now the bots' cars differ a lot in strength, which costs some.
2. Look at pictures that nobody has looked at so far: the goal with its paper, the falling ball with ring and shadow, the slip with its dust, the introduction,
   the end, the table of results, and a player of the turquoise team, who drives the other way. All of them at 1280x720 too. `--net-shots` takes most of them by itself.
3. In the pictures so far the goal's board was partly behind the score while pushing. The camera looks up a little more since then. Not looked at yet.
4. Hear it: chord at a goal, thud of the falling ball, pop of the slip.
5. The camera from the other seats (cockpit, dash, hood), on foot, in replays and clips. It is kept out of the ball there, but nobody has looked.
6. Frame times with `--along --steady --race`, within 5%: ball with dimples, paper, two goals.

**Open thoughts**

- The slip has to be tried by a person: is it clear why the ball jumps aside? If not, let it tremble for half a second before.
- `LEAD` can be seen by everybody and is the same for both, but whoever leads 2:0 defends 60 m instead of 120. If that feels unfair, count it only once.
- Bots never go back to ram. A person would, and could win a standoff that way. It would make their matches livelier than any rule.
- Clock and rules don't say that a level match goes by whose half the ball is in until the last 20 s. That may be too late.
- Still to do after step 3: the menu and lobby (step 5), the other three courses, clips, music, light traffic.

## 0. Decisions in short

| Question | Answer |
|---|---|
| Who decides where the ball is? | The server, always. Every game tells it how hard its own car has pushed. |
| What do I see? | My own push at once. The others' pushes are guessed for a moment, then corrected softly. |
| Ball | radius 2.8 m, 8 t, only rolls (never flies), slowly stops by itself |
| Match | one continuous match: first to 3 goals, at most 4:00. No restart between goals |
| Teams | 2v2, empty places filled by bots. 1v1 and 1v2 work |
| Where | 600 to 720 m in the middle of Long Drive, Coast Bends, Rough Side and Beach Boulevard |
| Getting out, fists, damage | none |
| Traffic | none at first, light later |
| Leaderboard, recorded rounds, daily | none |
| Party Night | not in the first version |

## 1. The ball online

### 1.1 What is there already

- Everybody simulates their own car at 240 Hz (`sim/src/lib.rs:68`), and all clocks run at the server's present.
  The transport is a WebSocket over TCP, so a loss is a pause and then a burst. `Play` and `News` carry only
  the latest (`protocol/src/lib.rs:275`, `:345`).
- Golf balls belong to somebody, and `Report::number` settles who hit last. That works for a hit now and then,
  not for four cars that lean on one ball all the time.
- Car against car is the pattern to copy: `against_rivals` (`sim/src/contact.rs:277`) works out only the own
  car's share, softer the later the other is seen (`PRESS_LATE`, `:46`).
- The server has a world of its own (`World::host`, `sim/src/shared.rs:99`), stepped at 240 Hz by
  `Traffic::advance` (`server/src/traffic.rs:196`) every 16 ms (`server/src/http.rs:74`). The ball can live there.

### 1.2 Four designs

Model, 2v2 with ramming. Delay is **one way**, so the ping is double. "Apart" is how far the screens disagree
about the ball, 95% of the time.

| | A. Every game decides, others follow | B. One keeper, who changes | C. Server simulates from the cars it hears of | D. Server adds up reported pushes |
|---|---|---|---|---|
| Apart at 40 ms | 0.15 m | 0.11 m | 0.06 m | about 0.1 m |
| at 75 ms | 1.2 m | 6.2 m | 0.46 m | 0.24 m steady, 0.34 m ramming |
| at 150 ms | 5.7 m, never heals | 38 m | 2.1 m | 1.5–1.8 m |
| Feel of my own push | at once | at once for the keeper only | at once, then taken back | at once, and it counts |
| Four at once | drifts apart | keeper changes all the time | fine | fine |
| Fair, 15 ms against 75 ms, equal cars, 20 s | – | keeper wins | **ball moves 265–320 m for the slower line** | 0–1.4 m |
| Cheater | owns the ball | owns the ball | can only lie about the car | can push as hard as their car could, not much more |
| Code | least | much (handing over) | medium | medium, about C plus a few fields |

C fails for a reason worth knowing: a push is made of centimeters of overlap, and the server only guesses where
a late car is. Those centimeters are then the guess, not the push.

**Chosen: D.** The one who feels the contact measures it, and the server alone adds it up.

### 1.3 A push in numbers

**Ball.** New `sim/src/tug.rs`. State: `x, s, vx, vs`. It rolls in road coordinates and never leaves the ground.

- Rolling resistance 2 kN + 1.8 kN per m/s. From 12 m/s it rolls on for 41 m (model).
- A bend turns it like any ball: take `vel.x -= bend…`, `vel.s += bend…` from `Ball::step` (`lib.rs:511-517`).
- Radius 2.8 m, because the sign of the gantry hangs about 5.75 m over the road (`client/src/scene.rs:596`: middle 7.0,
  2.5 high).
- Walls: `|x|` at most 10.2 m (`HALF_ROAD` 13 − 2.8), speed across × −0.45.
- **The road is slightly hollow for the ball:** beyond 4 m from the middle it is pulled back, growing to 1.5 m/s²
  at the wall. Without it an equal 1v1 leaves the ball at the wall 65% of the time and only 6 of 12 rounds get
  a goal in 150 s. With it 2%, and 12 of 12 (model, goals at 150 m).

**Contact.** The nearest point of the car's box to the ball, as in `meet_giants` (`sim/src/downhill.rs:227`). The
ball is round, so a low car gets further under it. Its radius at bumper height `h = min(0.65 × car height, 2.8)` is
`sqrt(2.8² − (2.8 − h)²)`: 1.97 m for a sports car, 2.32 pickup, 2.67 bus, 2.76 truck.

**Force.** A soft spring: `f = µ · (ω²·depth + 2·0.8·ω·closing)`, ω = 20/s, never pulling, µ the reduced mass of car
and ball. The car feels all of `f`. The ball gets at most 150 kN, so ramming is a nudge.

**Weight.** With real masses (0.31 t to 19.6 t, `garage.rs` × `PLAYER_WEIGHT` 1.4) a truck would decide every match.
Only for this contact a car weighs `1.4 · cube_root(mass / 1.4)` t, with `mass` from `garage.rs` (model):

| Car | weighs here | pushes | alone, top speed of the ball | 150 m alone |
|---|---|---|---|---|
| Scooter | 0.76 t | 15 kN | 7.3 m/s | – |
| Golf cart | 0.99 t | 20 kN | 9.9 m/s | – |
| Coupe | 1.40 t | 24 kN | 12.1 m/s | 17 s |
| Pickup | 1.72 t | 28 kN | 14.2 m/s | 16 s |
| Bus | 2.87 t | 34 kN | 17.3 m/s | 14 s |
| Truck | 3.02 t | 27 kN | 14.0 m/s | 16 s |

Two coupes reach 22 m/s, two against one 12 m/s, bus against coupe 4.7 m/s. Boost for 4.5 s: 10.6 instead of
7.5 m/s after 5 s. Ramming at 15 / 26 / 40 m/s gives the ball only 1.4 / 1.6 / 1.8 m/s and throws the car back.
**Pushing wins, ramming disturbs.**

### 1.4 Messages

`Play` (up, `SEND_EVERY` = 60 a second, `protocol/src/share.rs:13`) gets `effort: Option<Effort>`:

- `sum: (i32, i32)`: everything my car has given the ball since the kick-off, in 10 kg·m/s. A sum, so a lost or late
  message costs nothing.
- `lean: (i16, i16)`: what my **engine** wants to give right now (weight × acceleration along the contact), zero
  0.15 s after the last touch.
- `kickoff: u8`, so that nothing old counts for a new ball. The step is `state.tick`, already there.

`News` (down) gets `tug: Option<Tug>`, sent like `pursuit` (`outbox.rs:50, 143, 211, 236`), about 60 a second:

- `tick`, ball place in cm and speed in cm/s;
- `applied: [(i32, i32); 4]` and `lean: [(i8, i8); 4]` by place on the grid;
- `kickoff`, `drops: u32` (step at which the ball lands), `goals: [u8; 2]`, `help: [u8; 2]` (`k` by team), `over: Option<Side>`.

Estimate: 10–15 bytes up, 40–60 down. `MAX_TO_SERVER` 768 and `MAX_TO_CLIENT` 3000 (`:87`) are far away, but extend
the size test (`room()`, `:1296`, and the full `News` at `:1478`). `VERSION` 41 → 42 (`:56`).

### 1.5 The server

In `Traffic`'s world. `step_traffic` (`shared.rs:108`) also calls `roll_giant`. For each report, after `state` in
`play` (`rooms.rs:1708`):

```
late  = now − report.tick, at most 0.25 s
d     = report.sum + half(report.lean) · late − applied[slot]
d     = trimmed (below)
ball.v += k · d / 8 t;   ball.pos += k · d / 8 t · min(late, 0.15 s) / 2;   applied[slot] += d
```

`k` is 1, or the help for a player alone against two (2.4). It multiplies only here and in the prediction, never `sum` or `applied`.

Between two reports it keeps adding `half(lean)` and counts that as applied, until 0.25 s after the report's step.
Whoever goes silent stops pushing, and nobody else notices anything but that.

- **Why the engine and why half:** passing on the contact force itself makes all four cars bounce off the ball
  (off it 59% of the time at 75 ms, model). The engine's wish is calm. All of it still swings a little, half is steady.
- **Slow lines:** `half` shrinks to 0 between 90 and 130 ms one way, by the plain average of `now − report.tick`. Don't take
  `QUICK` and `SLOW` from `server/src/contact.rs:16-17`: those look alike, but have twice the jitter added (`:11-15`), and
  a line of 75 ± 20 ms would count as slow. And don't take the word for it that the switch is right at 90: the model
  was run at 40, 75 and 150 only.
- **Trimming.** A report counts only if the seat drives (not crashed, not gone), our idea of the car
  (`Seat::body`, `rooms.rs:2576`) is within reach of the ball (1.5 m + closing speed × lateness), and the push points
  away from the car. Per second at most weight × boosted acceleration × 1.2, plus one ram (150 kN × 0.1 s) per 0.5 s.
  What is trimmed is told back through `applied`, so the honest player's own game corrects itself. No strikes: a
  bad line looks the same as a small lie.

### 1.6 Each game

In `World::step`, right after `against_rivals` (`sim/src/lib.rs`, before the return for `chase` at `:1630`):

1. Contact of my car with the ball **as shown**, never with the corrected one. A correction of 10 cm would be a kick
   of 50–70 kN.
2. My force goes to my car (through `take`, capped at `boost_top_speed` as in `contact.rs:371`) and to the ball, at once.
3. The others' `half(lean)` goes to the ball, for at most 0.25 s after the step it is from.
4. The ball rolls.

When a `Tug` arrives (`Share::settle`, `share.rs:139`; include its `tick` in the check that waits for our own clock):

1. Take the server's ball at `tick`. Add what I had given by then that is not in `applied` yet, from a ring of my last
   480 sums.
2. Roll it on to my step with my own real pushes from the ring and the others' half leans.
3. The difference to what is on the screen goes into `nudge` and fades with 8/s (like `ball_nudge`,
   `shared.rs:157-190`). More than 8 m apart: jump.

No extra smoothing of the speed. It didn't help (model).

Expected with this (model, one way): correction 1 cm at 40 ms, 4 cm at 75 ms and with 700 ms silences, 11–13 cm at
150 ms (95% each). At 150 ms one way that player loses the ball for a moment now and then (4–11% of the time), and
the other three notice nothing (0.3–0.5 m apart).

`can_be_touched` (`contact.rs:266`) rules here too: right after a crash, for 2 s, a car goes through the ball. So
nobody can wake up inside it.

## 2. The fun

### 2.1 Ten seconds to understand

The introduction shows the ball from my side, then flies to the goal. The board says one line and stays until I
have touched the ball: **PUSH IT THAT WAY** with an arrow, and small: *Your goal is behind you*. My team is **yellow**
or **turquoise**: cars, name tags, goal and strip. Not pink: hot pink belongs to the ball (`scene.rs:50`).

### 2.2 The match

- The ball hangs over the middle and falls: "FORE!". It lies there when play begins.
- Goals are 320 m from the middle, with small differences by course (2.6).
- After a goal the ball sinks into a cup behind the line. The next one falls in the middle **9 s later**. Everybody drives
  back by themselves, nobody is moved, nothing is loaded. It is the same match, so there is no `set_off`, which
  would cost 10 s of introduction and countdown (`GO_TICK`, `lib.rs:71-74`) and 1 s of `LEAD` each time.
- First to **3**. At **4:00** more goals win. With equal goals the ball decides: on whose half it lies, by more than 5 m
  ("BY A YARD"), otherwise it is a draw ("ALL SQUARE"). A ball that is up or just down gets at least 20 s.

**Why many short points:** in the model, whoever breaks through scores. There was no change of the lead in 120 rounds,
and an even 2v2 has a goal after about 34 s (half of them between 31 and 38), 1v1 after 74 s. Pulling the ball
back towards the middle doesn't change that in 2v2 unless it is so strong that 1v1 never ends. So the comeback is
the next ball, not the same one. About 45 s a point, 2–4 minutes a match.

People defend better than my simple drivers, so real points should be longer. If not: goals further apart is one number.

### 2.3 What there is to decide

- **Push straight or at an angle.** Off its middle the ball slips away sideways. Two equal cars head-on hold it for about 12 s,
  then it squirts out to one side (model). Whoever saw it coming is there first.
- **Side by side or one around.** Two sports cars fit next to each other. Or one pushes and the other gets the opponent
  off the ball: contact between cars is always on.
- **Boost together.** 4.5 s full. It comes back by itself in 12.5 s (0.08/s; elsewhere it doesn't, except at a meet, `lib.rs:97`).
- **The losing side:** two coupes need 19 s to get a resting ball to the goal, one needs 32 s. A car needs 8 s or so. There are 10 m free beside it, so a defender
  always gets in front. Whoever conceded gets **full boost** for the next ball, the others keep what they have.
- **Not a kick-off nearer to one side.** In the model 20 m and 40 m decided 60 of 60 rounds, and 80 m 56 of 60 the other way round.
  Who gets there first is what counts, so the ball lands exactly in the middle, late enough for everybody: 9 s for 320 m
  and a turn. Measure that with a truck and a golf cart, and make it longer if they are late.

### 2.4 Teams

- Places on the grid: even is yellow (pushes down the road), odd is turquoise (pushes up). `tug::grid`: 60 m from the middle,
  facing it, `x` = ±1.85 m, used at `lib.rs:1139` like `chase::grid`.
- 4 people 2v2, new pairs each match. 3 people and a bot. 2 people: against each other, each with a bot. 1: three bots.
- Without bots 2 people play 1v1. **1v2:** what the single player gives the ball counts ×1.5, as somebody may leave in the
  middle of a match. In the model the single player wins 0 of 24 with ×1, 22 of 60 with ×1.5 and 59 of 60 with ×2. Start there, try 1.6. The server
  applies it (`k` in 1.5) and tells it in `Tug`, so predictions agree.
- Any car. The cube root above keeps it fair enough, but not even: bus against coupe always wins alone, bus and cart against
  two coupes 20 of 24 (model). Look at it again with real bots (`tugs`, step 4) and change the exponent before anything else.

### 2.5 The rest

- **Getting out, fists, repairs: no.** A person can't push 8 t, and an empty car in the way is only annoying. Same line as Cut Up
  (`Input { door: false, fix: false, .. }` in `World::step`), and `has_fists` (`fists.rs:98`).
- **Damage off**, by `tidy`. Contact on, by `tidy`. Touching the ball never counts as a crash.
- **Crash** (only with traffic, walls): 1.4 s, then back on the road facing the own direction with `AFTER_CRASH` 26 m/s
  (`chase.rs:57`, used at `lib.rs:1784`). Set `back` at `:1773` by team. Whoever lies on the roof is put right:
  `is_set_right` (`tumble.rs:736`).
- **Traffic.** None at first. Later "light": a ball in the middle meets about 1.2 cars a second there, 2.0 with medium, which is
  too much. The ball never stops for traffic, it shoves it: the server wakes the vehicle (`wake`, `bodies.rs:599`) and
  collides it one way. Drivers must see it: add a body for the ball to `world.cars` in `advance` (`traffic.rs:197`), which
  `mind_the_traffic` (`bodies.rs:708`) brakes for on the server.
- **Style** (points for the shop only, `purse.rs`): goal, helped (touched it in the last 5 s), saved within 40 m of the own goal
  ("PAR SAVE"), opponent pushed off the ball, near misses if there is traffic.
- **Golf words:** "FORE!" kick-off. "HOLE IN ONE TON" goal. "GIMME" 30 m before it. "PAR SAVE". "IN THE ROUGH" along the wall.
  "MULLIGAN" for the next ball after 0:2. Not more than one at a time.

### 2.6 Where

The middle has to be the same for both sides, and flat (bends from `road.rs:63-125`):

| Course | Middle | Goals at | |
|---|---|---|---|
| Long Drive | 1500 | 1180, 1820 | straight. The first one to build |
| Coast Bends | 1410 | 1090, 1730 | one long bend, straight at both goals |
| Rough Side | 1590 | 1230, 1950 | ±360: with ±320 the goals would be in its bends |
| Beach Boulevard | 1990 | 1690, 2290 | ±300. An S in the middle, sand beside the road |

So the half length belongs to the course. Beach Boulevard's cove ends at 1665 (`road.rs:129`), and the closed end 60 m behind the goal
is still in it: look at it.
Midnight Spiral has slopes (unfair) and 10.4 m of headroom, Quarry Drop one side open, Movie Studio ramps in the middle: no.
So not `Road::LEGENDARY` (`road.rs:145`) but a list of its own, `Road::LEVEL`.

Ends 60 m behind the goals, closed with tires like in Getaway: `mind_chase` (`chase.rs:427`) with other numbers.

## 3. Alone and with bots

Alone goes through the server inside the game, like Getaway: the line at `menu/mod.rs:1943` (`Request::Alone`), `server/src/home.rs`.
Bots run the same `World` and `Share` (`server/src/bots/mod.rs:266`), so they push by the same rules and need no special code
online.

New `sim/src/bot/tug.rs`, called in `bot.rs:92` beside `pursuit::decide`. For driving anywhere it makes an
`Aim` (`pursuit.rs:13`) for `go` (`:116`), which already turns around, backs off walls and steers. Make both `pub(super)`.
**Pushing needs a few lines of its own** (steer for a point on the ball, full gas): `go` picks lines past obstacles, and backs off
when it stands still against something (`:135-138`), which is exactly what pushing in a stand-off looks like. Each bot, by what it sees:

1. **Behind the ball** (on the side from which I push): drive at it, aiming at a point off its middle so that it rolls towards the
   middle of the road and then the goal. With a mate there, take the other half of the ball (±1 m).
2. **In front or beside it**: drive past with 2 m to spare, on the side with more room, 12 m beyond, turn, back to 1.
   Never reverse around it: my model driver got stuck exactly there.
3. **Ball fast towards our goal** and I am behind it: overtake first, brake against it 30 m further on.
4. **Boost** when the mate also pushes, or with the ball less than 60 m from either goal.
5. The mate already pushes and an opponent is on the other side: one of the two (the higher place) rams that car from the
   side, at most every 6 s.
6. **While the ball is up:** wait 15 m behind the middle on one's own half, standing.

Skill: easy without 4 and 5 and with a slower reaction, hard with both. `hands.rs:95-97` treats driving backwards down
the road as normal only for `chase`; extend that to `tug`, or bots of team turquoise think they are lost.

## 4. Where it fits

**Shape:** like Getaway. For `sim` it is a race with `World.tug: Option<Tug>`. In the protocol `Mode::Tug` is a fourth mode.

### 4.1 Rules (`crates/sim`)

- `lib.rs`: field beside `chase` (`:1022`, `:1066`), grid (`:1139`), door (in `step`), boost (beside the meet's `REFILL`), contact and
  ball (before `:1630`), no finish, `crash`/`respawn` (`:1743`, `:1760`).
- `proof.rs:43`: `.replace(", tug: None", "")`, or every proof changes. `RULES` stays.
- `tumble.rs:737`, `fists.rs:98`, `bot.rs:92`, `traffic` start: no `hold_traffic` as with `chase.rs:386`; keep the arena clear
  with `keep_traffic` (`studio.rs:326`) if light traffic is on.

### 4.2 Protocol

- `lib.rs`: `Mode` (`:414`), `From` (`:434` → Race), `Score::order` (`:633`), `is_tug` beside `is_getaway` (`:1203`), `tidy` (`:1232`):
  contact on, damage off, density 3 (none) or 0 (light). The branch at `:1253` must also turn `Tug` on a wrong course into a race.
- `lobby.rs`: `place` (`:191`) → 7, **the last free bit of `modes: u8`**. A ninth mode needs `u16`. `modes` in `setup` (`:153`).
  `House.modes` starts as `u8::MAX`, so a server that doesn't limit its modes allows it by itself. Not in `events()` (`:143`), which is Party Night.
- `boards.rs:42`: `!= Getaway` → also not `Tug`. New `tug.rs` for the wire (template `chase.rs`, 78 lines).
- Teams follow from `Player.slot`. Nothing like `heist` is needed in `Room`.

### 4.3 Server

- New `rooms/tug.rs`: goals, kick-offs, time, result (template `rooms/chase.rs`, 180 lines). Called where Getaway is:
  `rooms.rs:1397`, `:1432`, `:1518`, `:1615`, `:1618` (after `advance`), `:2263`; `traffic.rs:47`; `bots/mod.rs:272`.
- Order of places: `order()` (`rooms/chase.rs:53`) says who gets which place. Let it deal the teams.
- Result: set `seat.result` directly, `holed` = won, `points` = goals of the team. Not `give_up` (`:2612`), where `holed` is points
  over zero. Wins: `count_wins` (`:2177`) with "is on the winning team", which already takes several.
- Refuse `finish` (`:2079`, `:2099`), keep nothing (`:2206`), not `deadly` (`:1781`; damage is off anyway).
- `match_minutes` doesn't matter. `config.rs:128` (`MODES`, 7 → 8) and the list at `:354`.
- `best` in `view` (`:1214`): goals of the team.

### 4.4 Menu

- **The event page has room.** 22 cards now (`menu/events.rs:24`), 28 fit (`:192`), more than 21 already use the four rows.
  Add two: `Tug on Long Drive`, `Tug on Coast Bends` → 24. Keep names short (last commit). `event_name` (`:70`), `rules_line` (`:99`),
  `pick` (`:149`), rules page (`:316`: no damage, no contact; `:337`: 7 → 8).
- `menu/mod.rs`: `Id::Mode` (`:1390`: add 7 to both orders; `:1395-1425`), `Id::Road` (`:1434`), traffic steps only none/light:
  with `tidy` alone the button would get stuck. `:1943`.
- `pages.rs`: `mode_name` (`:187`), `mode_rule` (`:201`): "Two teams, one giant golf ball. Push it through their goal. First to three."
  `:331`, `:365`. Results (`:1613-1750`): two rows, one per team, goals and names; title "YELLOW WINS".
- `goods.rs:218`, `settings.rs` (`:373` flag, `:390-460` key `"tug"`, `:820`, `:1101`), `fake.rs:379, 574, 621`, `shots.rs:80-104, 2816`.
- **Lobby:** yellow or turquoise beside each name. Changing sides by hand: cut first (see 7).

### 4.5 In the match (`crates/client`)

New `src/tug/` (template `getaway/`, 759 lines): `mod.rs`, `board.rs`, `stage.rs`.

- **Strip** at the top, like Getaway's bar: my goal left, theirs right, a ball between, goals as flags, the clock. Always from
  my side: right is good. Below it, if the ball isn't on the screen, an arrow with the distance.
- **Colors.** Players have different colors, and code relies on it. For team colors change: `color_of` (`net/view.rs:319`: my car and
  ball, tags, wheels), the list of cars for `set_player` (`net/client.rs:815`: the paint of everybody else's own car comes from there,
  through `rides::paint_of`), and `net/view.rs:360`, which finds **whose car it is by its color** and would give both of a team the same
  clothes and plate. Find it by slot. Lists of names use `p.color` directly (board, results, voices).
- **Camera: needed, not polish.** Behind a car that pushes, a ball 5.6 m high hides everything. Within 14 m of it the camera
  rises by about 5.5 m and goes 4 m further back, blending over 0.4 s (`scene.rs:2160`, chase and far view only). It would then fly
  through the gantries' signs, so leave those out of the arena (`scene.rs:1194`).
- **Introduction:** `intro_shot` (`scene.rs:1604`) starts at `GRID`. Give it the place of my car, and a last part over the ball to
  the goal.
- **Goal:** two flagsticks 24 m apart with a banner in the team's color, 9 m up, a painted line, behind it a black disc: the cup. The ball
  sinks into it in 0.8 s. Only drawn, so cars drive over it. The race's finish gate goes away like in Getaway (`FinishGate`, `scene.rs:1256`).
- **Ball:** `hill::props::golf_ball` (`hill/props.rs:293`) with a rounder sphere (its 10 × 16 faces show at this size) and cream with
  **pink** dimples. It turns by the way it goes on the screen. While pushed it is dented by up to 0.35 m (0.96 m after a hard
  ram): scale along the push. Shadow, dust in the gravel, grass and sand sprayed behind it.
- **HUD and others that ask for `chase`:** `hud.rs:422, 430, 704, 736, 842, 883`, `callouts.rs:299`, `main.rs:175, 377-400, 520, 1296`,
  `timing.rs:220-237`, `postcards.rs:134, 202, 710`, `net/client.rs:200, 806`, `net/auto.rs:130, 377`.
- **Replays and clips.** `film.rs:160` (`blend`) and `glide.rs:26-67, 84` list what is moved between two pictures. The ball has to be in
  both or it stutters above 60 pictures a second and in every replay. A goal is a moment for a clip: `clips/mod.rs:159`, `clips/cut.rs`.
  Draw everything in `clips::Cast`.
- **Who watches** gets the ball through `catch_up` (`rooms.rs:1596`) and the same `News`, and has no pushes of their own. Nothing else to do.
- **Voice:** as it is. Everybody hears everybody, which is half the fun. A voice only for the team would be new in `hears` (`rooms.rs:1061`): no.
- **Music:** `Folder::Tug`, `music/tug`, falls back to the course (`audio.rs:298`, `audio/music.rs:66, 102, 127`), `music/README.md`,
  `release/Read me first, client.txt:52`.
- **Sounds:** a deep roll that rises with its speed, a creak while two sides push, a thud for ramming, a crowd that gets louder
  within 60 m of a goal, the cup.
- **Words:** `people/barks.rs` and `lines.txt`: the caddie as commentator, 6–8 lines.
- **Docs:** `README.md`, `docs/PLAYING.md`, `docs/SERVER.md:51, 61, 73`, `docs/BUILDING.md`.

## 5. Order of work

Each step compiles, passes the tests and can be tried.

**1. The shared ball in grey. Decides whether the rest gets built.**
Only: `sim/tug.rs` (ball, contact, walls, places on the grid), `Effort` and `Tug` on the wire, the server's sum, prediction and correction, a grey sphere, and
the mode by a flag in `net/auto.rs`. No goals, no menu. Test in `client/src/net/tests.rs`: it has real clients, a real server and bad
lines (`Trouble(delay each way, jitter, silence per 9 s, % lost)`, `:92`; `gather`, `:315`; `run`, `:296`). `gather` builds four bots with
fixed cars; give it the cars. A steady pushing input is enough, no clever bot. Log per step: ball on every screen, on the server,
whether each car touches it.

| Line (each way) | corrections, 95% | screens apart, 95% | off the ball while pushing | |
|---|---|---|---|---|
| two clients, `(40, 12, 0, 1)` | ≤ 5 cm | ≤ 0.25 m | ≤ 2% | |
| four, `(75, 20, 0, 1)` | ≤ 10 cm | ≤ 0.5 m | ≤ 5% | **has to hold** |
| four, `(50, 25, 700, 0)` | ≤ 10 cm | ≤ 1.2 m | ≤ 8% | **has to hold** |
| one `(150, 30, 0, 1)`, three good | ≤ 10 cm for the three | ≤ 0.7 m | the slow one ≤ 15% | |

And: 15 ms against 75 ms, equal cars pushing for 20 s: the ball moves by **≤ 3 m** (**has to hold**).
If one that has to hold is missed by less than double: ω 14 instead of 20, then `half` → a third. If it is missed by more, stop and
talk. The way out is a ball that feels heavier (12 t, slower) before it is another design.
Then drive it by hand with `Trouble` in between: does it feel like pushing something heavy, or like pushing something on ice?

**2. Rules.** Teams, `grid`, goals, kick-offs, time, closed ends, boost, crash, no doors, the hollow road. Server's `rooms/tug.rs`, result, wins.
Playable by flag with grey boxes for goals. **Try pushing at an angle, in corners, and side by side by hand here:** that is what
the models know least about.

**3. What one has to see.** Team colors, strip, arrow, camera, the line at the start. Somebody who has never seen it plays one match:
do they push the right way within 10 s?

**4. Bots, and alone.** `bot/tug.rs`, `Home`. The ignored test `tugs`, like `chases` (`rooms.rs:3994`): 40 matches per pairing, prints length
of a point, goals, who wins, changes of the lead, time at the wall, by course, skill and cars. Tune goals' distance, 1v2 factor and
the exponent of the weight with it.

**5. Menu, lobby, results, all lists of modes** (4.2–4.4), the other three courses, `--menu-shots`.

**6. Looks and sounds** by `docs/LOOK.md`: ball, goals, cup, dust, introduction, clips and replays, music folder, words. `--postcards` before and
after, `--along --steady --race` within 5%.

**7. Light traffic, style points, docs.** Then the full test run and a match over real bad lines.

### Tests worth keeping

1. `net/tests.rs`: four clients on `(50, 25, 700, 0)` push for 20 s. Screens apart and corrections stay under the numbers above.
   This is the one that would really hurt and that nobody would notice alone.
2. Same place: equal cars, 15 against 75 ms, ≤ 3 m.
3. `rooms.rs`: a client that claims huge pushes, or pushes from 100 m away, moves the ball no more than an honest one could.
4. The wire's size test, extended. The `tugs` bench stays ignored.

No tests for colors, words, bots' cleverness or menus beyond the existing walk.

## 6. What can go wrong

- **It feels like ice.** The network can be perfect and this still be wrong: a round ball and a flat bumper, so people may chase it
  more than push it. First help: a car whose ball lies within ±0.5 m of its middle holds it there softly (a small sideways force,
  in the contact, so it is predicted like the rest).
- **Points are over too soon**, and it feels as if nothing I do matters. Goals further apart, or first to 5. One number each.
- **A stalemate** of equal cars. The ball slips out by itself after a while. If people hold it for more than 15 s without 5 m of movement,
  let it give a little hop sideways ("THE GREENKEEPER HAS SEEN ENOUGH").
- **Above 130 ms one way** it is playable, not good. That player keeps ramming instead of pushing. Say nothing, it is still fun.
- **Whoever is heavy wins.** The exponent (1.3), then fixed cars as in Downhill.
- **Traffic and ball online** are two guesses on top of each other: a shoved van may jump. That is why it comes last and light.
- **The last bit** of `House.modes` is used up by this. The mode after it needs a wider field.

## 7. Cut first, in this order

1. Traffic. 2. Beach Boulevard and Rough Side. 3. Style points beyond the goal. 4. Caddie's lines, crowd. 5. Dents. 6. Changing sides in the lobby.
7. Bots that ram. **Never:** step 1's numbers, the camera, team colors, the strip.

**Later, if people like it:** Party Night. Both winners would share a place (equal seats share points in `event_over`, `night.rs:247`), but
it needs a match under 150 s (`LONGEST`, `night.rs:25`), so first to 2, and a fifth kind in `plan` (`:61`).
