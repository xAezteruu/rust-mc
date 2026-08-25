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

pub mod client;
pub mod ids;

pub use client::{Bot, BotBuilder};
