//! Async driver: wires `rustmc::Bot` through the full Sonar verification.
//!
//! State machine:
//!   Login → Config → Gravity → Protocol → Vehicle → Passed
//!
//! Each phase owns its reply logic; the driver just dispatches incoming
//! packets and forwards emitted packets to the wire.

use rustmc::{Bot, ids::Ids};
use tokio::io;

use crate::gravity::{self, Gravity};
use crate::vehicle::{State as VehState, VehicleFlow, BOAT_MOTION};
use crate::verifier::Verifier;

pub use crate::verifier::Outcome;

/// How many ticks Sonar allows before it demands a landing.
pub const DEFAULT_MAX_MOVEMENT_TICKS: u32 = 40;
/// How many boat/minecart ticks before Sonar advances the vehicle phase.
pub const DEFAULT_MIN_PACKETS: u32 = 2;

/// Packet IDs we need that are not in `Ids` (added here for clarity).
/// These are the clientbound IDs at protocol 774.
mod cb {
    pub const SPAWN_ENTITY: i32 = 0x01;
    pub const ENTITY_DESTROY: i32 = 0x3F;
    pub const SET_PASSENGERS: i32 = 0x69;
    pub const TRANSACTION: i32 = 0x3B;
    pub const SET_HELD_ITEM: i32 = 0x4F;
    pub const ENTITY_ANIMATION: i32 = 0x02;
}

pub struct SonarBot {
    bot: Bot,
    verifier: Verifier,
}

impl SonarBot {
    pub fn new(bot: Bot) -> Self {
        Self {
            bot,
            verifier: Verifier::new(DEFAULT_MAX_MOVEMENT_TICKS, DEFAULT_MIN_PACKETS),
        }
    }

    pub fn builder() -> SonarBuilder {
        SonarBuilder::new()
    }

    /// Connect and run the full verification. Returns `Outcome::Passed` on success.
    pub async fn verify(&mut self) -> io::Result<Outcome> {
        // Login + config handled by Bot::connect
        let events = self.bot.connect().await?;
        for e in &events {
            if let rustmc::client::Event::Kicked(ref r) = *e {
                return Ok(Outcome::Kicked(r.clone()));
            }
        }

        // Now in play state — run the Sonar phases
        self.gravity_phase().await?;
        self.protocol_phase().await?;
        self.vehicle_phase().await?;

        Ok(Outcome::Passed)
    }

    /// Gravity phase: free-fall from in_air onto the platform.
    async fn gravity_phase(&mut self) -> io::Result<()> {
        let ids = *self.bot.ids();
        let mut grav: Option<Gravity> = None;
        let mut tp1_id: Option<i32> = None;
        let mut in_air: f64 = 0.0;
        let mut spawn_y: f64 = 0.0;
        let mut tick: u32 = 0;
        let mut landed = false;

        // After confirming both teleports, send these initial replies:
        // confirm(TP1), tick_end, pos(spawn), tick_end, pos(spawn), tick_end, confirm(TP2)
        let mut pending_init: Vec<(i32, Vec<u8>)> = Vec::new();

        loop {
            // Flush any pending packets we queued
            while let Some((pid, payload)) = pending_init.pop() {
                self.bot.send_raw(pid, &payload).await?;
            }

            let Some((pid, d)) = self.bot.recv().await? else {
                return Err(io::Error::other("connection closed during gravity"));
            };

            match pid {
                p if p == ids.position => {
                    // Teleport packet: 8 x, 8 y, 8 z, 4 yaw, 4 pitch, varint flags, varint tid
                    if d.len() < 32 {
                        continue;
                    }
                    let y = f64::from_be_bytes(d[8..16].try_into().unwrap());
                    let (flags, off) = match protocol::varint::read_varint(&d[24..]) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    let (tid, _) = match protocol::varint::read_varint(&d[24 + off..]) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };

                    let is_relative = flags & 0x02 != 0; // Y_RELATIVE = bit 1
                    if tp1_id.is_none() {
                        // TP1: absolute in_air
                        in_air = y;
                        tp1_id = Some(tid);
                        // confirm TP1 + tick_end
                        pending_init.push((ids.client_tick_end, Vec::new()));
                        pending_init.push((
                            ids.teleport_confirm,
                            gravity::wire::teleport_confirm(tid),
                        ));
                    } else {
                        // TP2: relative y (always relative regardless of flags)
                        let raw = y;
                        spawn_y = in_air + raw;
                        // confirm TP2
                        pending_init.push((
                            ids.teleport_confirm,
                            gravity::wire::teleport_confirm(tid),
                        ));
                        // pos(spawn) + tick_end (sync)
                        pending_init.push((ids.client_tick_end, Vec::new()));
                        pending_init.push((
                            ids.position_look,
                            gravity::wire::pos_look(
                                &ids, in_air, spawn_y, in_air, 0.0, 0.0, false,
                            ),
                        ));
                        // pos(spawn) + tick_end (dy=0 arms canFall)
                        pending_init.push((ids.client_tick_end, Vec::new()));
                        pending_init.push((
                            ids.position_look,
                            gravity::wire::pos_look(
                                &ids, in_air, spawn_y, in_air, 0.0, 0.0, false,
                            ),
                        ));

                        // Initialize gravity tracker
                        grav = Some(Gravity::new(in_air, raw, self.verifier.max_movement_ticks));
                    }
                }
                p if p == ids.multi_block_change => {
                    if let Some(ref mut g) = grav {
                        if let Some((py, st)) = gravity::decode_platform(&d) {
                            g.observe_platform(py, st);
                        }
                    }
                }
                p if p == ids.position_look => {
                    // This is our own echoed position? No — server doesn't echo.
                    // Actually this could be a regular position update from server.
                    // Skip for now.
                }
                p if p == ids.kick_disconnect => {
                    return Err(io::Error::other(format!("kicked: {}", parse_kick(&d))));
                }
                _ => {}
            }

            // Tick the gravity state machine
            if let Some(ref mut g) = grav {
                if landed {
                    continue;
                }
                if let Some((y, on_ground)) = g.step() {
                    tick += 1;
                    self.bot.send_raw(ids.position_look, &gravity::wire::pos_look(
                        &ids, in_air, y, in_air, 0.0, 0.0, on_ground,
                    )).await?;
                    self.bot.send_raw(ids.client_tick_end, &[]).await?;

                    if on_ground {
                        landed = true;
                        break;
                    }
                }
            }
        }

