use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use identity::{
    Identity, Purpose,
    friends::{Letter, greeting, tie},
};
use protocol::{At, Enter, Greeting, Hello, Look, NoWay, Password, Refusal, Spot, Tie, Token, Way, Who, Wish, Word, decode_porch, decode_word, encode_wish};
use tokio::{net::TcpStream, sync::mpsc::channel, time::timeout};
use tokio_tungstenite::{WebSocketStream, tungstenite::Message};

use super::{Kept, hub::Hub, letters::MOST};
use crate::boards::tests::{Folder, Table};

const HERE: &str = "zoomer.example:443";
type Socket = WebSocketStream<TcpStream>;

/// Somebody who has come through the door.
struct Guest(Socket);

impl Guest {
    async fn knock(table: &Table) -> (Self, [u8; 32]) {
        let mut socket = table.socket("friends").await;
        let Some(Ok(Message::Binary(porch))) = socket.next().await else { panic!("no greeting") };
        let porch = decode_porch(&porch).unwrap();
        assert!(porch.open);
        (Self(socket), porch.challenge)
    }

    async fn meet(table: &Table, player: &Identity, ties: &[Tie]) -> Self {
        let (mut guest, challenge) = Self::knock(table).await;
        let proof = player.sign(Purpose::Meet, &greeting(&challenge, HERE)).unwrap();
        assert_eq!(guest.ask(Wish::Meet(proof)).await, Some(Word::Met(true)));
        guest.say(Wish::Ties { name: "Robin".into(), hidden: false, ties: ties.to_vec() }).await;
        guest
    }

    async fn say(&mut self, wish: Wish) {
        let _ = self.0.send(Message::Binary(encode_wish(&wish).into())).await;
    }

    async fn hear(&mut self) -> Option<Word> {
        match timeout(Duration::from_secs(20), self.0.next()).await.expect("an answer") {
            Some(Ok(Message::Binary(bytes))) => Some(decode_word(&bytes).unwrap()),
            _ => None,
        }
    }

    async fn ask(&mut self, wish: Wish) -> Option<Word> {
        self.say(wish).await;
        self.hear().await
    }

    /// Skips everything until this returns something.
    async fn until<T>(&mut self, find: impl Fn(Word) -> Option<T>) -> T {
        loop {
            if let Some(found) = find(self.hear().await.expect("still open")) {
                return found;
            }
        }
    }
}

async fn enter(table: &Table, name: &str, enter: Enter) -> Result<(Socket, String, Token, protocol::Room), Refusal> {
    let mut socket = table.socket("play").await;
    let hello = Hello { name: name.into(), car: 0, look: Look::default(), password: Password::default(), enter };
    socket.send(Message::Binary(protocol::encode_hello(&hello).into())).await.unwrap();
    let Some(Ok(Message::Binary(greeting))) = socket.next().await else { panic!() };
    match protocol::decode_greeting(&greeting).unwrap() {
        Greeting::Welcome { token, room, .. } => Ok((socket, room.code.clone(), token, room)),
        Greeting::Refused(why) => Err(why),
    }
}

fn letter(from: &Identity, to: Who, number: u8, at: u64) -> Vec<u8> {
    let letter = Letter { to: identity::friends::Code(to), number: [number; 16], yes: false, at, name: "Robin".into() };
    letter.sign(from).unwrap()
}

