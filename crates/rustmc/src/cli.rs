//! Headless CLI: connect, print login events, stream raw packets until Ctrl-C.

use std::io;

use clap::Parser;

use crate::Bot;

/// rustmc client: headless packet dump or TUI
#[derive(Parser, Debug)]
#[command(version, about)]
pub struct Cli {
    /// Server host
    #[arg(long, default_value = "127.0.0.1")]
    pub host: String,

    /// Server port
    #[arg(long, default_value_t = 25565)]
    pub port: u16,

    /// Bot username
    #[arg(long, default_value = "Bot")]
    pub username: String,

    /// Protocol version (774 = 1.21.x)
    #[arg(long, default_value_t = 774)]
    pub protocol: i32,

    /// Launch TUI instead of headless packet dump
    #[arg(long)]
    pub tui: bool,
}

pub fn run() {
    let cli = Cli::parse();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let res = if cli.tui {
        rt.block_on(crate::tui::run(&cli))
    } else {
        rt.block_on(headless(&cli))
    };
    if let Err(e) = res {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

async fn headless(cli: &Cli) -> io::Result<()> {
    let mut bot = Bot::builder()
        .host(&cli.host)
        .port(cli.port)
        .username(&cli.username)
        .protocol(cli.protocol)
        .build();

    for ev in bot.connect().await? {
        println!("event: {ev:?}");
    }

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            r = bot.recv() => match r {
                Ok(Some((pid, d))) => println!("pkt {pid:#04x} len={}", d.len()),
                Ok(None) => break,
                Err(e) => {
                    eprintln!("err: {e}");
                    break;
                }
            }
        }
    }
    Ok(())
}
