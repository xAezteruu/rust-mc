//! Mineflayer-style bot API for Minecraft.
//!
//! ```no_run
//! use rustmc::Bot;
//!
//! #[tokio::main]
//! async fn main() {
//!     let mut bot = Bot::builder()
//!         .host("voltraz.xyz")
//!         .port(25565)
//!         .username("RustTeru")
//!         .protocol(774)
//!         .build();
//!     bot.connect().await.unwrap();
//! }
//! ```

pub mod cli;
pub mod client;
pub mod chat;
pub mod combat;
pub mod ids;
pub mod inventory;
pub mod manager;
pub mod movement;
pub mod tui;

pub use client::{Bot, BotBuilder};
