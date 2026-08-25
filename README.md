# rust-mc

Mineflayer-style Minecraft bot library, in Rust. No engine, no external protocol
crates — only `flate2` for zlib.

```
crates/
  protocol/      varint/varlong, strings, packet framing + zlib
  rustmc/        Bot API (connect, login, config, play-state I/O)
  rustmc-sonar/  Sonar anti-bot bypass module (gravity / protocol / vehicle)
examples/
sonar/           reverse-engineering notes and fixtures
```

## Status

- [x] Protocol framing (varint, string, compression) — tested
- [x] Login → configuration → play flow (`Bot::connect`)
- [x] Sonar bypass core: gravity model, platform decoder, vehicle state machine — tested
- [ ] Full async verification driver wiring the state machines to the wire
- [ ] Chunk decoding, chat, movement

## Example

```no_run
use rustmc::Bot;

#[tokio::main]
async fn main() {
    let mut bot = Bot::builder()
        .host("voltraz.xyz")
        .port(25565)
        .username("RustTeru")
        .protocol(774)
        .build();
    let events = bot.connect().await.unwrap();
    println!("{events:?}");
}
```

## Build

```sh
cargo build --release
cargo test --release
```
