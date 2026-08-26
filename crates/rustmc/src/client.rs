//! TCP bot client: handshake → login → compression → config → play.
//! Event loop mirrors mineflayer's `bot.on(...)` style via callbacks.

use protocol::frame::{decode_frame, encode_frame};
use protocol::varint::{read_string, read_varint, write_varint, write_string};
use rand::Rng;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::ids::Ids;

pub struct BotBuilder {
    host: String,
    port: u16,
    username: String,
    protocol: i32,
}

impl Default for BotBuilder {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: 25565,
            username: "Bot".into(),
            protocol: 774,
        }
    }
}

impl BotBuilder {
    pub fn new() -> Self { Self::default() }
    pub fn host(mut self, h: &str) -> Self { self.host = h.into(); self }
    pub fn port(mut self, p: u16) -> Self { self.port = p; self }
    pub fn username(mut self, u: &str) -> Self { self.username = u.into(); self }
    /// 774 = 1.21.x latest verified line
    pub fn protocol(mut self, p: i32) -> Self { self.protocol = p; self }
    pub fn build(self) -> Bot {
        Bot {
            host: self.host,
            port: self.port,
            username: self.username,
            protocol: self.protocol,
            ids: Ids::for_protocol(self.protocol).unwrap_or_else(|| {
                panic!(
                    "protocol {} has no verified packet table yet (supported: 47, 766-776)",
                    self.protocol
                )
            }),
            threshold: -1,
            sock: None,
            buf: Vec::new(),
        }
    }
}

pub struct Bot {
    host: String,
    port: u16,
    username: String,
    protocol: i32,
    ids: Ids,
    threshold: i32,
    sock: Option<TcpStream>,
    buf: Vec<u8>,
}

#[derive(Debug)]
pub enum Event {
    LoginSuccess(String),
    JoinGame,
    Kicked(String),
}

impl Bot {
    pub fn builder() -> BotBuilder { BotBuilder::new() }

    async fn send(&mut self, pid: i32, payload: &[u8]) -> std::io::Result<()> {
        let mut pkt = Vec::with_capacity(payload.len() + 5);
        write_varint(&mut pkt, pid);
        pkt.extend_from_slice(payload);
        let frame = encode_frame(&pkt, self.threshold.max(0));
        self.sock.as_mut().unwrap().write_all(&frame).await
    }

    /// Next full packet (id, payload) from the wire.
    async fn next_packet(&mut self) -> std::io::Result<Option<(i32, Vec<u8>)>> {
        loop {
            if let Some((pid, payload)) = self.try_parse()? {
                return Ok(Some((pid, payload)));
            }
            let mut tmp = [0u8; 4096];
            let n = self.sock.as_mut().unwrap().read(&mut tmp).await?;
            if n == 0 { return Ok(None); }
            self.buf.extend_from_slice(&tmp[..n]);
        }
    }

    fn try_parse(&mut self) -> std::io::Result<Option<(i32, Vec<u8>)>> {
        let (pkt, used) = match decode_frame(&self.buf, self.threshold.max(0)) {
            Ok(x) => x,
            Err(_) => return Ok(None),
        };
        self.buf.drain(..used);
        let (pid, off) = read_varint(&pkt).map_err(std::io::Error::other)?;
        Ok(Some((pid, pkt[off..].to_vec())))
    }

    /// Full connect through login + configuration into play state.
    pub async fn connect(&mut self) -> std::io::Result<Vec<Event>> {
        let mut events = Vec::new();
        let sock = TcpStream::connect((self.host.as_str(), self.port)).await?;
        sock.set_nodelay(true)?;
        self.sock = Some(sock);

        // handshake
        let mut hs = Vec::new();
        write_varint(&mut hs, self.protocol);
        write_string(&mut hs, &self.host);
        hs.extend_from_slice(&self.port.to_be_bytes());
        write_varint(&mut hs, 2); // login state
        self.send(0x00, &hs).await?;

        // login start
        let mut ls = Vec::new();
        write_string(&mut ls, &self.username);
        self.send(0x00, &ls).await?;

        loop {
            let Some((pid, d)) = self.next_packet().await? else {
                return Err(std::io::Error::other("closed during login"));
            };
            match pid {
                0x03 => {
                    // set compression: varint threshold
                    let (t, _) = read_varint(&d).map_err(std::io::Error::other)?;
                    self.threshold = t;
                }
                0x02 => {
                    // login success: uuid string + name string
                    let (_, off) = read_string(&d).map_err(std::io::Error::other)?;
                    let (name, _) = read_string(&d[off..]).map_err(std::io::Error::other)?;
                    events.push(Event::LoginSuccess(name.to_string()));
                }
                // login acknowledged → enter configuration
                0x04 => break,
                other => { /* disconnect (0x00) handled below via kick text */ let _ = other; }
            }
            if pid == 0x00 {
                let (reason, _) = read_string(&d).map_err(std::io::Error::other)?;
                events.push(Event::Kicked(reason.to_string()));
                return Ok(events);
            }
        }

        // configuration: answer brand + settings then finish
        self.config_phase(&mut events).await?;

        // first play packet should be login (join game)
        let Some((pid, _)) = self.next_packet().await? else {
            return Err(std::io::Error::other("closed at play start"));
        };
        if pid == self.ids.login {
            events.push(Event::JoinGame);
        }
        Ok(events)
    }

    async fn config_phase(&mut self, events: &mut Vec<Event>) -> std::io::Result<()> {
        loop {
            let Some((pid, d)) = self.next_packet().await? else {
                return Err(std::io::Error::other("closed during config"));
            };
            match pid {
                0x00 => {
                    // client info (settings): minimal valid blob for modern versions
                    let mut s = Vec::new();
                    write_string(&mut s, "en_us");
                    s.push(2); // view distance
                    s.push(0); // chat mode
                    s.push(1); // colors
                    s.push(0); // displayed skin parts
                    s.push(1); // main hand
                    s.push(0); // text filtering
                    s.push(1); // allow server listings
                    s.push(1); // particle status
                    self.send(0x07, &s).await?;
                }
                0x01 => {
                    // plugin message (brand request)
                    let (chan, off) = read_string(&d).map_err(std::io::Error::other)?;
                    if chan == "minecraft:brand" {
                        let mut brand = Vec::new();
                        // channel + raw payload (no inner length prefix on the wire)
                        write_string(&mut brand, "minecraft:brand");
                        brand.extend_from_slice(b"vanilla");
                        self.send(0x02, &brand).await?;
                    }
                }
                0x03 => {
                    // finish configuration
                    self.send(0x03, &[]).await?;
                    events.push(Event::LoginSuccess(self.username.clone()));
                    return Ok(());
                }
                0x02 => {} // keep alive during config — echo not needed pre-play here
                _ => {}
            }
        }
    }

    /// Read one play-state packet. Returns None on close.
    pub async fn recv(&mut self) -> std::io::Result<Option<(i32, Vec<u8>)>> {
        self.next_packet().await
    }

    pub async fn send_raw(&mut self, pid: i32, payload: &[u8]) -> std::io::Result<()> {
        self.send(pid, payload).await
    }

    pub fn ids(&self) -> &Ids { &self.ids }

    pub fn random_int() -> i32 { rand::thread_rng().gen() }
}
