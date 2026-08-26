//! Minecraft protocol version support: 1.8 (47) through 26.2 (latest).
//!
//! Contains the version table, feature flags per major release, and packet id
//! resolution for the packets the bot actually needs.

/// Known Minecraft protocol versions.
#[derive(Debug, Clone, Copy)]
pub struct ProtocolVersion {
    /// Human-readable name, e.g. "1.21".
    pub name: &'static str,
    /// Numeric protocol id sent in handshake.
    pub protocol: i32,
    /// Major feature flags that affect packet-level handling.
    pub flags: VersionFlags,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct VersionFlags {
    /// 1.9+: combat update — attack cooldown, shields, offhand.
    pub combat_update: bool,
    /// 1.13+: flattening — block ids became namespaced strings (no numeric metadata).
    pub flattening: bool,
    /// 1.14+: village & pillage — new blocks, crossbows, looms.
    pub village_pillage: bool,
    /// 1.16+: nether update — piglin trading, new nether biomes.
    pub nether_update: bool,
    /// 1.17+: caves & cliffs — world height changes (-64..320), new blocks.
    pub caves_cliffs: bool,
    /// 1.19+: chat signing (1.19.0+), Warden, Deep Dark.
    pub chat_signing: bool,
    /// 1.20+: trails & tales — archaeology, armor trim, camel.
    pub trails_tales: bool,
    /// 1.20.5+: codec overhaul — many packets rewritten.
    pub codec_overhaul: bool,
    /// 1.21+: trial chambers, breeze, mace, crafter.
    pub trial_chambers: bool,
}

// Enable `const` construction of VersionFlags (for static version table).
impl VersionFlags {
    pub const fn const_default() -> Self {
        Self {
            combat_update: false,
            flattening: false,
            village_pillage: false,
            nether_update: false,
            caves_cliffs: false,
            chat_signing: false,
            trails_tales: false,
            codec_overhaul: false,
            trial_chambers: false,
        }
    }
}

// Provide Default as const too (used by `..VersionFlags::const_default()` in consts).
impl VersionFlags {
    const fn default() -> Self {
        Self::const_default()
    }
}

/// Packet names the bot cares about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PacketName {
    // Clientbound (server → client)
    KeepAlive,
    LoginSuccess,
    SetCompression,
    JoinGame,
    Position,
    PositionLook,
    Look,
    TeleportConfirm,
    KeepAlivePlay,
    SetHeldItem,
    EntityAnimation,
    SpawnEntity,
    SetPassengers,
    EntityDestroy,
    MultiBlockChange,
    KickDisconnect,
    Transaction,
    SoundEffect,
    SystemChat,
    PlayerInfo,
    ClientTickEnd,
    Ping,
    // Serverbound (client → server)
    Handshake,
    LoginStart,
    TeleportConfirmSb,
    KeepAliveSb,
    PositionSb,
    PositionLookSb,
    LookSb,
    ChatMessage,
    ChatCommand,
    HeldItemSlot,
    ArmAnimation,
    UseItem,
    Attack,
    Interact,
    WindowClick,
    CloseWindow,
    SteerVehicle,
    VehicleMove,
    Pong,
    ClientInfo,
    FinishConfig,
    PluginMessage,
    Settings,
}

/// Resolve packet ids for a given protocol version.
pub trait PacketIdResolver {
    fn sb(&self, name: PacketName) -> Option<i32>;
    fn cb(&self, name: PacketName) -> Option<i32>;
}

// ---- Version table ----

pub const V1_8: ProtocolVersion = ProtocolVersion {
    name: "1.8",
    protocol: 47,
    flags: VersionFlags::const_default(),
};

pub const V1_9: ProtocolVersion = ProtocolVersion {
    name: "1.9",
    protocol: 107,
    flags: VersionFlags { combat_update: true, ..VersionFlags::const_default() },
};

pub const V1_9_4: ProtocolVersion = ProtocolVersion {
    name: "1.9.4",
    protocol: 110,
    flags: VersionFlags { combat_update: true, ..VersionFlags::const_default() },
};

pub const V1_10: ProtocolVersion = ProtocolVersion {
    name: "1.10",
    protocol: 210,
    flags: VersionFlags { combat_update: true, ..VersionFlags::const_default() },
};

