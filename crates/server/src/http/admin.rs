//! The owner's pages at `/admin`, and what their buttons do. Nobody gets anything here without the password, and nothing
//! changes without the key that only a page of this start of the server has. The pages themselves are in `pages.rs`.

use std::{io::ErrorKind, net::IpAddr, sync::Arc, time::Instant};

use identity::friends::Code;
use protocol::Reply;
use tokio::{io::AsyncReadExt, net::TcpStream, time::timeout};
use tokio_tungstenite::tungstenite::handshake::server::Request;

use super::{HANDSHAKE_TIME, MOST_FORM, Server, respond};
use crate::{
    pages::{self, Choice, Files, Message, State},
    reports::{Effect, Order, Reports, asked, password_in},
    rooms::is_password,
    state,
};

/// How long a page waits for the leaderboards, which have their own thread and step back for everything else.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(10);

fn state_of(server: &Server, reports: &Reports) -> State {
    let boards = match &server.boards {
        None => Files::Off,
        Some(b) if !b.is_open() => Files::Broken,
        Some(b) if b.is_stuck() => Files::Full,
        Some(_) => Files::Working,
    };
    State { slow: server.watch.slow(reports.today()), memory: state::memory(), boards }
}

fn front(server: &Server, reports: &Reports, said: &Message) -> String {
    // Only a short look at the lobbies, and a copy of the file. The page is put together after that.
    let here = server.rooms().look();
    pages::front(reports, &reports.book(), &here, &state_of(server, reports), said)
}

