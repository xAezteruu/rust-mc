//! Chat: send/receive, parse chat components.

use protocol::varint::{read_string, write_varint, write_string};

use crate::client::Bot;
use crate::ids::Ids;

/// A parsed chat message.
#[derive(Debug, Clone)]
pub struct ChatMsg {
    /// Raw JSON component string.
    pub raw: String,
    /// Plain-text rendering.
    pub text: String,
    /// Sender name if "<Name> msg" format.
    pub sender: Option<String>,
}

impl ChatMsg {
    /// Parse chat packet payload into ChatMsg.
    pub fn parse(payload: &[u8]) -> std::io::Result<ChatMsg> {
        let (json, _) = read_string(payload).map_err(std::io::Error::other)?;
        let text = strip_json(&json);
        let sender = extract_sender(&text);
        Ok(ChatMsg {
            raw: json.to_string(),
            text,
            sender,
        })
    }
}

/// Send a chat message (serverbound chat_message).
pub async fn send(bot: &mut Bot, ids: &Ids, msg: &str) -> std::io::Result<()> {
    let mut b = Vec::new();
    write_string(&mut b, msg);
    write_varint(&mut b, 0); // timestamp (seconds, 0 = now)
    write_varint(&mut b, 0); // salt
    write_varint(&mut b, 0); // signature length (0 = unsigned)
    bot.send_raw(ids.chat_message, &b).await
}

fn strip_json(json: &str) -> String {
    if let Some(i) = json.find("\"text\":") {
        let rest = &json[i + 7..];
        if let Some(q) = rest.find('"') {
            let end = rest[q + 1..]
                .find('"')
                .map(|e| q + 1 + e)
                .unwrap_or(rest.len());
            return rest[q + 1..end].to_string();
        }
    }
    json.to_string()
}

fn extract_sender(text: &str) -> Option<String> {
    let t = text.trim();
    if t.starts_with('<') {
        t.find('>').map(|end| t[1..end].to_string())
    } else {
        None
    }
}