fn who(player: &Identity) -> Who {
    player.id().code().0
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_gets_in_as_somebody_else() {
    let folder = Folder::new("meet");
    let table = Table::open(&folder).await;
    let robin = Identity::new().unwrap();
    let old = Guest::knock(&table).await.1;
    for (purpose, challenge, address) in
        [(Purpose::Enter, None, HERE), (Purpose::Meet, Some(old), HERE), (Purpose::Meet, None, "evil.example:443")]
    {
        let (mut guest, fresh) = Guest::knock(&table).await;
        let proof = robin.sign(purpose, &greeting(&challenge.unwrap_or(fresh), address)).unwrap();
        assert_eq!(guest.ask(Wish::Meet(proof)).await, Some(Word::Met(false)));
        assert_eq!(guest.hear().await, None, "there is no second try");
    }
    // Not even a look around before that.
    let (mut guest, _) = Guest::knock(&table).await;
    assert_eq!(guest.ask(Wish::Ties { name: "Robin".into(), hidden: true, ties: vec![[1; 16]] }).await, None);
    table.close().await;
}

/// So that they never show up in a lobby. Everybody else gets in as always.
#[tokio::test(flavor = "multi_thread")]
async fn whoever_is_banned_hears_of_it_before_they_go_anywhere() {
    use crate::reports::{Effect, Order, Reports};
    let (folder, password) = (Folder::new("banned"), Password("a long password".into()));
    let [robin, sam] = [(); 2].map(|()| Identity::new().unwrap());
    {
        let reports = Reports::open(&folder.file(), password.clone(), 0, None).unwrap();
        assert!(matches!(reports.follow(&Order::Ban { who: who(&robin), days: 0, why: None }), Effect::Out(..)));
        // The clerk writes it in the background.
        let written = folder.file().with_file_name("reports.json");
        assert!((0..500).any(|_| std::fs::read(&written).is_ok_and(|b| !b.is_empty()) || { std::thread::sleep(Duration::from_millis(10)); false }));
    }
    let table = Table::with(&folder, crate::Config { reports: password, ..Default::default() }).await;
    let mut guest = Guest::meet(&table, &robin, &[]).await;
    assert!(matches!(guest.hear().await, Some(Word::Banned(Refusal::BannedFor { month: 0, day: 0, .. }))));
    assert_eq!(guest.hear().await, None);
    let mut guest = Guest::meet(&table, &sam, &[]).await;
    assert_eq!(guest.ask(Wish::Invite([0; 16])).await, Some(Word::Asked { tie: [0; 16], sent: false }));
    table.close().await;
}

/// What one player hears of another who does this, that and the other thing.
#[test]
fn a_friend_who_hides_or_blocks_looks_exactly_like_one_who_is_away() {
    let now = Instant::now();
    let (me, friend, shared) = ([1; 16], [2; 16], [7; 16]);
    let story = |here: bool, hidden: bool, ties: Vec<Tie>| {
        let mut hub = Hub::new(now);
        let (out, mut heard) = channel(100);
        hub.arrive(me, out, now);
        hub.ties(me, "Me".into(), false, vec![shared]);
        // They were here before, as a friend.
        let (theirs, _kept) = channel(100);
        let visit = hub.arrive(friend, theirs, now);
        hub.ties(friend, "Friend".into(), false, vec![shared]);
        if here {
            hub.ties(friend, "Friend".into(), hidden, ties);
        } else {
            hub.leave(friend, visit);
        }
        // And then everything happens that could give them away.
        let seat = At::Seat { code: "ACDE3".into(), token: [3; 16] };
        let room = |players| Spot::Room { code: "ACDE3".into(), name: "Coast".into(), playing: false, locked: false, players, seats: 4 };
        hub.at(friend, seat.clone());
        hub.place(friend, &seat, room(1), true);
        hub.invite(friend, shared, now);
        hub.at(me, seat.clone());
        hub.place(me, &seat, room(2), false);
        hub.invite(me, shared, now);
        let letter = Kept { writer: me, reader: friend, number: [1; 16], signed: vec![1], at: 1 };
        assert!(hub.post(letter, [127, 0, 0, 1].into(), now).0);
        hub.ties(me, "Me".into(), true, vec![shared]);
        hub.ties(me, "Me".into(), false, vec![shared]);
        std::iter::from_fn(|| heard.try_recv().ok()).collect::<Vec<_>>()
    };
    let away = story(false, false, vec![]);
    assert!(matches!(&away[..], [Word::Here { .. }, Word::Gone(_), Word::Asked { sent: false, .. }]), "{away:?}");
    assert_eq!(story(true, true, vec![shared]), away, "hidden");
    assert_eq!(story(true, false, vec![[8; 16]]), away, "blocked or no friend any more");
    assert_ne!(story(true, false, vec![shared]), away);
}

#[test]
fn hiding_does_not_make_friends_disappear_and_a_third_hears_nothing() {
    let now = Instant::now();
    let mut hub = Hub::new(now);
    let mut heard = Vec::new();
    for (who, hidden) in [(1, false), (2, true), (3, false)] {
        let (out, words) = channel(100);
        hub.arrive([who; 16], out, now);
        hub.ties([who; 16], "Robin".into(), hidden, vec![[7; 16]]);
        heard.push(words);
    }
    assert_eq!(heard[0].try_recv().ok(), None);
    assert!(matches!(heard[1].try_recv(), Ok(Word::Here { who, .. }) if who == [1; 16]));
    // Somebody got hold of what only two should know.
    assert_eq!(heard[2].try_recv().ok(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_invitation_works_once_and_only_for_its_player() {
    let folder = Folder::new("invite");
    let table = Table::open(&folder).await;
    let (host, friend, other) = (Identity::new().unwrap(), Identity::new().unwrap(), Identity::new().unwrap());
    let shared = tie(host.id().code(), friend.id().code(), &[1; 16]);
    let mut at_host = Guest::meet(&table, &host, &[shared]).await;
    let mut at_friend = Guest::meet(&table, &friend, &[shared]).await;
    let mut at_other = Guest::meet(&table, &other, &[]).await;
    let sesame = || Password("sesame".into());
    let (_play, code, token, _) = enter(&table, "Host", Enter::Create { name: "Coast".into(), password: sesame() }).await.unwrap();
    at_host.say(Wish::At(At::Seat { code: code.clone(), token })).await;

    // The friend sees the lobby, and that it is locked. That doesn't open it.
    let place = at_friend.until(|w| if let Word::Here { place: place @ Spot::Room { .. }, who: w, .. } = w { assert_eq!(w, who(&host)); Some(place) } else { None }).await;
    assert!(matches!(place, Spot::Room { locked: true, playing: false, players: 1, .. }), "{place:?}");
    let join = Enter::Join { code: code.clone(), password: Password::default() };
    assert_eq!(enter(&table, "Friend", join).await.err(), Some(Refusal::NeedsPassword));

    at_host.say(Wish::Invite(shared)).await;
    assert!(at_host.until(|w| if let Word::Asked { sent, .. } = w { Some(sent) } else { None }).await);
    let invitation = at_friend.until(|w| if let Word::Invited(i) = w { Some(i) } else { None }).await;
    assert_eq!((invitation.from, invitation.lobby.as_str(), invitation.locked), (shared, "Coast", false));
    let number = invitation.number;
    let go = |w| if let Word::Go { way, .. } = w { Some(way) } else { None };
    at_other.say(Wish::Accept(number)).await;
    assert_eq!(at_other.until(go).await, Err(NoWay::Over));
    at_friend.say(Wish::Accept(number)).await;
    let Ok(Way { code: there, pass: Some(pass) }) = at_friend.until(go).await else { panic!("no way in") };
    at_friend.say(Wish::Accept(number)).await;
    assert_eq!(at_friend.until(go).await, Err(NoWay::Over));
    let invited = || Enter::Invited { code: there.clone(), pass };
    let (_seat, _, _, room) = enter(&table, "Friend", invited()).await.unwrap();
    assert_eq!(room.players[1].who, Some(who(&friend)));
    assert_eq!(enter(&table, "Friend", invited()).await.err(), Some(Refusal::InvitationOver));
    table.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn letters_wait_through_a_restart_and_only_their_reader_gets_them() {
    let folder = Folder::new("letters");
    let table = Table::open(&folder).await;
    let (robin, sam, mallory) = (Identity::new().unwrap(), Identity::new().unwrap(), Identity::new().unwrap());
    let now = crate::boards::now();
    let mut at_robin = Guest::meet(&table, &robin, &[]).await;
    let real = letter(&robin, who(&sam), 1, now);
    // The answer is the same whether there is such a player or not.
    assert_eq!(at_robin.ask(Wish::Post(real.clone())).await, Some(Word::Posted(true)));
    assert_eq!(at_robin.ask(Wish::Post(letter(&robin, [9; 16], 1, now))).await, Some(Word::Posted(true)));
    assert_eq!(at_robin.ask(Wish::Post(letter(&robin, who(&sam), 1, now - 900_000))).await, Some(Word::Posted(false)));
    // Nobody can send what somebody else has signed.
    let mut at_mallory = Guest::meet(&table, &mallory, &[]).await;
    assert_eq!(at_mallory.ask(Wish::Post(real.clone())).await, None);
    drop((at_robin, at_mallory));
    table.close().await;

    let table = Table::open(&folder).await;
    // The file is read in the background, and it doesn't matter who is first.
    let mut at_sam = Guest::meet(&table, &sam, &[]).await;
    assert_eq!(at_sam.hear().await, Some(Word::Letter(real)));
    at_sam.say(Wish::Had { from: who(&robin), number: [1; 16] }).await;
    // Something with an answer, to know that it was read.
    assert_eq!(at_sam.ask(Wish::Invite([0; 16])).await, Some(Word::Asked { tie: [0; 16], sent: false }));
    let mut again = Guest::meet(&table, &sam, &[]).await;
    assert_eq!(again.ask(Wish::Invite([0; 16])).await, Some(Word::Asked { tie: [0; 16], sent: false }));
    assert_eq!(at_sam.hear().await, Some(Word::Elsewhere));
    table.close().await;
}

/// A thousand players from everywhere who write to everybody all the time.
#[test]
fn nobody_can_flood_the_letters() {
    let start = Instant::now();
    let mut hub = Hub::new(start);
    let name = |n: u32| {
        let mut who = [0; 16];
        who[..4].copy_from_slice(&n.to_le_bytes());
        who
    };
    let mut post = |writer, reader, address: u32, now| {
        let letter = Kept { writer: name(writer), reader: name(reader), number: [0; 16], signed: vec![0; 10], at: 1 };
        hub.post(letter, std::net::Ipv4Addr::from(address).into(), now).0
    };
    assert_eq!((0..100).filter(|n| post(1, 1000 + n, 1, start)).count(), 30, "one player");
    assert_eq!((0..100).filter(|n| post(100 + n, 2000, 2, start)).count(), 60, "one address");
    assert_eq!((0..1000).filter(|n| post(5000 + n, 3000, 100 + n, start)).count(), 210, "all together");
    // For hours.
    for n in 0..20_000 {
        post(10_000 + n, 10_000 + n / 60, 10_000 + n, start + Duration::from_secs(u64::from(n)));
    }
    let count = |n| hub.letters.for_reader(name(n)).count();
    assert_eq!((count(2000), count(3000), count(10_000)), (50, 50, 50), "one reader");
    assert!((0..40_000).map(count).sum::<usize>() <= MOST);
}