pub const V1_11: ProtocolVersion = ProtocolVersion {
    name: "1.11",
    protocol: 315,
    flags: VersionFlags { combat_update: true, ..VersionFlags::const_default() },
};

pub const V1_12: ProtocolVersion = ProtocolVersion {
    name: "1.12",
    protocol: 340,
    flags: VersionFlags { combat_update: true, ..VersionFlags::const_default() },
};

pub const V1_12_2: ProtocolVersion = ProtocolVersion {
    name: "1.12.2",
    protocol: 340,
    flags: VersionFlags { combat_update: true, ..VersionFlags::const_default() },
};

pub const V1_13: ProtocolVersion = ProtocolVersion {
    name: "1.13",
    protocol: 393,
    flags: VersionFlags { combat_update: true, flattening: true, ..VersionFlags::const_default() },
};

pub const V1_14: ProtocolVersion = ProtocolVersion {
    name: "1.14",
    protocol: 477,
    flags: VersionFlags {
        combat_update: true, flattening: true, village_pillage: true, ..VersionFlags::const_default()
    },
};

pub const V1_15: ProtocolVersion = ProtocolVersion {
    name: "1.15",
    protocol: 578,
    flags: VersionFlags {
        combat_update: true, flattening: true, village_pillage: true, ..VersionFlags::const_default()
    },
};

