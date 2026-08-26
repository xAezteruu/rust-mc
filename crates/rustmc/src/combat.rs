//! Combat: attack, swing, entity targeting.

use protocol::varint::write_varint;

use crate::client::Bot;
use crate::ids::Ids;
use crate::movement::Position;

/// Known entity for combat.
#[derive(Debug, Clone)]
pub struct Entity {
    pub id: i32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Health if known (from metadata), else None.
    pub health: Option<f32>,
}

impl Entity {
    pub fn dist(&self, p: &Position) -> f64 {
        ((self.x - p.x).powi(2) + (self.y - p.y).powi(2) + (self.z - p.z).powi(2)).sqrt()
    }

    /// Eye height approx per type — mobs ~1.62, players 1.62.
    pub fn eye_y(&self) -> f64 {
        self.y + 1.62
    }
}

/// Swing arm (serverbound arm_animation).
pub async fn swing(bot: &mut Bot, ids: &Ids) -> std::io::Result<()> {
    let mut b = Vec::new();
    write_varint(&mut b, 0); // main hand
    bot.send_raw(ids.arm_animation, &b).await
}

/// Interact/attack an entity (serverbound interact).
///
/// `attack` = true sends attack (type 1); false = interact (type 0).
/// 1.21.x layout: varint entity_id, varint type, [float x,y,z if type=0],
/// varint sneaking flag.
pub async fn attack(
    bot: &mut Bot,
    ids: &Ids,
    entity_id: i32,
    attack: bool,
) -> std::io::Result<()> {
    let mut b = Vec::new();
    write_varint(&mut b, entity_id);
    write_varint(&mut b, if attack { 1 } else { 0 });
    write_varint(&mut b, 0); // sneaking = false
    bot.send_raw(ids.interact, &b).await
}

/// Full attack sequence: look at target + swing + attack packet.
/// MC servers require look-at before hit; call in a loop with tick timing.
pub async fn hit(
    bot: &mut Bot,
    ids: &Ids,
    pos: &mut Position,
    target: &Entity,
) -> std::io::Result<()> {
    // aim at target chest
    pos.look_at(target.x, target.eye_y(), target.z);
    pos.set_look(bot, ids).await?;
    swing(bot, ids).await?;
    attack(bot, ids, target.id, true).await
}

/// Pick nearest entity within range from a list.
pub fn nearest<'a>(pos: &Position, list: &'a [Entity], max_dist: f64) -> Option<&'a Entity> {
    list.iter()
        .filter(|e| e.dist(pos) <= max_dist)
        .min_by(|a, b| {
            a.dist(pos)
                .partial_cmp(&b.dist(pos))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}
