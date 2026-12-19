use anyhow::Result;
use mcfx::flight::{Flight, IDS};
use std::{fs, path::Path};
fn main() -> Result<()> {
    let dir = Path::new("examples/volley");
    fs::create_dir_all(dir)?;
    for doc in (0..IDS.len())
        .map(Flight::preset)
        .chain([Flight::group(6, false)])
        .chain([1, 4, 8, 16].map(|n| Flight::group(n, true)))
    {
        let bytes = serde_json::to_vec_pretty(&doc)?;
        fs::write(dir.join(format!("{}.flight.json", doc.id)), bytes)?;
        let run = doc.simulate()?;
        println!(
            "{} {} {} {}",
            doc.id, run.stats["events"], run.stats["particle_commands"], run.stats["probes"]
        );
    }
    Ok(())
}
