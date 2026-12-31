# Your privacy

There is no account, no e-mail address, no tracking, no advertising, and no report that is sent when something crashes.
This page is about the game and the server program in this repository. Somebody who runs a server of their own
could change theirs, so play on servers of people you trust. The game offers one server,
`zoomer.naremore.com`, where anybody may play. It belongs to the maker of the game, and the game sends nothing there until
you choose it under Multiplayer. You can choose any other instead. Whoever
runs one is responsible for what is on it, so ask them if you want something deleted that the game can't take down itself.

**For parents:** the game never asks for age, address or a real name. On a server, though, players can write and talk to
each other, and nobody reads along. Voice chat is off until it is turned on, and everybody can be muted or blocked, and
reported if the server takes reports.
Until a server is chosen there is nobody to meet.

## What the game sends

| To | What | When |
| --- | --- | --- |
| GitHub | A question for the newest version. It has nothing in it about you, though GitHub sees your IP address as any website does. | Soon after the start and every 6 hours, never during a round. Settings, Player, "Look for newer versions" turns it off. |
| The server you chose | Your name, car and how it is tuned, looks with the colors you mixed, and plate, where you drive and which way your view is turned, results, your bets in the casino, chat, and your voice if you turned it on | While you play with others |
| The same server | Rounds you play alone, signed by your game, with your name | When such a round starts or ends. Settings, Player, "You on the leaderboards" hides your name or keeps you off them. |
| The same server | A question for this week's traffic and for the best results on a course, with your player ID so that it finds your row | When you open the leaderboards |
| The same server | Whom you report, and why | When you choose "Report" and a reason |
| The same server | The friend codes of your friends, and where you are | While the game runs, if you have friends in the list. "Appear offline" hides where you are. |

Until you choose a server the game only ever talks to GitHub. The name starts as "Player". The game never takes the
name of your computer or of your account on it.

## What others see

- **In your lobby:** your name, looks and results. Your friend code stays the same, so people you played with can
  recognize you under another name. At a casino table they see what you bet and win. They also see in three steps
  how good your connection to the server is, and the delay in milliseconds if it is poor.
- **Everybody on the server:** the list of lobbies, with their names. Yours is called after you unless you type
  something else.
- **Friends:** whether you are playing, and in which lobby. They don't see who your other friends are.
- **On the leaderboards:** your name, a short number that is yours, your car and result, and for the best rounds the
  round itself to watch.
- **Nobody who plays** sees your IP address: all goes through the server, voices too. Whoever runs a server can see it, as with
  any website. So the game asks first if somebody's invitation leads to another server than yours.
- Whoever you report isn't told, and neither is anybody else in the lobby.
- Whether you appear offline, blocked somebody, or are just away looks the same to them.

## Voice

It is off until you turn it on. Then you hold a button to talk, unless you choose "Just speak". While others hear you, a
mark in the corner says so. The microphone is only open while somebody else is in your lobby, or on the settings page for voice.
It is closed while another program is in front, also with "Just speak".
Everybody in the lobby hears you, and in a match those the host chose: everyone, those nearby or nobody.
While you listen, your own computer works out from the sound how the mouths of the others move. It keeps nothing of it, sends
it nowhere, and knows no words. With voice effects off it doesn't do that.
In Getaway all of the police hear the robber, and each other, also with "Nearby only". The mark says how many hear you. Neither the
game nor the server records anything.

## What a server keeps

| What | For how long |
| --- | --- |
| Rounds on the boards, with your name, time and the round to watch | About 8 weeks, and your bests for as long as they rank. "Not at all" takes them down at once and deletes them after a week. |
| That you want to be left off the boards | Up to a year |
| Friend requests and answers, with your name | Until the other game picks them up, 30 days at most |
| Chat | The last 20 lines, in memory only, until the lobby ends |
| Reports, if the server takes any: both names and friend codes, the lobby, its course and mode, the reason and the last 10 lines of its chat | 90 days, and the last 1000 at most. Only whoever runs the server can read them. |
| How many people played on a day, and how many matches of each mode began | 28 days. Only numbers, not who |
| Whom the server's owner banned or muted: name, friend code and reason | Until it is over or the owner ends it, and 90 days after that |
| What the server's owner did: the day, what, and the name it was about | 90 days, and the last 200 at most |
| Bets and hands in the casino | In memory only, until the lobby ends |
| Wins of the evening | In memory only, until the lobby ends |
| Whom you blocked | In memory only, while you are in a lobby, and not as a list of names or codes. The server can only tell whether somebody it meets there is one of them |
| Voice, positions, IP addresses, how quick your connection is | In memory only, while they are needed |

A proxy in front of a server may have a log with IP addresses, and the server's owner may have backups.

A server can tell its owner on Discord that something needs them: "1 new report" or "The server is full". Only such counts go there,
never a name, a line of chat or an address. Whoever is muted by the owner is told once in each lobby, and nobody else is.

## What stays on your computer

- `identity.key`, which proves that you are you. It is made on your computer and never sent.
- `settings.toml` and `earned.txt`, a copy of what you earned in case the first one is damaged.
- `zoomer.log`, about the last start. Look through it before you send it to anybody: it can have names of folders and
  devices in it.
- Pictures you take with F12, in the folder `Zoomer` among your pictures. They show whatever was on the screen.
- Clips you save with F10, in the same folder. The game has the last seconds and the best ones of the round in memory
  only, and writes nothing until you ask. A clip has the sound of the game, but never a voice, the chat, a name or what
  is on a plate. The cars of others who were there can be seen. The file says nothing about you or your computer, and
  it is sent to nobody unless you do it.

## Encryption

Connections to public servers are encrypted, with a certificate that is checked. At home they are not. If you type an
address that begins with `ws://`, the game warns you that others on the way could read and change everything.

Newer versions are only installed if they were signed with a key that isn't on GitHub.
