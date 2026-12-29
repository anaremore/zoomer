# What Zoomer shows, says and sounds like

Read this before you add a page, a message, a line of text or a sound. How the world looks is in [LOOK.md](LOOK.md).

## Everywhere on the glass

- **Text never runs over its edge**, nor breaks inside a word or unit. Try the longest: a name of 16 W, 300 km/h, five digits.
  Too long means smaller letters first, then a shorter name with "...". Never a wider box.
- **Messages never lie on each other.** One place shows one thing at a time, and the next one waits or moves.
- **Nothing is shown that has no use where you are.** No speed at a card table, no combo at x1 outside of Cut Up.
- **No waiting without a reason.** A countdown is for races, golf and matches. One drives right into a meet. Where others wait
  for somebody's choice, a clock decides after 12 to 15 seconds.
- **Buttons are drawn as the real key or button** of the device in use, as the player bound it, and then what it does:
  [Enter] to skip, or [Space] Spin where there is little room. Never a key's name in plain letters. See `prompts.rs`.
- **Whatever looks like a button works** with mouse, keyboard, gamepad and wheel.
- **Colors have one meaning.** Dark violet is paper. Cream is what you read or can choose. Gray violet is a label, or off. Amber
  is what Enter does now, your own value, and earnings. Pink is the ball, trouble, hurry, and feats (the style bar, badges).
  They are at the top of `hud.rs`. Only a speaker's strip may have a color of its own.
- **Kanit italic only**: bold for names, values and buttons, medium for labels and sentences. Sign letters stay in the world.

## Menus

- Build pages from `menu/ui.rs`: `panel`, `row`, `choice`, `button`, `tag`. They are laid out for 1600x900.
- Square corners, and an amber edge on the left of a panel, at the tables and machines of the casino too. Round is
  only for dots, pins, badges, scores on a card, the emote wheel, speech bubbles and drawn keys.
- One item always has the focus, and the page opens on what one most likely wants: Start, Resume, Go again.
- Every end of a round has buttons one can click, with Go again first. The quick keys work as well.
  Where the results follow by themselves, one line says so instead.
- Label left, control right. No arrows where there is only one choice.
- Nothing jumps. A panel has the height of its fullest state, and late news come into room that was kept for them.
- What can't be chosen yet stays in its place, gray, and one line says why.
- What can't be undone asks once more in the same button: "Really leave?" No window opens for it.
- Who sees something, what is sent and what it costs stands on the page where one chooses it.

## On the road

- Score top left, course in the middle at the top, style or the clock of a round top right, speed
  bottom right. The road ahead stays free. Cut Up has no end to show, so its points and multiplier are at the top in
  the middle. Its bar stays at x1, as it shows how far the next step is. In a match its clock is right beside the points,
  as large as what counts, and the last minute and half minute are called out.
- What you just did comes up in the sky: two at most, the newest largest, for 0.8 to 2.6 seconds. The same feat again adds to
  the one that is up. Nothing tells the same news in a second place.
- Text over the world has the dark paper of the panels behind it (`PANEL`). Only words of 44 pixels and more do with a shadow.
- A clock that runs out is amber from 30 s and pink from 10 s, and ticks for the last ten. See `hurry.rs`.
- What somebody says is a tilted strip at the bottom, one voice at a time.
- News about friends waits until there is no road to look at.
- A bad connection, your own or another player's, is one steady strip below the score, without milliseconds. It goes after
  some seconds, also if the connection stays bad, and the line of Party Night makes room for it until then. While all is
  well, nothing about it is on the road. See `connection.rs`.

## Words

- Everyday words, short sentences, American spelling. Contractions are welcome.
- The game says "you", and never "I" or "we". Only people, machines, signs and a button that answers for you do: I'm ready.
- Titles and big words over the road are in capitals. Groups in a panel, buttons, rows, notes and players' names are not.
- Buttons are one to four words, a verb first if there is one, with no full stop: Go again, Save a clip. Never a joke.
- Bad news says what happened, then what to do or what is still safe. No "Oops", no "Sorry", no error code first.
- **Privacy, passwords, points and what is sent are told straight**, without a joke. So are warnings.
- A refusal says why, or what would help: "1,250 points to go. Near misses, cuts and slides pay"
- The game has one exclamation mark at most, for something great, a crash or your moment: BIRDIE!, OOF!, Pick a rule!
  People may have more.
- A line right under a row, or about what a thing costs, has no full stop at its end. Notes about a whole page have one.
- One thing has one name: a lobby is never a room. The button is Go again, and the way out is Main menu.
- Numbers of a thousand and more have a comma. Speeds and distances follow the player's setting.
- Every mode pays style points for driving, even for a bad round. Meets are the one exception: only cards, slots and
  Phil's odd job of the day move points there, and tips for DJ Mulligan.
- **Cheeky, never cruel.** Jokes are about the driving, the ball and the course, never about who somebody is. No real people,
  brands or gangs on anything, no ethnic jokes, no drugs, no shootings.
- Words beside a funny thing stay dry and official: PLEASE DO NOT WAKE HIM.
- Names of businesses are made up and could be real ones, bent once by golf or driving: FLAT LIE TIRES.
- Desmond Hush, the commentator, treats every wreck as a serious tournament. He never shouts. Every other speaker has one
  attitude, in `people/cast.rs`. A spoken line has 64 characters at most.
- A shop item has a plain name and one dry line, without a full stop at the end. It never promises speed.
- A feat says exactly what to do, with the number. The joke is in what it earns.

## Sound and motion

- **Nothing flashes more than 1.5 times a second.** A steady light is better still. The whole picture changes as a slow fade,
  never as a cut to white.
- **What moves only for effect asks `Effects::strength()`**: shake, blur, streaks, sprays, confetti. What informs stays when it is off.
- The white speed lines run outward and fade in 0.4 s, and only from about 150 km/h, on boost too.
- An extra that some won't want has a switch in the settings. One switch turns all voice effects off.
- A big sound pushes the others down (`important` in `audio/shots.rs`). A new one gets its place there: a crash 0.75, the ball in
  the hole 0.55, a blast 0.4, a style stroke 0.15, near misses and clicks nothing.
- The player's own things are in front. Others come from their side and fade with distance.
- If two sounds tell the same thing, only one plays. Sounds of success are notes of the one scale in `shots.rs`.
- A place has two songs of its own, about -15 LUFS. A great moment has a sting of 7 to 8 seconds, once.
- A danger that belongs to a course keeps a fixed beat, the same for everybody. It is announced, and one way past is always safe.
- Speed is a wider view, not more shaking. Things that hang, roll or fall follow real physics.
