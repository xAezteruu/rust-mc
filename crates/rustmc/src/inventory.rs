//! Inventory: window click, slot management, item serialization.

use protocol::varint::{read_string, write_string, write_varint};

use crate::client::Bot;
use crate::ids::Ids;

/// Parsed item from inventory slot.
#[derive(Debug, Clone, Default)]
pub struct Item {
    /// Item count (1-64). 0 = empty slot.
    pub count: i32,
    /// Item component data (1.20.5+ data components replace NBT).
    /// For <1.20.5 this is legacy NBT tag.
    pub components: Vec<u8>,
}

impl Item {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Inventory state for a single window.
#[derive(Debug, Default)]
pub struct Window {
    pub id: i32,
    pub items: Vec<Item>,
    pub title: String,
    pub state_id: i32,
}

impl Window {
    pub fn new(id: i32, title: &str, slots: usize) -> Self {
        Self {
            id,
            items: vec![Item::empty(); slots],
            title: title.to_string(),
            state_id: 0,
        }
    }

    pub fn get(&self, slot: u16) -> Option<&Item> {
        self.items.get(slot as usize)
    }

    pub fn set(&mut self, slot: u16, item: Item) {
        if let Some(s) = self.items.get_mut(slot as usize) {
            *s = item;
        }
    }
}

/// Click types for window_click packet.
#[derive(Debug, Clone, Copy)]
pub enum ClickType {
    Left = 0,
    Right = 1,
    Middle = 2,
    DoubleClick = 3,
    Drop = 4,
    ShiftLeft = 5,
    ShiftRight = 6,
    NumberKey = 7,
}

/// Send a window click (serverbound).
///
/// Layout (1.21.x):
///   byte: window_id
///   varint: state_id
///   short: slot
///   byte: button (ClickType)
///   varint: mode (0=click, 1=shift-click, 2=number key, 3=creative, 4=drop)
///   array of items: carried_item (varint count + item data)
///   array of items: changed_slots (varint count + slot + item)
pub async fn window_click(
    bot: &mut Bot,
    ids: &Ids,
    window_id: i32,
    state_id: i32,
    slot: i16,
    button: ClickType,
    mode: i32,
    carried: &Item,
    changed: &[(i16, Item)],
) -> std::io::Result<()> {
    let mut b = Vec::new();
    b.push(window_id as u8);
    // state_id: varint
    {
        let mut tmp = Vec::new();
        write_varint(&mut tmp, state_id);
        b.extend_from_slice(&tmp);
    }
    // slot: short
    b.extend_from_slice(&slot.to_be_bytes());
    // button: byte
    b.push(button as u8);
    // mode: varint
    {
        let mut tmp = Vec::new();
        write_varint(&mut tmp, mode);
        b.extend_from_slice(&tmp);
    }
    // carried item
    write_item(&mut b, carried)?;
    // changed slots
    {
        let mut tmp = Vec::new();
        write_varint(&mut tmp, changed.len() as i32);
        b.extend_from_slice(&tmp);
        for (s, item) in changed {
            let mut stmp = Vec::new();
            write_varint(&mut stmp, *s as i32);
            b.extend_from_slice(&stmp);
            write_item(&mut b, item)?;
        }
    }
    bot.send_raw(ids.window_click, &b).await
}

/// Close window (serverbound close_window).
pub async fn close_window(bot: &mut Bot, ids: &Ids, window_id: i32) -> std::io::Result<()> {
    let mut b = Vec::new();
    b.push(window_id as u8);
    bot.send_raw(ids.close_window, &b).await
}

/// Write item to buffer (1.20.5+ format).
fn write_item(b: &mut Vec<u8>, item: &Item) -> std::io::Result<()> {
    if item.is_empty() {
        // empty: varint 0
        let mut tmp = Vec::new();
        write_varint(&mut tmp, 0);
        b.extend_from_slice(&tmp);
        return Ok(());
    }
    // 1.20.5+: varint count, then item_id (varint), then components
    let mut tmp = Vec::new();
    write_varint(&mut tmp, item.count);
    b.extend_from_slice(&tmp);
    // item_id: varint (0 = air/empty, but we already handled empty above)
    // For now, placeholder — real impl needs item registry
    write_varint(b, 1); // diamond (placeholder)
    // components: byte array
    write_string(b, &String::from_utf8_lossy(&item.components));
    Ok(())
}

/// Parse item from packet (1.20.5+ format).
pub fn read_item(b: &[u8]) -> std::io::Result<(Item, usize)> {
    use protocol::varint::read_varint;
    let (count, mut off) = read_varint(b).map_err(std::io::Error::other)?;
    if count == 0 {
        return Ok((Item::empty(), off));
    }
    let (item_id, used) = read_varint(&b[off..]).map_err(std::io::Error::other)?;
    off += used;
    let _ = item_id;
    // components: string (simplified)
    let (components, used) = read_string(&b[off..]).map_err(std::io::Error::other)?;
    off += used;
    Ok((
        Item {
            count,
            components: components.as_bytes().to_vec(),
        },
        off,
    ))
}