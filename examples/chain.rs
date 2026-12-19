use anyhow::Result;
use mcfx::flight::Flight;
use std::{fs, path::Path};
fn main() -> Result<()> {
    let dir = Path::new("examples/chain");
    fs::create_dir_all(dir)?;
    for doc in (0..6).map(Flight::chain_demo).chain([
        Flight::chain_group(6, false),
        Flight::chain_group(8, true),
        Flight::chain_group(16, true),
    ]) {
        let bytes = serde_json::to_vec_pretty(&doc)?;
        let run = Flight::parse(&bytes)?.simulate()?;
        println!("{} {}", doc.id, run.stats);
        fs::write(dir.join(format!("{}.flight.json", doc.id)), bytes)?;
    }
    Ok(())
}
