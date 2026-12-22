//! Gets files from the releases on GitHub, over HTTPS and nothing else. It says no more about
//! us than that somebody wants the file.
//!
//! The newest list is at a fixed address of the website, so GitHub's interface with its limit of
//! 60 questions an hour isn't needed.

use std::{
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::Arc,
    time::{Duration, Instant},
};

use rustls::pki_types::ServerName;

use crate::{File, LIST, MOST_LIST, Version};

const HOME: &str = "https://github.com/anaremore/zoomer";
/// Where downloads of GitHub really are. It leads from one to the other.
const HOSTS: [&str; 3] = ["github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"];
const MOST_TURNS: usize = 5;
const MOST_HEAD: usize = 16 * 1024;
/// For a connection, and for every bit that arrives on it.
const PATIENCE: Duration = Duration::from_secs(20);
const LIST_TIME: Duration = Duration::from_secs(60);
/// Slow lines take their time, but not forever.
const FILE_TIME: Duration = Duration::from_secs(3 * 60 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// There is no such file, as in a release that nobody signed.
    Missing,
    /// Too many questions. Not again before this long.
    Later(Duration),
    /// In plain words.
    Failed(String),
    /// We were told to.
    Stopped,
}

impl Trouble {
    pub fn text(&self) -> String {
        match self {
            Trouble::Missing => "There is no signed release.".into(),
            Trouble::Later(_) => "GitHub is busy right now. Try again later.".into(),
            Trouble::Failed(why) => why.clone(),
            Trouble::Stopped => "Stopped.".into(),
        }
    }
}

fn failed(why: impl std::fmt::Display) -> Trouble {
    Trouble::Failed(format!("The download didn't work: {why}."))
}

fn home() -> String {
    #[cfg(feature = "trial")]
    if let Ok(home) = std::env::var("ZOOMER_TRIAL_HOME") {
        return home;
    }
    HOME.into()
}

/// The signed list of the newest release.
pub fn list() -> Result<Vec<u8>, Trouble> {
    get(format!("{}/releases/latest/download/{LIST}", home()), MOST_LIST as u64, LIST_TIME, &mut |_| true)
}

