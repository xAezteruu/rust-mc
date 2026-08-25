//! Packet id tables per protocol version (play state only, what the bot needs).
//! Source: SonarPacketRegistry + wiki.vg. Extend as versions are supported.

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
}

/// Protocol 774 (MC 1.21.x latest line verified against Sonar 2.1.50 wire).
pub const V1_21_11: Ids = Ids {
    teleport_confirm: 0x00,
    client_tick_end: 0x0C,
    position_look: 0x22,
    position: 0x23,
    look: 0x1F,
    keep_alive: 0x12,
    pong: 0x2C,
    held_item_slot: 0x34,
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
};