pub(super) async fn serve(
    server: &Arc<Server>,
    reports: &Arc<Reports>,
    stream: &mut TcpStream,
    request: &Request,
    rest: Vec<u8>,
    posts: bool,
    from: IpAddr,
) -> std::io::Result<()> {
    let now = Instant::now();
    let ask = "401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"Zoomer server\", charset=\"UTF-8\"";
    let said = request.headers().get("authorization").and_then(|h| h.to_str().ok());
    let Some(said) = said else { return respond(stream, ask, "This needs a password.\n").await };
    if !server.addresses.may_guess(from, now) {
        return respond(stream, "429 Too Many Requests", "Too many wrong passwords. Wait a few minutes.\n").await;
    }
    if !password_in(said).is_some_and(|p| is_password(&reports.password, &p)) {
        server.addresses.wrong_guess(from, now);
        return respond(stream, ask, "That is not the password.\n").await;
    }
    let query = asked(request.uri().query().unwrap_or_default());
    let field = |name: &str| query.iter().find(|f| f.0 == name).map(|f| f.1.as_str());
    if !posts {
        let page = match request.uri().path() {
            "/admin" => {
                let note = match field("sent").and_then(|n| n.parse::<usize>().ok()) {
                    None => String::new(),
                    Some(0) => "Nobody was there to read it.".into(),
                    Some(1) => "Sent to 1 player.".into(),
                    Some(n) => format!("Sent to {n} players."),
                };
                front(server, reports, &Message { text: String::new(), note })
            }
            "/admin/records" => {
                let choice = Choice::read(&query);
                let listing = match &server.boards {
                    Some(boards) => match timeout(PATIENCE, boards.board(choice.query())).await {
                        Ok(Ok(Reply::Board(listing))) => Some(listing),
                        _ => None,
                    },
                    None => None,
                };
                pages::records(reports, &choice, listing.as_ref(), field("sure").and_then(|n| n.parse().ok()))
            }
            "/admin/players" => match field("code").map(|code| Code::read(code)) {
                None => pages::players(reports, false),
                Some(None) => pages::players(reports, true),
                Some(Some(Code(who))) => {
                    let held = match &server.boards {
                        Some(boards) if boards.is_open() => timeout(PATIENCE, boards.held(who)).await.ok().and_then(Result::ok),
                        _ => None,
                    };
                    pages::player(reports, &reports.book(), who, held.as_deref())
                }
            },
            _ => return respond(stream, "404 Not Found", "not found\n").await,
        };
        return respond(stream, "200 OK", &page).await;
    }

    let length = request.headers().get("content-length").and_then(|h| h.to_str().ok()?.parse::<usize>().ok());
    let Some(length) = length.filter(|l| *l <= MOST_FORM) else {
        return respond(stream, "413 Content Too Large", "too long\n").await;
    };
    let mut form = rest;
    while form.len() < length {
        if timeout(HANDSHAKE_TIME, stream.read_buf(&mut form)).await?? == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
    }
    form.truncate(length);
    let Some((order, back)) = std::str::from_utf8(&form).ok().and_then(|f| reports.read(f)) else {
        return respond(stream, "403 Forbidden", "This page is from before the server started again, or something is missing. Open /admin anew.\n").await;
    };
    let mut to = back.map_or("/admin".into(), |back| format!("/admin/{back}"));
    match order {
        Order::Dismiss(_) | Order::DismissOne(_) | Order::Ban { .. } | Order::Mute { .. } | Order::Unban(_) | Order::Unmute(_) => {
            let here = match &order {
                Order::Ban { who, .. } | Order::Mute { who, .. } => server.rooms().name_of(who),
                _ => None,
            };
            match reports.follow_as(&order, here) {
                Effect::Nothing => {}
                Effect::Out(who, why) => server.rooms().put_out(who, server.now(), why),
                Effect::Muted(who, muted) => server.rooms().mute(who, &muted),
                Effect::Unmuted(who) => server.rooms().unmute(who),
            }
        }
        Order::Close(code) => {
            let closed = server.rooms().close(&code);
            if let Some(name) = closed {
                reports.wrote(format!("Closed the lobby \"{name}\""));
            }
        }
        Order::Ask(text) => {
            let players = server.rooms().count().1;
            return respond(stream, "200 OK", &pages::sure(reports, players, &text, "")).await;
        }
        Order::Change(text) => return respond(stream, "200 OK", &front(server, reports, &Message { text, note: String::new() })).await,
        Order::Send(text) => {
            if let Err(left) = reports.may_send() {
                let players = server.rooms().count().1;
                let note = format!("Only one message every 30 seconds. Try again in {left}.");
                return respond(stream, "200 OK", &pages::sure(reports, players, &text, &note)).await;
            }
            let told = server.rooms().tell_all(&text);
            reports.wrote(if told == 1 { "Message to 1 player".into() } else { format!("Message to {told} players") });
            to = format!("/admin?sent={told}#message");
        }
        Order::Strike { number, name } => {
            let found = match &server.boards {
                Some(boards) => timeout(PATIENCE, boards.strike(number)).await.ok().and_then(Result::ok) == Some(true),
                None => false,
            };
            if found {
                reports.wrote(format!("Took down a record of {name}"));
            }
        }
    }
    // So that reloading the page doesn't do it again.
    respond(stream, &format!("303 See Other\r\nLocation: {to}"), "").await
}

