use anyhow::Result;
use mcfx::skill::Skill;
use std::{fs, path::Path};
fn main() -> Result<()> {
    let dir = Path::new("examples/seal");
    fs::create_dir_all(dir)?;
    for k in 0..5 {
        let doc = Skill::frost(k);
        let bytes = serde_json::to_vec_pretty(&doc)?;
        let run = Skill::parse(&bytes)?.resolve(None)?.simulate()?;
        let s = &run.playback.stats;
        println!(
            "{} {:?} hits {} zones {} peak {} commands {}",
            doc.id,
            run.occurrences
                .iter()
                .filter(|o| o.slot == 0)
                .map(|o| o.start)
                .collect::<Vec<_>>(),
            s["hits"],
            s["zones"],
            s["peak_sites"],
            s["particle_commands"]
        );
        fs::write(dir.join(format!("{}.skill.json", doc.id)), bytes)?;
    }
    Ok(())
}
