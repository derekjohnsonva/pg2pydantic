#[tokio::main]
async fn main() {
    if let Err(e) = pg2pydantic::run().await {
        eprintln!("Error: {e:#}");
        std::process::exit(1);
    }
}
