//! Fetches a GIF from a Tenor share link: `cargo run -p sealscreen-cloud --example tenor_fetch -- <link>`.
fn main() {
    let link = std::env::args().nth(1).expect("link do Tenor");
    let start = std::time::Instant::now();
    match sealscreen_cloud::media::fetch_gif(&link) {
        Ok(bytes) => println!("ok: {} bytes em {:?}", bytes.len(), start.elapsed()),
        Err(error) => println!("erro: {error:#}"),
    }
}
