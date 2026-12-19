//! Regenerate the editable lessons, individual casts and ten-cast rehearsal.
use anyhow::Result;
use mcfx::practice::{HUNT_IDS, Recipe, hunt};
use std::{fs, path::Path};
fn main() -> Result<()> {
    let dir = Path::new("examples/hunt");
    fs::create_dir_all(dir)?;
    for (i, id) in HUNT_IDS.iter().enumerate() {
        let r = Recipe::hunt(i);
        let (b, lib) = r.battle(false)?;
        let (scene, sources) = &lib[*id];
        fs::write(
            dir.join(format!("{id}.practice.json")),
            serde_json::to_vec_pretty(&r)?,
        )?;
        fs::write(dir.join(format!("{id}.mcfx.json")), &sources[*id].bytes)?;
        fs::write(
            dir.join(format!("{id}.scene.json")),
            scene.document_bytes()?,
        )?;
        fs::write(
            dir.join(format!("{id}.battle.json")),
            serde_json::to_vec_pretty(&b)?,
        )?;
    }
    let (doc, lib) = hunt()?;
    fs::write(
        dir.join("hunt.battle.json"),
        serde_json::to_vec_pretty(&doc)?,
    )?;
    let run = doc.simulate(&lib, None)?;
    println!("{} {:?}", run.summary, run.rows[30].callbacks);
    Ok(())
}
