# Before it is done

Each line is a yes or a no. Commands are explained in [BUILDING.md](BUILDING.md).

## Everything

- [ ] Drawings were shown before something big was built, and pictures as soon as there were some.
- [ ] It keeps to [LOOK.md](LOOK.md) and [SCREEN.md](SCREEN.md). A new place had two passes on its look.
- [ ] The same views before and after with `--postcards`: by day, at night, in rain, from behind the car, up close, and at
      300 pixels. It is clearly better, or it is left out.
- [ ] The same drive before and after with `--along --steady --race`. No new hitches. What costs more than about 5% of a frame is
      off in the lighter picture (`Settings::lighter`). The goal is 144 fps at 1440p on a mid-range gaming PC and 60 fps at
      1080p on a laptop without a graphics card of its own.
- [ ] What moves is drawn in the set `clips::Cast`, what lies over it in `clips::Told`. A clip with F10 shows it.
- [ ] `python scripts/check.py` has nothing to complain about, and with `all` before a merge. You looked at each picture that changed.
- [ ] `cargo test --workspace` passes (`check.py all` runs it), and `cargo test -p zoomer flicker -- --ignored` after changes to how things look.
- [ ] `--menu-shots` has 0 failures for every page that changed, also with `--size 1280x720`.
- [ ] Rules or a course changed: `RULES` or `BIKE_RULES` is raised and the proof blessed. Those or messages changed: `VERSION` is raised, and
      game and server go out together. It was played with several people, or at least several bots over the net.
- [ ] A new test guards something silent and costly. Not looks, wording, sound or tuning.
- [ ] PLAYING, BUILDING, SERVER, README, `PROMPT.md` and `music/README.md` still tell the truth. PRIVACY too if anything new is sent.

## A course

Where to begin is in [BUILDING.md](BUILDING.md#a-new-course).

- [ ] It has one memorable thing that no other course has, and it was fun as a gray test first.
- [ ] In gray, at 300 pixels, one can tell it from the others. It is 3,000 m, a drive of 1 to 2.5 minutes. The bot needs more
      than par in about half of its rounds.
- [ ] Beside every danger there is a safe lane. It is announced about 130 m ahead, by sight and sound, and runs on one clock.
- [ ] The bots know its dangers. `--example bots` and `--example balance` were run.
- [ ] No ball is lost, nobody comes back inside a danger, and a server test shows that honest bots don't look like cheats.
- [ ] No 100 m of it cost more than the dearest 100 m of the finished courses on the same PC.
- [ ] It has a start, a finish for hole and line, a crowd, two songs, a card, a golf and a race event, a film for its setup page and
      a README picture. Its handmade shapes are in the list of `flicker.rs`. Until then it is not in `Road::ALL`.

## A place to meet

- [ ] There is one thing to do that no other place has, also alone. Nobody takes damage there.
- [ ] Most of the lot is flat and empty, with the star at the far end.
- [ ] The tests in `meet.rs` run over it: nobody gets stuck, lost or through a wall.
- [ ] Pictures from the door, from 5 m and from every kind of seat. What is to be read there can be read at 1280x720.
- [ ] Card, setup page, two songs, a section in PLAYING. Games are for style points only, and the server deals and pays.

## A mode

- [ ] It works alone and in a lobby, with bots in the empty seats. Who comes late can watch.
- [ ] One line says the rule before the start, and whether the round counts for a leaderboard.
- [ ] A server test plays a whole match with bots, ends in time and accuses nobody. Fairness is measured with bots.
- [ ] It pays style points, also for a bad round. Only a meet pays none for driving. One press starts the next one.

## A car

- [ ] Within 8% of the average bot in golf and race. It has one odd trait, no real make, and was tried with wheel, gamepad and keys.
- [ ] Cockpit, doors, mirror, plate, engine, horn, repairs, and places for all that the shop sells. A bike also has its tricks.
- [ ] Pictures with `--showroom`, `--doors`, `--repairs` and `--emotes`, whole and wrecked.
- [ ] A course doesn't need a legendary one. If there is one, it belongs to one course, has a driver with
      lines of his own and one signature move, and is won, not sold.

## Something for the shop

- [ ] Looks and sound only. It hides neither the road nor the ball, and fits every car.
- [ ] It is the last entry of its shelf, and costs about what its neighbors cost. What moves costs more than what stands still.
- [ ] Pictures with `--showroom --wear`, and with `--reel` if it moves.
