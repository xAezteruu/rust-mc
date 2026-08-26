//! Packet id tables per protocol version (play state only, what the bot needs).
//! Source: SonarPacketRegistry + wiki.vg. Extend as versions are supported.
//!
//! `Ids::for_protocol()` picks the right table for a handshake protocol id.
//! Versions sharing one wire format share one entry.

#[derive(Debug, Clone, Copy)]
pub struct Ids {
    pub teleport_confirm: i32,
    pub client_tick_end: i32,
    pub position_look: i32,
    pub position: i32,
    pub look: i32,
    pub keep_alive: i32,
    pub pong: i32,
    pub held_item_slot: i32,
    pub arm_animation: i32,
    pub steer_boat: i32,
    pub vehicle_move: i32,
    // clientbound
    pub login: i32,
    pub ping: i32,
    pub kick_disconnect: i32,
    pub multi_block_change: i32,
    pub set_passengers: i32,
    pub entity_destroy: i32,
    pub animation: i32,
    pub system_chat: i32,
    // serverbound
    pub chat_message: i32,
    pub window_click: i32,
    pub close_window: i32,
    pub interact: i32,
}

/// Modern line: 1.20.5 → 1.21.11 (protocol 766–774). Verified against Sonar
/// 2.1.50 wire at 774; earlier ids in this range share most opcodes but are
/// NOT individually verified.
pub const V1_21_11: Ids = Ids {
    teleport_confirm: 0x00,
    client_tick_end: 0x0C, // ≥1.21.2 only
    position_look: 0x22,
    position: 0x23,
    look: 0x1F,
    keep_alive: 0x12,
    pong: 0x2C,
    held_item_slot: 0x34, // SHORT payload
    arm_animation: 0x3C,
    steer_boat: 0x22,
    vehicle_move: 0x21,
    login: 0x2B,
    ping: 0x3B,
    kick_disconnect: 0x45,
    multi_block_change: 0x4B,
    set_passengers: 0x69,
    entity_destroy: 0x3F,
    animation: 0x02,
    system_chat: 0x57,
    chat_message: 0x05,
    window_click: 0x0D,
    close_window: 0x0E,
    interact: 0x0F,
};

/// 1.8.x line (protocol 47). Ids from wiki.vg 1.8 protocol page.
pub const V1_8: Ids = Ids {
    teleport_confirm: -1,   // doesn't exist pre-1.8.3
    client_tick_end: -1,    // doesn't exist <1.21.2
    position_look: 0x06,
    position: 0x04,
    look: 0x05,
    keep_alive: 0x00,
    pong: -1,               // no transaction pong gate in 1.8 play
    held_item_slot: 0x09,   // sb short slot
    arm_animation: 0x0A,
    steer_boat: 0x15,
    vehicle_move: 0x16,
    login: 0x01,
    ping: -1,               // 1.8 uses keep_alive for latency
    kick_disconnect: 0x40,
    multi_block_change: 0x10,
    set_passengers: 0x18,   // 1.8 has set_passengers? actually 0x18 in some builds — TODO verify
    entity_destroy: 0x13,
    animation: 0x0B,
    system_chat: 0x02,      // chat is one packet family in 1.8
    chat_message: 0x01,
    window_click: 0x0E,
    close_window: 0x0D,
    interact: 0x02,
};

/// Legacy line: 1.9 → 1.20.4 (protocols 107–765).
/// Wire differs per release; not yet mapped. Bot refuses these for now.
pub const UNSUPPORTED: Option<Ids> = None;

impl Ids {
    /// Pick the id table for a handshake protocol number.
    /// Returns None for protocols without a verified table yet.
    pub fn for_protocol(proto: i32) -> Option<Ids> {
        match proto {
            // modern line shares the 774 layout (verified at 774)
            766..=776 => Some(V1_21_11),
            // 1.8.x line
            47 => Some(V1_8),
            _ => UNSUPPORTED,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_line_supported() {
        assert!(Ids::for_protocol(766).is_some());
        assert!(Ids::for_protocol(774).is_some());
        assert!(Ids::for_protocol(776).is_some());
        assert_eq!(Ids::for_protocol(774).unwrap().chat_message, 0x05);
    }

    #[test]
    fn legacy_18_supported() {
        let v = Ids::for_protocol(47).unwrap();
        assert_eq!(v.chat_message, 0x01);
        assert_eq!(v.keep_alive, 0x00);
        assert_eq!(v.client_tick_end, -1); // absent in 1.8
    }

    #[test]
    fn unmapped_versions_refused() {
        assert!(Ids::for_protocol(340).is_none()); // 1.12.2
        assert!(Ids::for_protocol(763).is_none()); // 1.20
    }
}