/// One of the downloads, exactly as the list says. `on` hears how much is there, and says
/// whether to go on.
pub fn file(version: Version, file: &File, on: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, Trouble> {
    let bytes = get(format!("{}/releases/download/{}/{}", home(), version.tag(), file.name), file.size, FILE_TIME, on)?;
    if file.is(&bytes) { Ok(bytes) } else { Err(failed("the file isn't the one that was signed")) }
}

struct Address {
    secure: bool,
    host: String,
    port: u16,
    path: String,
}

impl Address {
    fn read(url: &str) -> Option<Self> {
        if url.len() > 4096 || !url.bytes().all(|b| b.is_ascii_graphic()) {
            return None;
        }
        #[cfg(feature = "trial")]
        if let Some(rest) = url.strip_prefix("http://127.0.0.1:") {
            let (port, path) = rest.split_once('/')?;
            return Some(Self { secure: false, host: "127.0.0.1".into(), port: port.parse().ok()?, path: format!("/{path}") });
        }
        let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
        let path = path.split('#').next()?;
        HOSTS.contains(&host).then(|| Self { secure: true, host: host.into(), port: 443, path: format!("/{path}") })
    }

    fn connect(&self) -> io::Result<Box<dyn Stream>> {
        let mut last = io::Error::other("no address");
        for address in (self.host.as_str(), self.port).to_socket_addrs()?.take(4) {
            match TcpStream::connect_timeout(&address, PATIENCE / 2) {
                Ok(tcp) => {
                    tcp.set_read_timeout(Some(PATIENCE))?;
                    tcp.set_write_timeout(Some(PATIENCE))?;
                    if !self.secure {
                        return Ok(Box::new(tcp));
                    }
                    let name = ServerName::try_from(self.host.clone()).map_err(io::Error::other)?;
                    let tls = rustls::ClientConnection::new(tls()?, name).map_err(io::Error::other)?;
                    return Ok(Box::new(rustls::StreamOwned::new(tls, tcp)));
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

/// Certificates are checked against Mozilla's list, as for playing.
fn tls() -> io::Result<Arc<rustls::ClientConfig>> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(io::Error::other)?;
    Ok(Arc::new(config.with_root_certificates(roots).with_no_client_auth()))
}

enum Answer {
    Turn(String),
    Body(Vec<u8>),
}

fn get(mut url: String, most: u64, time: Duration, on: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, Trouble> {
    let end = Instant::now() + time;
    for _ in 0..MOST_TURNS {
        let address = Address::read(&url).ok_or_else(|| failed("GitHub sent us somewhere else"))?;
        match ask(&address, most, end, on)? {
            Answer::Turn(to) => url = to,
            Answer::Body(bytes) => return Ok(bytes),
        }
    }
    Err(failed("GitHub sent us around in circles"))
}

fn ask(address: &Address, most: u64, end: Instant, on: &mut dyn FnMut(u64) -> bool) -> Result<Answer, Trouble> {
    let mut stream = address.connect().map_err(failed)?;
    let question = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: zoomer-update\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
        address.path, address.host
    );
    stream.write_all(question.as_bytes()).and_then(|()| stream.flush()).map_err(failed)?;
    let mut read = |into: &mut [u8]| {
        if Instant::now() > end { Err(failed("it took too long")) } else { stream.read(into).map_err(failed) }
    };

    let (mut head, mut part) = (Vec::new(), vec![0; 64 * 1024]);
    let (body, size) = loop {
        let count = read(&mut part)?;
        if count == 0 {
            return Err(failed("the connection was cut"));
        }
        head.extend(&part[..count]);
        let mut headers = [httparse::EMPTY_HEADER; 100];
        let mut answer = httparse::Response::new(&mut headers);
        let length = match answer.parse(&head) {
            Ok(httparse::Status::Complete(length)) if length <= MOST_HEAD => length,
            Ok(httparse::Status::Partial) if head.len() <= MOST_HEAD => continue,
            _ => return Err(failed("GitHub's answer makes no sense")),
        };
        let value = |name: &str| {
            let mut all = answer.headers.iter().filter(|h| h.name.eq_ignore_ascii_case(name));
            all.next().and_then(|h| std::str::from_utf8(h.value).ok()).map(str::trim)
        };
        match answer.code.unwrap_or(0) {
            200 => {}
            301 | 302 | 303 | 307 | 308 => {
                let to = value("location").ok_or_else(|| failed("GitHub sent us nowhere"))?;
                return Ok(Answer::Turn(to.into()));
            }
            404 | 410 => return Err(Trouble::Missing),
            code @ (403 | 429 | 500..) => {
                let wait = value("retry-after").and_then(|v| v.parse().ok()).unwrap_or(0);
                // An error of theirs is over sooner than a limit.
                let least = if code < 500 { 60 * 60 } else { 10 * 60 };
                return Err(Trouble::Later(Duration::from_secs(wait.clamp(least, 24 * 60 * 60))));
            }
            code => return Err(failed(format!("GitHub says {code}"))),
        }
        if value("transfer-encoding").is_some() || value("content-encoding").is_some_and(|e| e != "identity") {
            return Err(failed("GitHub's answer has a form we don't know"));
        }
        let size = value("content-length").and_then(|v| v.parse::<u64>().ok()).ok_or_else(|| failed("GitHub doesn't say how much it is"))?;
        break (length, size);
    };
    if size > most {
        return Err(failed("it is larger than it should be"));
    }
    let mut bytes = head.split_off(body);
    while (bytes.len() as u64) < size {
        if !on(bytes.len() as u64) {
            return Err(Trouble::Stopped);
        }
        let count = read(&mut part)?;
        if count == 0 {
            return Err(failed("the connection was cut"));
        }
        bytes.extend(&part[..count]);
    }
    // Whatever comes after it was never announced.
    bytes.truncate(size as usize);
    on(size);
    Ok(Answer::Body(bytes))
}

#[cfg(test)]
mod tests {
    use super::Address;

    #[test]
    fn only_goes_where_the_downloads_are() {
        let fine = |url: &str| Address::read(url).is_some();
        assert!(fine("https://github.com/anaremore/zoomer/releases/latest/download/x"));
        assert!(fine("https://release-assets.githubusercontent.com/a/b?sig=1&x=%2F"));
        for bad in [
            "http://github.com/x",
            "https://github.com.example/x",
            "https://github.com@example.com/x",
            "https://github.com:444/x",
            "https://example.com/github.com/x",
            "https://raw.githubusercontent.com/x",
            "https://github.com/x\r\nHost: y",
            "file:///x",
            "/x",
        ] {
            assert!(!fine(bad), "{bad}");
        }
    }
}
