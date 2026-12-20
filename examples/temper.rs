use anyhow::Result;
use mcfx::skill::{Skill, temper::IDS};
use std::{fs, path::Path};
fn main() -> Result<()> {
    let dir = Path::new("examples/temper");
    fs::create_dir_all(dir)?;
    fs::write(
        dir.join("txarc.mcfx.json"),
        serde_json::to_vec_pretty(&mcfx::skill::temper::blade())?,
    )?;
    for (i, id) in IDS.iter().enumerate() {
        let doc = Skill::temper(i);
        let bytes = serde_json::to_vec_pretty(&doc)?;
        let run = Skill::parse(&bytes)?.resolve(None)?.simulate()?;
        let s = &run.playback.stats;
        println!(
            "{} tests {} accepted {} repeat {} outside {} height {} particles {}",
            id,
            s["area_tests"],
            s["area_hits"],
            s["area_repeat"],
            s["area_outside"],
            s["area_height"],
            s["particle_commands"]
        );
        fs::write(dir.join(format!("{id}.skill.json")), bytes)?;
    }
    Ok(())
}
