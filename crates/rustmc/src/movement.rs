//! Movement: position, look, jump, teleport. Async packet helpers.

use protocol::varint::write_varint;

use crate::client::Bot;
use crate::ids::Ids;

/// Current player position state.
#[derive(Debug, Clone, Copy, Default)]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    /// Server teleport lock (≥1.21.x): send confirm + tick_end after forced pos.
    pub teleport_locked: bool,
    pub pending_tid: i32,
}

impl Position {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z, ..Default::default() }
    }

    /// Set bot position + look (position_look packet).
    pub async fn set_pos_look(&self, bot: &mut Bot, ids: &Ids) -> std::io::Result<()> {
        let mut b = Vec::with_capacity(33);
        b.extend_from_slice(&self.x.to_be_bytes());
        b.extend_from_slice(&self.y.to_be_bytes());
        b.extend_from_slice(&self.z.to_be_bytes());
        b.extend_from_slice(&self.yaw.to_be_bytes());
        b.extend_from_slice(&self.pitch.to_be_bytes());
        b.push(self.on_ground as u8);
        bot.send_raw(ids.position_look, &b).await
    }

    /// Set position only (no yaw/pitch).
    pub async fn set_pos(&self, bot: &mut Bot, ids: &Ids) -> std::io::Result<()> {
        let mut b = Vec::with_capacity(25);
        b.extend_from_slice(&self.x.to_be_bytes());
        b.extend_from_slice(&self.y.to_be_bytes());
        b.extend_from_slice(&self.z.to_be_bytes());
        b.push(self.on_ground as u8);
        bot.send_raw(ids.position, &b).await
    }

    /// Set look only (yaw/pitch).
    pub async fn set_look(&self, bot: &mut Bot, ids: &Ids) -> std::io::Result<()> {
        let mut b = Vec::with_capacity(9);
        b.extend_from_slice(&self.yaw.to_be_bytes());
        b.extend_from_slice(&self.pitch.to_be_bytes());
        b.push(self.on_ground as u8);
        bot.send_raw(ids.look, &b).await
    }

    /// Send client_tick_end (required after every movement packet ≥1.21.2).
    pub async fn tick_end(bot: &mut Bot, ids: &Ids) -> std::io::Result<()> {
        bot.send_raw(ids.client_tick_end, &[]).await
    }

    /// Teleport confirm (response to server teleport).
    pub async fn confirm_teleport(bot: &mut Bot, ids: &Ids, tid: i32) -> std::io::Result<()> {
        let mut b = Vec::new();
        write_varint(&mut b, tid);
        bot.send_raw(ids.teleport_confirm, &b).await
    }

    /// Jump: set y += 0.42 (MC jump velocity) + on_ground = false.
    pub fn jump_of(&mut self) {
        self.y += 0.42;
        self.on_ground = false;
    }

    /// Move one block in look direction (simplified: forward only).
    pub fn step_forward(&mut self, dist: f64) {
        let rad = (self.yaw as f64).to_radians();
        self.x -= rad.sin() * dist;
        self.z += rad.cos() * dist;
    }

    /// Look at a target coordinate.
    pub fn look_at(&mut self, tx: f64, ty: f64, tz: f64) {
        let dx = tx - self.x;
        let dy = ty - self.y;
        let dz = tz - self.z;
        let h = (dx * dx + dz * dz).sqrt();
        self.yaw = (-dx.atan2(dz)).to_degrees() as f32;
        self.pitch = (-dy.atan2(h)).to_degrees() as f32;
    }
}