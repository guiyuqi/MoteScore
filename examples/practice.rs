//! Regenerate the editable starters from the exact same recipes as Studio.
use anyhow::Result;
use mcfx::practice::{IDS, Recipe, training};
use std::{fs, path::Path};

fn main() -> Result<()> {
    let dir = Path::new("examples/practice");
    fs::create_dir_all(dir)?;
    for (i, id) in IDS.iter().enumerate() {
        let recipe = Recipe::preset(i);
        let (b, lib) = recipe.battle(false)?;
        let (scene, sources) = &lib[*id];
        fs::write(
            dir.join(format!("{id}.practice.json")),
            serde_json::to_vec_pretty(&recipe)?,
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
        let r = b.simulate(&lib, None)?;
        println!("{id} {}", r.summary["particle_commands"]);
    }
    let (b, lib) = training()?;
    fs::write(
        dir.join("training.battle.json"),
        serde_json::to_vec_pretty(&b)?,
    )?;
    let r = b.simulate(&lib, None)?;
    println!(
        "training {} {}",
        r.summary["particle_commands"], r.summary["missed_frames"]
    );
    Ok(())
}