        Ok(())
    }

    /// Protocol phase: transaction ping, held-item, swing.
    async fn protocol_phase(&mut self) -> io::Result<()> {
        let ids = *self.bot.ids();
        let mut got_ping = false;
        let mut got_held = false;
        let mut got_swing = false;

        loop {
            let Some((pid, d)) = self.bot.recv().await? else {
                return Err(io::Error::other("closed during protocol"));
            };

            match pid {
                p if p == cb::TRANSACTION => {
                    // Transaction ping: i32 id
                    if d.len() >= 4 {
                        let id = i32::from_be_bytes(d[0..4].try_into().unwrap());
                        let (pid, payload) = self.verifier.pong(&ids, id);
                        self.bot.send_raw(pid, &payload).await?;
                        got_ping = true;
                    }
                }
                p if p == cb::SET_HELD_ITEM => {
                    // Clientbound held-item: varint slot (≥1.21.4) but at 774 might be short
                    // Server expects SHORT reply regardless
                    let slot = if d.len() >= 2 {
                        i16::from_be_bytes([d[0], d[1]])
                    } else {
                        -1
                    };
                    let (pid, payload) = self.verifier.held_reply(&ids, slot);
                    self.bot.send_raw(pid, &payload).await?;
                    got_held = true;
                }
                p if p == cb::ENTITY_ANIMATION => {
                    // EntityAnimation: varint entity_id, u8 animation
                    if got_held {
                        let (pid, payload) = self.verifier.swing_reply(&ids);
                        self.bot.send_raw(pid, &payload).await?;
                        got_swing = true;
                    }
                }
                p if p == ids.kick_disconnect => {
                    return Err(io::Error::other(format!("kicked: {}", parse_kick(&d))));
                }
                _ => {}
            }

            if got_ping && got_held && got_swing {
                break;
            }
        }

        Ok(())
    }

    /// Vehicle phase: boat → air → minecart → air.
    async fn vehicle_phase(&mut self) -> io::Result<()> {
        let ids = *self.bot.ids();
        let mut veh = VehicleFlow::new(0.0, self.verifier.min_packets);
        let mut in_air = 0.0;
        let mut state = VehState::Waiting;
        let mut boat_entity_id: Option<i32> = None;
        let mut minecart_entity_id: Option<i32> = None;

        loop {
            let Some((pid, d)) = self.bot.recv().await? else {
                return Err(io::Error::other("closed during vehicle"));
            };

            match pid {
                p if p == cb::SPAWN_ENTITY => {
                    // SpawnEntity: varint eid, UUID, type(varint), x/y/z, pitch/yaw, tid, vel
                    let (eid, off) = match protocol::varint::read_varint(&d) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    let entity_type = match protocol::varint::read_varint(&d[off + 16 + 8 * 3 + 4 + 4..]) {
                        Ok((t, _)) => t,
                        Err(_) => continue,
                    };
                    let y = f64::from_be_bytes(
                        d[off + 16 + 8..off + 16 + 16].try_into().unwrap_or_default()
                    );

                    if entity_type == 1 { // boat
                        boat_entity_id = Some(eid);
                        in_air = y;
                        veh = VehicleFlow::new(in_air, self.verifier.min_packets);
                    } else if entity_type == 10 { // minecart
                        minecart_entity_id = Some(eid);
                    }
                }
                p if p == cb::SET_PASSENGERS => {
                    veh.on_passengers();
                }
                p if p == ids.keep_alive => {
                    // KeepAlive gates each vehicle state transition
                    state = veh.on_keepalive();
                    match state {
                        VehState::InBoat => {
                            // Start boat ticks
                            for _ in 0..self.verifier.min_packets + 1 {
                                let y = veh.boat_tick();
                                // steer_boat: bool left, bool right
                                self.bot.send_raw(ids.steer_boat, &[1, 1]).await?;
                                // vehicle_move: ddd ff + bool(onGround)
                                let mut vm = Vec::with_capacity(18);
                                vm.extend_from_slice(&in_air.to_be_bytes());
                                vm.extend_from_slice(&y.to_be_bytes());
                                vm.extend_from_slice(&in_air.to_be_bytes());
                                vm.push(0); // flags
                                vm.push(0); // onGround
                                self.bot.send_raw(ids.vehicle_move, &vm).await?;
                                // look
                                let mut lk = Vec::with_capacity(10);
                                lk.extend_from_slice(&0.0f32.to_be_bytes());
                                lk.extend_from_slice(&0.0f32.to_be_bytes());
                                lk.push(0);
                                self.bot.send_raw(ids.look, &lk).await?;
                                self.bot.send_raw(ids.client_tick_end, &[]).await?;
                            }
                        }
                        VehState::AirAfterBoat => {
                            // pos(y <= boatY, onGround=false)
                            self.bot.send_raw(ids.position_look, &gravity::wire::pos_look(
                                &ids, in_air, in_air - 0.5, in_air, 0.0, 0.0, false,
                            )).await?;
                            self.bot.send_raw(ids.client_tick_end, &[]).await?;
                        }
                        VehState::InMinecart => {
                            // look packets only
                            for _ in 0..self.verifier.min_packets + 1 {
                                let mut lk = Vec::with_capacity(10);
                                lk.extend_from_slice(&0.0f32.to_be_bytes());
                                lk.extend_from_slice(&0.0f32.to_be_bytes());
                                lk.push(0);
                                self.bot.send_raw(ids.look, &lk).await?;
                                self.bot.send_raw(ids.client_tick_end, &[]).await?;
                            }
                        }
                        VehState::AirAfterMinecart => {
                            // final air drop
                            self.bot.send_raw(ids.position_look, &gravity::wire::pos_look(
                                &ids, in_air, in_air - 0.5, in_air, 0.0, 0.0, false,
                            )).await?;
                            self.bot.send_raw(ids.client_tick_end, &[]).await?;
                            return Ok(()); // verified
                        }
                        _ => {}
                    }
                    // Reply to KeepAlive (long 8B)
                    let kid = i64::from_be_bytes(d[0..8].try_into().unwrap_or([0; 8]));
                    let mut ka = Vec::with_capacity(8);
                    ka.extend_from_slice(&kid.to_be_bytes());
                    self.bot.send_raw(ids.keep_alive, &ka).await?;
                }
                p if p == cb::ENTITY_DESTROY => {
                    // Vehicle removed — next KA will advance state
                }
                p if p == ids.kick_disconnect => {
                    return Err(io::Error::other(format!("kicked: {}", parse_kick(&d))));
                }
                _ => {}
            }
        }
    }
}

fn parse_kick(d: &[u8]) -> String {
    let (s, off) = match protocol::varint::read_string(d) {
        Ok(v) => v,
        Err(_) => return String::from_utf8_lossy(d).into_owned(),
    };
    let _ = off;
    s.to_string()
}

pub struct SonarBuilder {
    host: String,
    port: u16,
    username: String,
    protocol: i32,
}

impl SonarBuilder {
    pub fn new() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: 25565,
            username: "RustTeru".into(),
            protocol: 774,
        }
    }
    pub fn host(mut self, h: &str) -> Self { self.host = h.into(); self }
    pub fn port(mut self, p: u16) -> Self { self.port = p; self }
    pub fn username(mut self, u: &str) -> Self { self.username = u.into(); self }
    pub fn protocol(mut self, p: i32) -> Self { self.protocol = p; self }

    pub fn build(self) -> SonarBot {
        let bot = Bot::builder()
            .host(&self.host)
            .port(self.port)
            .username(&self.username)
            .protocol(self.protocol)
            .build();
        SonarBot::new(bot)
    }
}

impl Default for SonarBuilder {
    fn default() -> Self { Self::new() }
}
