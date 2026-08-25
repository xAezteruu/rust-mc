//! Drives a `rustmc::Bot` through the full Sonar verification:
//! gravity → protocol checks → vehicle phase.
//!
//! Reply orders and payload quirks (varint vs short vs long) are documented in
//! the repo root notes; this module is the executable form.

use rustmc::ids::Ids;

use crate::gravity::{self, Gravity};
use crate::vehicle::VehicleFlow;

pub struct Verifier {
    pub max_movement_ticks: u32,
    pub min_packets: u32,
}

pub enum Outcome {
    Passed,
    Kicked(String),
}

impl Verifier {
    pub fn new(max_movement_ticks: u32, min_packets: u32) -> Self {
        Self { max_movement_ticks, min_packets }
    }

    /// Pure state machine step for the gravity phase.
    ///
    /// Given the observed platform and the number of ticks already sent,
    /// returns the packets to emit now. The caller owns the wire.
    pub fn gravity_replies(
        &self,
        g: &mut Gravity,
        ids: &Ids,
        x: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
    ) -> Vec<(i32, Vec<u8>)> {
        let mut out = Vec::with_capacity(2);
        match g.step() {
            Some((y, land)) => {
                out.push((
                    ids.position_look,
                    gravity::wire::pos_look(ids, x, y, z, yaw, pitch, land),
                ));
                out.push((ids.client_tick_end, Vec::new()));
            }
            None => {}
        }
        out
    }

    /// Protocol phase: given a Transaction ping id, build the pong reply.
    pub fn pong(&self, ids: &Ids, transaction_id: i32) -> (i32, Vec<u8>) {
        (ids.pong, transaction_id.to_be_bytes().to_vec())
    }

    /// Held-item reply: serverbound decode reads a SHORT (all versions).
    pub fn held_reply(&self, ids: &Ids, slot: i16) -> (i32, Vec<u8>) {
        (ids.held_item_slot, slot.to_be_bytes().to_vec())
    }

    /// Swing reply: arm_animation with hand = MAIN_HAND (varint 0).
    pub fn swing_reply(&self, ids: &Ids) -> (i32, Vec<u8>) {
        let mut b = Vec::new();
        protocol::varint::write_varint(&mut b, 0);
        (ids.arm_animation, b)
    }
}
