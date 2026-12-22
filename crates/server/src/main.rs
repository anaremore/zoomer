//! Settings come from the environment:
//!
//! - `PORT`: default 8080.
//! - `TRUST_PROXY=1`: take player addresses from the `X-Forwarded-For` header.
//!   Only for a server that can't be reached except through its proxy.
//! - `ZOOMER_CONFIG`: name, passwords, limits, rules, and lobbies that are always
//!   there. Either JSON or the path of a file with it. See docs/SERVER.md.
//!
//! - `ZOOMER_BOARDS`: the file with the leaderboards, in a folder that lasts. Without it
//!   there are none. The key of the server is next to it.
//!
//! `zoomer-server --boards FILE list` shows the records, and `strike`, `strike-player` and
//! `backup` do what they say, also while the server is running.
//!
//! `zoomer-server --version` says which build it is, with the version of the protocol.
//! `zoomer-server --healthcheck` asks a running server whether it is well.

use std::{
    io::{Read, Write},
    process::ExitCode,
    time::Duration,
};

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("{}", protocol::about("zoomer-server"));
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
    let config = server::Config { trust_proxy, boards, ..Default::default() };
    let config = match config.load(&std::env::var("ZOOMER_CONFIG").unwrap_or_default()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("ZOOMER_CONFIG: {error}");
            return ExitCode::FAILURE;
        }
    };
    match serve(&host, port, config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[tokio::main]
async fn serve(host: &str, port: u16, config: server::Config) -> std::io::Result<()> {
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
    server::run(listener, config, stop()).await?;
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
    let ask = || -> std::io::Result<bool> {
        let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let time = Duration::from_secs(3);
        let mut stream = std::net::TcpStream::connect_timeout(&address, time)?;
        stream.set_read_timeout(Some(time))?;
        stream.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")?;
        let mut start = [0; 12];
        stream.read_exact(&mut start)?;
        Ok(&start == b"HTTP/1.1 200")
    };
    ask().unwrap_or(false)
}