#[cfg(test)]
mod tests {
    use crate::{Config, pages::base64};
    use protocol::Password;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
        sync::oneshot,
    };

    /// What the server answers, as a browser would ask.
    async fn ask(at: std::net::SocketAddr, method: &str, path: &str, password: Option<&str>, form: &str) -> String {
        let mut stream = TcpStream::connect(at).await.unwrap();
        let known = password.map_or(String::new(), |p| format!("Authorization: Basic {}\r\n", base64(format!("owner:{p}").as_bytes())));
        let request = format!("{method} {path} HTTP/1.1\r\nHost: {at}\r\n{known}Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{form}", form.len());
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer).await;
        answer
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn nothing_changes_without_the_password_and_the_key_and_a_message_only_now_and_then() {
        let folder = std::env::temp_dir().join(format!("zoomer-admin-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = listener.local_addr().unwrap();
        let config = Config { boards: Some(folder.join("boards.db")), reports: Password("a long password".into()), ..Config::default() };
        let (stop, stopped) = oneshot::channel::<()>();
        let server = tokio::spawn(async move { crate::run(listener, config, async { drop(stopped.await) }).await.unwrap() });
        let right = Some("a long password");

        // Nothing to read without the password, on any of the pages, and no form is taken anywhere else.
        for path in ["/admin", "/admin/records", "/admin/players", "/admin/players?code=0W3G-E1R7-0W3G-E1R7-0W3G-E1R7-0YTP"] {
            for password in [None, Some("a wrong password")] {
                let answer = ask(at, "GET", path, password, "").await;
                assert!(answer.starts_with("HTTP/1.1 401 ") && !answer.contains("name=key"), "{path}: {answer}");
            }
        }
        assert!(ask(at, "POST", "/health", right, "do=send&text=hi").await.starts_with("HTTP/1.1 405 "));
        assert!(ask(at, "GET", "/reports", None, "").await.starts_with("HTTP/1.1 303 See Other\r\nLocation: /admin\r\n"));
        let page = ask(at, "GET", "/admin", right, "").await;
        assert!(page.starts_with("HTTP/1.1 200 ") && page.contains("default-src 'none'; style-src 'unsafe-inline'; font-src data:; form-action 'self'"));
        assert!(page.contains("X-Content-Type-Options: nosniff") && page.contains("Cache-Control: no-store") && page.contains("frame-ancestors 'none'"));
        assert!(!page.contains("name=key"), "nothing needs the owner, so there is no button");

        // A message: not without the password, not without the key, not with an old one, and not by a link.
        let done = |page: &str| page.contains("What was done");
        let key = "0123456789abcdef0123456789abcdef";
        for (method, password, form) in [("POST", None, format!("key={key}&do=send&text=hi")), ("POST", right, "do=send&text=hi".into()), ("POST", right, format!("key={key}&do=send&text=hi"))] {
            let answer = ask(at, method, "/admin", password, &form).await;
            assert!(answer.starts_with("HTTP/1.1 401 ") || answer.starts_with("HTTP/1.1 403 "), "{form}: {answer}");
        }
        assert!(ask(at, "GET", &format!("/admin?key={key}&do=send&text=hi"), right, "").await.starts_with("HTTP/1.1 200 "));
        assert!(!done(&ask(at, "GET", "/admin", right, "").await));

        // With both it goes out, once in half a minute, and the list says so. The page of a player has the key.
        let code = "0W3G-E1R7-0W3G-E1R7-0W3G-E1R7-0YTP";
        let page = ask(at, "GET", &format!("/admin/players?code={code}"), right, "").await;
        let key = page.split("name=key value=\"").nth(1).map(|rest| &rest[..32]).expect("a key");
        let asked = ask(at, "POST", "/admin", right, &format!("key={key}&do=ask&text=Update+in+10+minutes+%3Cb%3E")).await;
        assert!(asked.starts_with("HTTP/1.1 200 ") && asked.contains("Update in 10 minutes &lt;b&gt;") && !done(&ask(at, "GET", "/admin", right, "").await));
        let send = format!("key={key}&do=send&text=Update+in+10+minutes");
        assert!(ask(at, "POST", "/admin", right, &send).await.starts_with("HTTP/1.1 303 See Other\r\nLocation: /admin?sent=0#message\r\n"));
        let again = ask(at, "POST", "/admin", right, &send).await;
        assert!(again.starts_with("HTTP/1.1 200 ") && again.contains("Only one message every 30 seconds."), "{again}");
        let page = ask(at, "GET", "/admin", right, "").await;
        assert_eq!(page.matches("Message to 0 players").count(), 1, "{page}");
        // A mute holds from the first press, and a second press changes nothing more.
        let mute = format!("key={key}&code={code}&days=7&do=mute");
        for _ in 0..2 {
            assert!(ask(at, "POST", "/admin", right, &mute).await.starts_with("HTTP/1.1 303 "));
        }
        let page = ask(at, "GET", "/admin", right, "").await;
        assert_eq!(page.matches("<div>Muted ").count(), 1, "{page}");
        server.abort();
        drop(stop);
        let _ = server.await;
        (0..200).any(|_| std::fs::remove_dir_all(&folder).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(10)); false });
    }
}