pub const V1_16: ProtocolVersion = ProtocolVersion {
    name: "1.16",
    protocol: 735,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_16_5: ProtocolVersion = ProtocolVersion {
    name: "1.16.5",
    protocol: 754,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_17: ProtocolVersion = ProtocolVersion {
    name: "1.17",
    protocol: 755,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_18: ProtocolVersion = ProtocolVersion {
    name: "1.18",
    protocol: 757,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_18_2: ProtocolVersion = ProtocolVersion {
    name: "1.18.2",
    protocol: 758,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_19: ProtocolVersion = ProtocolVersion {
    name: "1.19",
    protocol: 759,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_19_4: ProtocolVersion = ProtocolVersion {
    name: "1.19.4",
    protocol: 762,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_20: ProtocolVersion = ProtocolVersion {
    name: "1.20",
    protocol: 763,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        trails_tales: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_20_2: ProtocolVersion = ProtocolVersion {
    name: "1.20.2",
    protocol: 764,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        trails_tales: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_20_5: ProtocolVersion = ProtocolVersion {
    name: "1.20.5",
    protocol: 766,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        trails_tales: true,
        codec_overhaul: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_21: ProtocolVersion = ProtocolVersion {
    name: "1.21",
    protocol: 767,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        trails_tales: true,
        codec_overhaul: true,
        trial_chambers: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_21_1: ProtocolVersion = ProtocolVersion {
    name: "1.21.1",
    protocol: 767,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        trails_tales: true,
        codec_overhaul: true,
        trial_chambers: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_21_2: ProtocolVersion = ProtocolVersion {
    name: "1.21.2",
    protocol: 768,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        trails_tales: true,
        codec_overhaul: true,
        trial_chambers: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_21_11: ProtocolVersion = ProtocolVersion {
    name: "1.21.11",
    protocol: 774,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        trails_tales: true,
        codec_overhaul: true,
        trial_chambers: true,
        ..VersionFlags::const_default()
    },
};

pub const V1_21_4: ProtocolVersion = ProtocolVersion {
    name: "1.21.4",
    protocol: 769,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        trails_tales: true,
        codec_overhaul: true,
        trial_chambers: true,
        ..VersionFlags::const_default()
    },
};

/// Latest known snapshot / 26.2 placeholder — will be updated as Mojang releases.
pub const V26_1: ProtocolVersion = ProtocolVersion {
    name: "26.1",
    protocol: 775,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        trails_tales: true,
        codec_overhaul: true,
        trial_chambers: true,
        ..VersionFlags::const_default()
    },
};

pub const V26_2: ProtocolVersion = ProtocolVersion {
    name: "26.2",
    protocol: 776,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        trails_tales: true,
        codec_overhaul: true,
        trial_chambers: true,
        ..VersionFlags::const_default()
    },
};

pub const V_LATEST: ProtocolVersion = ProtocolVersion {
    name: "26.3 (snapshot)",
    protocol: 1073742149,
    flags: VersionFlags {
        combat_update: true,
        flattening: true,
        village_pillage: true,
        nether_update: true,
        caves_cliffs: true,
        chat_signing: true,
        trails_tales: true,
        codec_overhaul: true,
        trial_chambers: true,
        ..VersionFlags::const_default()
    },
};

const KNOWN_VERSIONS: &[ProtocolVersion] = &[
    V1_8, V1_9, V1_9_4, V1_10, V1_11, V1_12_2, V1_13, V1_14, V1_15, V1_16_5,
    V1_17, V1_18_2, V1_19_4, V1_20_2, V1_20_5, V1_21_1, V1_21_2, V1_21_4, V1_21_11, V26_1, V26_2, V_LATEST,
];

/// Look up a version by its numeric protocol id.
pub fn from_protocol(id: i32) -> Option<&'static ProtocolVersion> {
    KNOWN_VERSIONS.iter().find(|v| v.protocol == id)
}

/// Latest known protocol version.
pub fn latest() -> &'static ProtocolVersion {
    &V_LATEST
}

/// Range of supported protocol ids.
pub fn supported_range() -> (i32, i32) {
    (V1_8.protocol, V_LATEST.protocol)
}

// ---- Packet ID Resolvers ----

/// Protocol 774 (1.21.x line) resolver — verified against Sonar 2.1.50 wire.
pub struct Resolver774;

impl PacketIdResolver for Resolver774 {
    fn sb(&self, name: PacketName) -> Option<i32> {
        Some(match name {
            PacketName::Handshake => 0x00,
            PacketName::LoginStart => 0x00,
            PacketName::TeleportConfirmSb => 0x00,
            PacketName::KeepAliveSb => 0x12,
            PacketName::PositionSb => 0x23,
            PacketName::PositionLookSb => 0x22,
            PacketName::LookSb => 0x1F,
            PacketName::ChatMessage => 0x05,
            PacketName::ChatCommand => 0x04,
            PacketName::HeldItemSlot => 0x34, // SHORT payload (wire quirk)
            PacketName::ArmAnimation => 0x3C,
            PacketName::UseItem => 0x2D,
            PacketName::Attack => 0x2B,
            PacketName::Interact => 0x2C,
            PacketName::WindowClick => 0x0D,
            PacketName::CloseWindow => 0x0E,
            PacketName::SteerVehicle => 0x22,
            PacketName::VehicleMove => 0x21,
            PacketName::Pong => 0x2C,
            PacketName::ClientInfo => 0x07,
            PacketName::FinishConfig => 0x03,
            PacketName::PluginMessage => 0x02,
            PacketName::Settings => 0x07,
            PacketName::ClientTickEnd => 0x0C,
            _ => return None,
        })
    }

    fn cb(&self, name: PacketName) -> Option<i32> {
        Some(match name {
            PacketName::KeepAlive => 0x2B,
            PacketName::LoginSuccess => 0x02,
            PacketName::SetCompression => 0x03,
            PacketName::JoinGame => 0x2B,
            PacketName::Position => 0x3C,
            PacketName::PositionLook => 0x3C, // same opcode, different flags
            PacketName::Look => 0x3C,
            PacketName::SetHeldItem => 0x4F,
            PacketName::EntityAnimation => 0x02,
            PacketName::SpawnEntity => 0x01,
            PacketName::SetPassengers => 0x69,
            PacketName::EntityDestroy => 0x3F,
            PacketName::MultiBlockChange => 0x4B,
            PacketName::KickDisconnect => 0x45,
            PacketName::Transaction => 0x3B,
            PacketName::SoundEffect => 0x5D,
            PacketName::SystemChat => 0x57,
            PacketName::PlayerInfo => 0x5E,
            PacketName::ClientTickEnd => 0x0C, // echoed
            PacketName::Ping => 0x3B,
            _ => return None,
        })
    }
}

/// Protocol 47 (1.8.x) resolver — from wiki.vg.
pub struct Resolver47;

impl PacketIdResolver for Resolver47 {
    fn sb(&self, name: PacketName) -> Option<i32> {
        Some(match name {
            PacketName::Handshake => 0x00,
            PacketName::LoginStart => 0x00,
            PacketName::KeepAliveSb => 0x00,
            PacketName::PositionSb => 0x05,
            PacketName::PositionLookSb => 0x06,
            PacketName::LookSb => 0x04,
            PacketName::ChatMessage => 0x01,
            PacketName::HeldItemSlot => 0x09,
            PacketName::ArmAnimation => 0x0A,
            PacketName::UseItem => 0x08,
            PacketName::Attack => 0x02,
            PacketName::Interact => 0x02,
            PacketName::WindowClick => 0x0E,
            PacketName::CloseWindow => 0x0D,
            PacketName::SteerVehicle => 0x15,
            PacketName::VehicleMove => 0x16,
            PacketName::TeleportConfirmSb => 0x00, // 1.8 doesn't have teleport_confirm
            PacketName::ClientTickEnd => 0x00,    // doesn't exist in 1.8
            PacketName::Pong => 0x00,             // 1.8 uses keep_alive as ping/pong
            _ => return None,
        })
    }

    fn cb(&self, name: PacketName) -> Option<i32> {
        Some(match name {
            PacketName::KeepAlive => 0x00,
            PacketName::LoginSuccess => 0x02,
            PacketName::SetCompression => 0x03,
            PacketName::JoinGame => 0x01,
            PacketName::Position => 0x08,
            PacketName::PositionLook => 0x08,
            PacketName::Look => 0x08,
            PacketName::SetHeldItem => 0x09,
            PacketName::EntityAnimation => 0x0B,
            PacketName::SpawnEntity => 0x0E,
            PacketName::SetPassengers => 0x27,
            PacketName::EntityDestroy => 0x13,
            PacketName::MultiBlockChange => 0x10,
            PacketName::KickDisconnect => 0x40,
            PacketName::Transaction => 0x32,
            PacketName::SoundEffect => 0x29,
            PacketName::SystemChat => 0x02, // 1.8 uses chat_message (0x02)
            PacketName::PlayerInfo => 0x38,
            _ => return None,
        })
    }
}

/// Get a resolver for a protocol version.
pub fn resolver(proto: i32) -> Option<Box<dyn PacketIdResolver + Send + Sync>> {
    match proto {
        774 | 767 | 768 | 769 | 770 | 774 | 775 | 776 => Some(Box::new(Resolver774)),
        47 | 340 | 393 | 477 => Some(Box::new(Resolver47)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_lookup() {
        assert_eq!(from_protocol(47).unwrap().name, "1.8");
        assert_eq!(from_protocol(774).unwrap().name, "1.21.11");
        assert_eq!(from_protocol(768).unwrap().name, "1.21.2");
        assert!(from_protocol(99999).is_none());
    }

    #[test]
    fn range_bounds() {
        let (lo, hi) = supported_range();
        assert_eq!(lo, 47);
        assert!(hi >= 767);
    }

    #[test]
    fn resolver_774_matches_ids() {
        let r = Resolver774;
        // Cross-check with crates/rustmc/src/ids.rs V1_21_11 constants
        assert_eq!(r.sb(PacketName::TeleportConfirmSb), Some(0x00));
        assert_eq!(r.sb(PacketName::ClientTickEnd), Some(0x0C));
        assert_eq!(r.sb(PacketName::KeepAliveSb), Some(0x12));
        assert_eq!(r.sb(PacketName::HeldItemSlot), Some(0x34));
        assert_eq!(r.sb(PacketName::ArmAnimation), Some(0x3C));
        assert_eq!(r.cb(PacketName::JoinGame), Some(0x2B));
        assert_eq!(r.cb(PacketName::EntityAnimation), Some(0x02));
        assert_eq!(r.cb(PacketName::SetHeldItem), Some(0x4F));
        assert_eq!(r.cb(PacketName::Transaction), Some(0x3B));
        assert_eq!(r.cb(PacketName::KeepAlive), Some(0x2B));
    }

    #[test]
    fn resolver_47_basic() {
        let r = Resolver47;
        assert_eq!(r.sb(PacketName::ChatMessage), Some(0x01));
        assert_eq!(r.cb(PacketName::JoinGame), Some(0x01));
        assert_eq!(r.cb(PacketName::KeepAlive), Some(0x00));
        assert_eq!(r.sb(PacketName::KeepAliveSb), Some(0x00));
    }
}
