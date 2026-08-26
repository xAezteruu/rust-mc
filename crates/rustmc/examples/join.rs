use rustmc::Bot;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut bot = Bot::builder()
        .host("127.0.0.1")
        .port(25565)
        .username("RustTeru")
        .protocol(774)
        .build();

    let events = bot.connect().await?;
    for e in &events {
        println!("{e:?}");
    }

    // play-state loop: print packet ids as they arrive
    while let Some((pid, d)) = bot.recv().await? {
        println!("pkt {pid:#04x} len={}", d.len());
    }
    Ok(())
}
