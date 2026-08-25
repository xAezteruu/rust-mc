//! Gravity check: free-fall from `in_air` onto the invisible platform.
//!
//! Server model (Sonar 2.1.50, protocol 774):
//! 1. TP1 gives `in_air`, TP2 raw y is always relative: `spawn_y = in_air + raw`.
//! 2. After confirm(TP1): pos(spawn) [sync] → tick_end → pos(spawn) [dy=0 arms
//!    canFall] → tick_end → confirm(TP2).
//! 3. Each fall tick: `vy = (vy - 0.08) * 0.98; y += vy` + pos_look + tick_end.
//! 4. Land at exactly `platform_y + block_height`, onGround=true, offset must
//!    be zero once `movement_tick == max_movement_ticks`.

use rustmc::ids::Ids;


/// Block heights by palette state id (real 1.21.11 ids on the wire — Sonar's
/// internal constants are stale).
pub fn block_height(state: u32) -> Option<f64> {
    Some(match state {
        9250 => 0.75,   // enchanting_table
        12380 => 0.1875, // oak_trapdoor
        9272 => 0.8125, // end_portal_frame
        11093 => 0.375, // daylight_detector
        9783 | 9984 => 1.5, // cobblestone_wall
        13197 => 0.5,   // stone_slab
        12694 => 0.0625, // white_carpet
        _ => return None,
    })
}

/// Decode the platform section from a multi_block_change payload.
/// Section key: signed long bitfield `x:22 | z:22 | y:20`; records are varints
/// packing `(state << 12) | (x << 8 | z << 4 | y_local)`.
/// Returns (platform_world_y, block_state).
pub fn decode_platform(payload: &[u8]) -> Option<(i32, u32)> {
    if payload.len() < 9 {
        return None;
    }
    let sec = i64::from_be_bytes(payload[0..8].try_into().ok()?);
    let sec_y = (sec & ((1 << 20) - 1)) as i32;
    let (count, mut off) = protocol::varint::read_varint(&payload[8..]).ok()?;
    let _ = count;
    let (rec, _) = protocol::varint::read_varint(&payload[8 + off..]).ok()?;
    off = 0;
    let _ = off;
    let state = (rec >> 12) as u32;
    let y_local = rec & 15;
    let y = sec_y * 16 + y_local;
    if !(1..=255).contains(&y) {
        return None;
    }
    Some((y, state))
}

pub struct Gravity {
    pub in_air: f64,
    pub spawn_y: f64,
    pub platform_y: Option<i32>,
    pub block_h: f64,
    pub vy: f64,
    pub tick: u32,
    max_ticks: u32,
}

impl Gravity {
    pub fn new(in_air: f64, tp2_raw: f64, max_ticks: u32) -> Self {
        Self {
            in_air,
            spawn_y: in_air + tp2_raw,
            platform_y: None,
            block_h: 1.0,
            vy: 0.0,
            tick: 0,
            max_ticks,
        }
    }

    pub fn observe_platform(&mut self, y: i32, state: u32) {
        self.platform_y = Some(y);
        if let Some(h) = block_height(state) {
            self.block_h = h;
        }
    }

    /// Advance one tick. Returns Some(land_y) when the landing packet should be sent.
    pub fn step(&mut self) -> Option<(f64, bool)> {
        if self.tick >= self.max_ticks {
            let land = self.platform_y.unwrap_or(self.y() as i32 - 1) as f64 + self.block_h;
            return Some((land, true));
        }
        self.vy = (self.vy - 0.08) * 0.98;
        self.tick += 1;
        Some((self.y(), false))
    }

    fn y(&self) -> f64 {
        // replay from spawn using closed-form sum of |vy| over `tick` steps
        let mut m = 0.0f64;
        let mut y = self.spawn_y;
        for _ in 0..self.tick {
            m = (m - 0.08) * 0.98;
            y += m;
        }
        y
    }

    pub fn land_offset_ok(&self, y: f64) -> bool {
        match self.platform_y {
            Some(p) => (p as f64 + self.block_h - y).abs() < f64::EPSILON,
            None => false,
        }
    }
}

/// Byte payloads for the exact reply sequence after receiving both teleports.
pub mod wire {
    use protocol::varint::write_varint;
    use rustmc::ids::Ids;

    /// pos_look packet body at absolute y with given onGround.
    pub fn pos_look(ids: &Ids, x: f64, y: f64, z: f64, yaw: f32, pitch: f32, og: bool) -> Vec<u8> {
        let mut b = Vec::with_capacity(41);
        b.extend_from_slice(&x.to_be_bytes());
        b.extend_from_slice(&y.to_be_bytes());
        b.extend_from_slice(&z.to_be_bytes());
        b.extend_from_slice(&yaw.to_be_bytes());
        b.extend_from_slice(&pitch.to_be_bytes());
        b.push(u8::from(og));
        let _ = ids;
        b
    }

    pub fn teleport_confirm(tid: i32) -> Vec<u8> {
        let mut b = Vec::new();
        write_varint(&mut b, tid);
        b
    }

    pub const TICK_END: &[u8] = &[];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_decode_matches_wire_capture() {
        // captured from local rig: secY=13, first record = wall @ local y=13
        let sec: u64 = 13;
        let rec: i32 = (9783 << 12) | (4 << 8) | (4 << 4) | 13;
        let mut p = Vec::new();
        p.extend_from_slice(&sec.to_be_bytes());
        protocol::varint::write_varint(&mut p, 64); // block count
        protocol::varint::write_varint(&mut p, rec);
        let (y, st) = decode_platform(&p).unwrap();
        assert_eq!((y, st), (13 * 16 + 13, 9783));
        assert_eq!(block_height(st), Some(1.5));
    }

    #[test]
    fn gravity_lands_on_platform_plus_height() {
        let mut g = Gravity::new(3000.0, -2800.0, 40);
        g.observe_platform(200, 13197); // slab
        loop {
            match g.step() {
                Some((_, false)) => {}
                Some((land, true)) => {
                    assert_eq!(land, 200.5);
                    assert!(g.land_offset_ok(land));
                    break;
                }
                None => break,
            }
        }
    }
}
