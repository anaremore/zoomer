//! Settings come from the environment:
//!
//! - `PORT`: default 8080.
//! - `TRUST_PROXY=1`: take player addresses from the `X-Forwarded-For` header.
//!   Only for a server that can't be reached except through its proxy.
//! - `ZOOMER_CONFIG`: name, passwords, limits, rules, and lobbies that are always
//!   there. Either JSON or the path of a file with it. See docs/SERVER.md.
//! - `ZOOMER_REPORTS_PASSWORD`: the same as `reports_password` in there, and goes before it.
//! - `ZOOMER_DISCORD_WEBHOOK`: the same as `discord_webhook` in there, and goes before it. Empty means none. With one
//!   that can't be used the server starts all the same, without notes.
//!
//! - `ZOOMER_BOARDS`: the file with the leaderboards, in a folder that lasts. Without it
//!   there are none. The key of the server is next to it.
//!
//! - `ZOOMER_UPDATE=off`: stay with this version. Otherwise a server from the releases page puts
//!   newer ones in its place by itself, while nobody plays. See `update.rs`.
//!
//! `zoomer-server --boards FILE list` shows the records, and `strike`, `strike-player` and
//! `backup` do what they say, also while the server is running.
//!
//! `zoomer-server --version` says which build it is, with the version of the protocol.
//! `zoomer-server --healthcheck` asks a running server whether it is well.

mod update;

use std::{
    io::{Read, Write},
    process::ExitCode,
    sync::Arc,
    time::Duration,
};

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("{}", ::update::about("zoomer-server"));
        return ExitCode::SUCCESS;
    }
    let port = match std::env::var("PORT").ok().map(|p| p.parse::<u16>()) {
        None => 8080,
        Some(Ok(port)) => port,
        Some(Err(_)) => {
            eprintln!("PORT must be a number from 0 to 65535");
            return ExitCode::FAILURE;
        }
    };
    if std::env::args().nth(1).as_deref() == Some("--healthcheck") {
        return if healthy(port) { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--boards") {
        return match server::tend(&args[1..]) {
            Ok(said) => {
                print!("{said}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    let trust_proxy = std::env::var("TRUST_PROXY").is_ok_and(|v| v == "1" || v == "true");
    let host = std::env::var("HOST").unwrap_or("0.0.0.0".into());
    let boards = std::env::var_os("ZOOMER_BOARDS").filter(|b| !b.is_empty()).map(Into::into);
    // Whatever the last update left to do, before anything else is opened.
    let updater = match update::Updater::begin(boards.clone()) {
        update::Begin::Go(updater) => updater,
        update::Begin::Leave(code) => return code,
    };
    let door = Arc::new(server::Door::default());
    let config = server::Config { trust_proxy, boards, door: Some(door.clone()), ..Default::default() };
    let config = match config.load(&std::env::var("ZOOMER_CONFIG").unwrap_or_default()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("ZOOMER_CONFIG: {error}");
            return ExitCode::FAILURE;
        }
    };
    let config = match std::env::var("ZOOMER_REPORTS_PASSWORD") {
        Ok(password) if !password.is_empty() => config.reports_password(password),
        _ => Ok(config),
    };
    let config = match config {
        Ok(config) => config,
        Err(error) => {
            eprintln!("ZOOMER_REPORTS_PASSWORD: {error}");
            return ExitCode::FAILURE;
        }
    };
    let config = match std::env::var("ZOOMER_DISCORD_WEBHOOK") {
        Ok(address) => config.discord_webhook(&address),
        Err(_) => config,
    };
    match serve(&host, port, config, &updater, &door) {
        Ok(()) if door.is_closed() => updater.install(door.had_boards()),
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            updater.gave_up()
        }
    }
}

#[tokio::main]
async fn serve(host: &str, port: u16, config: server::Config, updater: &update::Updater, door: &Arc<server::Door>) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind((host, port)).await?;
    println!(
        "listening on {}, protocol version {}{}",
        listener.local_addr()?,
        protocol::VERSION,
        if config.trust_proxy { ", trusting X-Forwarded-For" } else { "" },
    );
    let most = if config.may_create { config.max_rooms } else { 0 };
    println!("{} lobbies of our own, up to {most} by players", config.lobbies.len());
    let on = |on: bool| if on { "on" } else { "off" };
    println!(
        "up to {} players{}, voice {}, chat {}, {}",
        config.max_players,
        if config.password.0.is_empty() { "" } else { " who know the password" },
        on(config.house.voice),
        on(config.house.chat),
        if config.listed { "public" } else { "private" },
    );
    println!(
        "leaderboards {}{}",
        on(config.boards.is_some()),
        match (&config.boards, &config.address) {
            (Some(_), None) => ", but not for matches: that takes \"address\" in ZOOMER_CONFIG",
            _ => "",
        }
    );
    updater.start(door);
    let stop = async {
        if updater.is_try() { updater.end_of_try().await } else { stop().await }
    };
    server::run(listener, config, stop).await?;
    println!("stopped");
    Ok(())
}

/// Ctrl+C, or SIGTERM from Docker.
async fn stop() {
    let interrupt = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate()).expect("signals are available");
        tokio::select! {
            _ = interrupt => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = interrupt.await;
}

fn healthy(port: u16) -> bool {
    health(port).is_some()
}

/// What a server on this computer says about itself, if it is well.
fn health(port: u16) -> Option<String> {
    let ask = || -> std::io::Result<String> {
        let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let time = Duration::from_secs(3);
        let mut stream = std::net::TcpStream::connect_timeout(&address, time)?;
        stream.set_read_timeout(Some(time))?;
        stream.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")?;
        let mut said = String::new();
        stream.take(4096).read_to_string(&mut said)?;
        Ok(said)
    };
    ask().ok().filter(|said| said.starts_with("HTTP/1.1 200"))
}
