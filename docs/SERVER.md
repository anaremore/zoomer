# Running a server

The [releases page](https://github.com/anaremore/zoomer/releases) has the server for Windows, Mac and Linux, with a read-me.
Or build it:

    cargo run -p server             # a server on port 8080

- `crates/server`: rooms, in memory only, and leaderboards in a file if you want them (see below). `PORT` sets the port (8080).
  `TRUST_PROXY=1` takes player addresses from `X-Forwarded-For`; set it only when
  the server can't be reached except through its proxy. The proxy then has to limit how many connections
  one address may open, and it may write down the addresses of players in a log of its own, which the server never does. Players connect to
  `/play`, and `/health` is the health check.
- The game offers `zoomer.naremore.com` (`HOME` in `crates/client/src/net.rs`). For yours, players choose "Another server" the first time, or change it later under Settings > Player. The name is enough, such as `golf.example.com`: the game adds `wss://` and `/play`. For a server on your own PC type `localhost`, and in your network `192.168.1.5`, which mean port 8080 without encryption.
- `docker build -t zoomer-server .` builds only the server.
- `/play` is the game, `/lobbies` the live list of lobbies, `/boards` the leaderboards, and
  `/health` the health check.
  Behind Cloudflare, the last address in `X-Forwarded-For` is Cloudflare's own, and then
  (only then) `CF-Connecting-IP` says who the player is.

## Settings

Without any setting a server is public, everyone can open lobbies, and up to 1000 people
can play. To change that, set `ZOOMER_CONFIG` to JSON like this, or to the path of a file
with it. Everything can be left out:

    {
      "name": "Coast club",
      "welcome": "Races every Tuesday at eight",
      "max_players": 40,
      "modes": ["race"],
      "lobbies": [
        {"name": "Coast race", "course": "Coast Bends", "mode": "race", "count": 3},
        {"name": "Club night", "course": "Long Drive", "traffic": "heavy", "password": "change me"}
      ]
    }

| Key | Without it | What it does |
| --- | --- | --- |
| `reports_password` | none | For the owner's page with what players report about each other, see below. 12 to 32 characters. It can also be the variable `ZOOMER_REPORTS_PASSWORD` by itself, so that you can hide it and still read the rest. Without it, or without `ZOOMER_BOARDS`, nobody can report anybody. |
| `utc_offset` | 0 | How many hours your clock is ahead of UTC, from -12 to 14, such as `-6` or `5.5`. Only for the days and times on the owner's page and in what a banned or muted player reads. |
| `discord_webhook` | none | Where to write a note when something needs you, see below. Also `ZOOMER_DISCORD_WEBHOOK`, which goes first. Empty means none. |
| `only_from` | everybody | Who may connect, such as `["cloudflare"]`, `["203.0.113.7"]` or `["203.0.113.0/24", "2001:db8::/32"]`. All others get no answer. With `TRUST_PROXY=1` it is about whoever connects to your proxy. With `"cloudflare"` nobody gets past Cloudflare to the server, but the proxy itself still answers: only a firewall hides that. |
| `address` | none | How players reach this server, such as `zoomer.example`. Needed for friends and for the leaderboards of matches. |
| `strike` | none | Numbers of records to take off the leaderboards, such as `[17, 42]`, at the next start. |
| `name` | none | Shown above the list of lobbies and in every lobby. Up to 24 characters. |
| `welcome` | none | A line below the name. Up to 100 characters. |
| `password` | none | For the whole server. Without it nobody sees more than the name, and the number of lobbies and players in `/health`. 1 to 32 characters. |
| `listed` | `true` | Public or private: whether others may be told about this server. There is no such list yet, so for now it only shows in `/health`. |
| `max_players` | 1000 | People in lobbies at once, 2 to 10000. The next one is told that the server is full. |
| `players_per_lobby` | 6 | 2 to 6. A lobby of your own can have its own number. Only Race and Downhill have room for more than four. |
| `max_per_address` | 16 | Connections from one address, 3 to 10000. A player uses one, one more for voice, and one while looking for a lobby. Raise it for a LAN party. Friends don't count here: they have up to 8 from one address of their own. |
| `players_may_create` | `true` | Whether players can open lobbies. |
| `max_player_lobbies` | 200 | How many of those there can be, 0 to 5000. |
| `player_passwords` | `true` | Whether those can have a password. |
| `courses`, `modes`, `traffic`, `damage`, `weather`, `contact`, `hit_balls`, `putt_cars` | all | Lists of what can be played in those: `["Coast Bends"]`, `["golf", "race", "cut up", "getaway", "party night", "downhill", "car meet"]`, `["light", "medium", "heavy", "none"]`, `["off", "normal", "brutal"]`, `["clear", "rain", "surprise me"]`, `["off", "on"]`, `["off", "on"]`, `["golf carts", "any car"]`. |
| `voice`, `chat` | `true` | `false` turns it off everywhere, ready-made phrases included. |
| `idle_minutes` | 30 | A player's lobby where nobody does anything closes after this, 1 to 1440. At a meet, whoever does nothing for this long is let go. |
| `reconnect_seconds` | 15 | How long a lost player can come back, 5 to 120. |
| `match_minutes` | 10 | The longest match, 2 to 60. |
| `results_seconds` | none | Does nothing any more, since everybody leaves the results when they like. It is still allowed, 5 to 600, so that an older file keeps working. |
| `lobbies` | none | Lobbies that are always there, up to 100. |
| `max_bots` | 8 | Computer opponents on the whole server, 0 to 1000. 0 means none anywhere. |
| `player_bots` | `true` | Whether players can have some in their own lobbies. |

- Of a lobby only `name` and `course` are needed. `mode` is golf (if left out), race, cut up, getaway, party night, downhill or
  car meet,
  `traffic` light, medium (if left out), heavy or none, `damage` off, normal (if left out) or
  brutal, `weather` clear (if left out), rain or surprise me, `contact` off or on (whether the
  cars of players push each other; if left out on for Putt Palace and off elsewhere), `hit_balls`
  off or on (if left out: whether they can hit each other's balls in golf), `aiming_line` off or on
  (if left out: on; whether golf shows where the ball would go; players can still turn it off for themselves), and `voice` natural (the same as everyone), all talk, nearby or off
  (who hears whom during a match). `password` and `players_per_lobby` work as above, and
  `count` makes several, with a number after the name. The lists of courses, modes,
  traffic, damage, weather, contact, balls and carts are only for the players' lobbies.
- The mode `cut up` is the endless highway. It needs no `course`, and has traffic, weather and
  damage of its own, whatever else is asked for. A match always takes 5 minutes there, so
  `match_minutes` doesn't matter.
- The mode `getaway` has a round of about two minutes for everybody in the lobby, computer opponents too. It is played on
  Long Drive, Coast Bends, Rough Side, Midnight Spiral or Beach Boulevard, always with contact and normal damage, and `match_minutes` doesn't matter there.
- The mode `party night` is five short events in a row out of whatever `courses` and `modes` allow, without Getaway and with
  a silly rule for each after the first. It needs no `course` either, and `traffic`, `damage` and the
  like are those of all five. It takes 10 to 15 minutes, and no event longer than `match_minutes`.
- The mode `downhill` is four rounds down a hill without engines, in cars that the server draws. It needs no `course` and is
  a race there. Contact is always on, damage off, and it takes 8 to 12 minutes, whatever `match_minutes` says.
- The mode `car meet` is a parking lot to hang out in. Its `course` is `Fairway Mall`, where everybody hears the
  songs that they ask the DJ for or tip him for, unless it says `The Lucky Lie`, which has blackjack, poker and slots for style points, dealt by the server. A meet has no traffic
  and no damage, and `match_minutes` doesn't matter there. It begins with one person, whoever comes later joins at once, and it is over when nobody is left. Whoever neither
  moves, talks nor plays anything there for `idle_minutes` is let go.
- The course `Putt Palace` is nine holes of mini golf. It is always golf without traffic, whatever
  else is asked for, and everybody drives a golf cart unless `putt_cars` is `any car`. A hole ends
  after ten strokes or when its time is up, so `match_minutes` doesn't matter there.
- The course `Divot Downs` is a dirt oval: three laps without traffic, in any car. With `"route": "Short Game"` every lap goes over the jumps
  in its middle. It is only for races, so a lobby there needs `"mode": "race"`. Party Night leaves it out.
- The course `Bunker Hill` is a motocross track: two laps without traffic, and everybody rides the dirt bike. It is only for
  races, so a lobby there needs `"mode": "race"`. Party Night leaves it out.
- These lobbies have no host. A match starts 5 seconds after everyone in the lobby is
  ready, if there are at least two. After a match everybody looks at the results for as long
  as they like, and is ready again from there or from the lobby. Whoever does nothing for 3
  minutes between matches is let go. They never close, and start fresh when everyone has left.
- `"bots": 2` puts computer opponents into a lobby, 0 to 3 of them, and `skill` says how good
  they are: easy, normal (if left out) or hard.
- Passwords are never logged or sent to anybody, and after 10 wrong ones an address can
  only try one a minute. The game remembers the server's password until it is closed.
- With a mistake in it the server doesn't start, and says what to fix.

## Lobbies of players

- The host picks what is played, starts the match, or counts down from ten once most of the people are
  ready. Others can suggest something. All of it is checked here: what isn't allowed on this
  server, or comes from somebody else than the host, is not done.
- The host can remove a player. They can't come back into that lobby for 30 minutes, by their key and by
  their network address. If somebody else in the lobby has the same address and the player has a key, only
  the key counts. If a second one from that address has to be removed within that time, the address counts from
  then on. An invitation from the host lets them in again.
- Nothing of this is saved, or logged with names. It is gone with the lobby.

## Updates

A server from the releases page keeps itself up to date. `ZOOMER_UPDATE=off` in its environment turns that off.

- It looks for a newer release every 6 to 12 hours, gets it, and waits until nobody has been in a lobby for a
  minute. Bots don't count. Then it restarts, which takes some seconds.
- It only takes releases that the owner of Zoomer signed on their own PC. What GitHub says is not enough.
- The new version is tried first, with your settings and a copy of the leaderboards kept aside, where only this computer can
  reach it. If it isn't well, the old one goes on, and that version is never tried again. The log says why.
- The copy needs as much free space on the disk as the leaderboards have. Without that the old version goes on, and it is
  tried again a day later.
- Settings, leaderboards, letters to friends and the server's key stay as they are.
- It works however you start it. On Linux and Mac the new version takes over the same process. On Windows
  the old one stays as a second process that only waits for the new one, and ends with it.
- The user it runs as has to be allowed to write to the folder of the program. If not, the log only says that a
  newer version is out. The same goes for a server that was built from the source, and for one in a
  container: make a new image for those.
- Next to the program there is a folder `zoomer-server-update`. It may be deleted while the server is stopped.
- On Linux a new file has none of the rights given by `setcap`. For a port below 1024 use a proxy, or
  `AmbientCapabilities` in systemd.

## Bots

A lobby with bots is never empty: whoever comes alone can start right away. For example:

    {
      "lobbies": [
        {"name": "Sunday drive", "course": "Long Drive", "mode": "race", "traffic": "light", "bots": 2, "skill": "easy"},
        {"name": "Coast sprint", "course": "Coast Bends", "mode": "race", "bots": 2},
        {"name": "Spiral masters", "course": "Midnight Spiral", "mode": "race", "bots": 3, "skill": "hard"},
        {"name": "Nineteenth hole", "course": "Long Drive", "traffic": "light", "bots": 2, "skill": "easy"}
      ]
    }

- They come with the first person and go with the last. Without people none drive, and that
  costs nothing. They are always ready, but never start a match among themselves.
- People come first. Everyone who joins gets a seat as long as fewer than `players_per_lobby`
  people are there. If bots have filled the lobby, one of them leaves, in the middle of a
  match if need be. With one bot less than there is room for, that is rare.
- A bot that finishes first doesn't start the last minute for the others. Once all people
  are done, bots have 20 seconds left, and 30 in golf.
- They play by the same rules as people, on the same road and with the same checks. `skill`
  is how late they react, how fast they dare to go and how often they don't pay attention.
- They are marked as bots everywhere. They are on no leaderboard and win no cars. A match of
  one person against bots only doesn't count for the leaderboards of matches.
- All of them share one thread that steps back behind the matches (`server/src/bots`). If it
  gets too busy, they think less often. Lobbies of players get half of `max_bots`, so that
  there are always some left for your own. `/health` says how many there are.
- On a desktop core one bot costs about 0.4% in a race and 0.8% in golf, in heavy traffic
  0.9% and 1.5%.

Computer drivers never get on the leaderboards.

## The owner's page

![The owner's page with two reported players, who plays what, and what was done](pictures/owner-page.png)

With `reports_password` in the settings, or `ZOOMER_REPORTS_PASSWORD`, and `ZOOMER_BOARDS` set, the server has a page for
whoever runs it, and players can report somebody in their lobby: hate, insults, threats, cheating or spoiling the game.
Whoever it is about isn't told.

<img src="pictures/owner-page.png" width="100%" alt="The page on a computer: how many play, two reported players with their chat, the lobbies by mode, and whom the owner banned or muted">

- Open `https://zoomer.example/admin` in a browser. Any user name will do, and the password is that one.
  Only do that over `https://`, or on the computer itself. After a few wrong guesses an address has to wait.
  `/reports`, where it was before, leads there.
- The page has no scripts and asks nothing of any other server. Every button only works from a page of this start of
  the server, so after a restart load the page anew.
- On top it says how many play right now, and what needs you. Below: who plays what, with the lobbies of each mode,
  whether the game clock is on time, how much memory is used (on Linux), whether the leaderboards can be written,
  and for each of the last 28 days how many were on at once at most, how often somebody came into a lobby, how
  often the server was full, and how many matches of each mode began. Only numbers, never who.
  The days are those of your clock if `utc_offset` is set. They are written to the file every few minutes and when the server stops.

**Reports** are grouped by whom they are about.

- Each has the time, the lobby, the course and mode, both names and friend codes, the reason and the last 10 lines of the chat.
  The chat is what the server saw, not what somebody claims. The lines of whoever it is
  about have a yellow edge, as two names can look the same. Voice is never recorded, so nothing of it is there.
- They are in `reports.json` next to the leaderboards, for 90 days and 1000 at most, also if you take the password away again. An address can make 10 in a day.
- Nothing happens by itself. **Ban** keeps the player out of all lobbies here for a day, a week, 30 days or for good, and puts
  them out of the one they are in. They read why and until when, such as "Banned for insults until Jan 4".
  A game older than 0.5.2 only reads that it is banned.
- **Mute** takes chat and voice from them for a day, a week or 30 days, never for good. They go on playing and hear the others.
  They are told once in each lobby why and until when. It starts at once, also for somebody who is playing.
- **Dismiss** takes the reports about somebody off the list. They stay on the page of that player until their 90 days are over.
- Bans and mutes go by the friend code. Whoever deletes `identity.key` gets a new one, and loses their friends and their
  places on the leaderboards with it. Without a friend code nobody can be banned or muted, but the game shows it to the server in every lobby.
  A changed game could keep it to itself.
- Whom you banned or muted is on the right, where you can also end it.

**Lobbies and messages**

- **Close** ends a lobby after asking once more. Everybody in it is back at the list of lobbies. Lobbies from the settings can't be closed.
- **Message to everybody** shows one line of up to 120 characters in the chat of every lobby, from "Server", after asking once more.
  One every 30 seconds. Nobody can play under the name "Server".

**Records** at `/admin/records` shows any board as players see it. **Take down** removes one record after asking once more,
and the next best of that player counts again. A report of cheating links there.

**Players** at `/admin/players` finds one player by friend code, and so does a click on a name in a report.
The page has the reports about them of the last 90 days, their bans and mutes, those that are over for 90 days more, and their records.
Nothing else is kept about anybody: not when they played, not from which address, not with whom.

**What was done** lists what you did here: the day, what, and about whom. 90 days and 200 entries at most.

### A note on Discord

With `discord_webhook` in the settings, or `ZOOMER_DISCORD_WEBHOOK`, the server writes into a channel of yours when
something needs you: "1 new report", "The server is full", "Leaderboards can't be written". Only that. Never a name, a line of chat or an address,
and it can't ping anybody. One note a minute at most. If Discord can't be reached the note is dropped, and nobody playing notices.

- In Discord: the settings of a channel, Integrations, Webhooks, New Webhook, Copy Webhook URL.
- Whoever has the address can write into that channel, so keep it like a password: the variable is the better place.
  The server never prints it and never shows it on a page.
- Only an address that begins with `https://discord.com/api/webhooks/` is taken. With any other the server says so at the start,
  without the address, and runs without notes.

## Leaderboards

They are off until `ZOOMER_BOARDS` is the path of a file in a folder that lasts. The server
makes the file, and next to it `identity.key`, the server's own key, which signs the traffic of the
week. Both have to survive updates. One server at a time may use them.

1. Make a volume. 1 GB is enough for good: the file never grows beyond 768 MB, and SQLite
   needs a little room next to it while it writes.
2. Mount it at `/zoomer-data` in the container. The server runs as user and group 65532, who must be able to
   write there. A new Docker volume does that by itself. For a folder of the host:
   `chown 65532:65532 FOLDER`. On Kubernetes: `fsGroup: 65532`.
3. Set `ZOOMER_BOARDS=/zoomer-data/boards.db`.
4. Set `"address"` in `ZOOMER_CONFIG` to what players connect to, without `/play`. They sign it when they
   come in, so that no server in between can pose as them. Without it, or if it differs from
   what is in the game's settings, matches go on as always but get on no board. Rounds played
   alone don't need it.
5. Start it. The log says `leaderboards in /zoomer-data/boards.db`, and `/health` says `boards on`. If the
   file can't be used it says `boards broken`, the log says why, and matches go on without.

With Docker:

    docker volume create zoomer-boards
    docker run -d --name zoomer -p 8080:8080 -v zoomer-boards:/zoomer-data \
      -e ZOOMER_BOARDS=/zoomer-data/boards.db -e ZOOMER_CONFIG='{"address": "zoomer.example"}' zoomer-server

A backup, also while the server is running. The folder must be new, and it holds the server's
key, so keep it as safe as a password:

    docker exec zoomer /zoomer-server --boards /zoomer-data/boards.db backup /zoomer-data/backup-1
    docker cp zoomer:/zoomer-data/backup-1 .

Don't copy `boards.db` itself while the server runs: it may be in the middle of writing. The
image has no shell, so remove old backups from the volume with another one:
`docker run --rm -v zoomer-boards:/zoomer-data alpine rm -r /zoomer-data/backup-1`.

To go back to a backup, stop the server, and put both files of the backup in the place of the ones in the
volume. Remove `boards.db-journal` if there is one, as it belongs to the old file:

    docker stop zoomer
    docker run --rm -v zoomer-boards:/zoomer-data -v "$PWD/backup-1:/from:ro" alpine sh -c \
      'rm -f /zoomer-data/boards.db-journal && cp /from/* /zoomer-data/ && chown 65532:65532 /zoomer-data/*'
    docker start zoomer

A backup has the names of everybody on the boards at the time, also of those who have taken themselves off
since. Delete backups you no longer need.

The server never replaces a damaged file, since it might be the only copy. Move it away to begin anew,
or go back to a backup.

To look after the records, also while the server is running:

    zoomer-server --boards FILE list                  # the top 10 of every board, with numbers, cars and motorcycles apart
    zoomer-server --boards FILE strike NUMBER         # takes one record away
    zoomer-server --boards FILE strike-player NUMBER  # everything by that player, now and later

What counts, and why it can't be forged, is in PROMPT.md under leaderboards.
`cargo run --release -p server --example boards -- PORT play` hands in rounds to a server on your own PC,
and `flood 20` in place of `play` measures a match while others hand in all they can.

## Friends

Friends need `"address"` in `ZOOMER_CONFIG`, for the same reason as the leaderboards
of matches. `/health` says `friends on` or `friends off`. With `ZOOMER_BOARDS` a question
waits up to 30 days for somebody who isn't there. Without it both have to be there at some time. The
server keeps no lists of friends. Keeping blocked players out of a lobby needs `"address"` too, as without it the
server doesn't know who anybody is.

## How it stays in sync

A match is a seed, a mode, a road and a start time on the
server's clock. Every client counts 1/240 s steps from that start, and undisturbed
traffic is integer math on the step number, so it matches to the last bit on every
platform and is never sent.

- Your car, your ball and your collisions run on your machine and never wait.
- Other cars are drawn where they are now: the last of 60 updates a second is played
  forward to the present (`Car::ahead`), and wrong guesses are blended away.
- The server runs the traffic that was hit or had to brake (`server/src/traffic.rs`).
  Clients report what they ran into, and hear only what they could not have guessed.
- Anyone can hit any ball that has left its tee. The first hit to reach the server
  counts, and costs the ball's owner nothing.
- Every vehicle has a number, the players' own cars too (after the traffic), and a player
  drives one of those numbers or walks. A car with nobody in it is one more disturbed
  vehicle on the server. Opening a door is a request: the first to reach the server keeps
  the car, and everyone hears the same. Walking itself never waits (`sim/src/foot.rs`).
- A driver's look is a few bytes that only the game understands. It goes out on joining
  and after a change of clothes, along with the rest of the room. Colors that somebody mixed are apart from those bytes
  (`Dyes` in `protocol/src/dye.rs`), and the server looks at them: one that nobody may have, such as the red of tail
  lights, becomes the nearest that is allowed before anybody sees it. How the car stands (`Tune`) goes with it, as small
  numbers that the server brings back into their range. It lets nobody be lifted in a car that can't. One of them is the kind of tires. The server holds on to what each
  player had when the light turned green, shows that to everybody until the round is over, and keeps no result for the
  leaderboards that was driven on other than street tires.
- How good a connection is, for the icon in the lobby, is measured by the server alone: the game sends the time in every
  pong straight back (`Echo`), and the server looks at its own clock. Everybody hears of it only when a step changes.
  Nothing else goes by it. Contact between cars has a measure of its own (`server/src/contact.rs`).
- Nothing queues. Every message holds the latest of each thing, and something newer
  replaces what has not been sent yet (`Play` and `News` in the protocol).
