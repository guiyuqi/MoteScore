use anyhow::Result;
use mcfx::skill::{Skill, shade::*};
use std::{fs, path::Path};
fn main() -> Result<()> {
    let root = Path::new("examples/shade");
    fs::create_dir_all(root)?;
    for i in 0..4 {
        fs::write(
            root.join(format!("{}.mcfx.json", PATTERNS[i])),
            serde_json::to_vec_pretty(&pattern(i))?,
        )?;
        fs::write(
            root.join(format!("{}.style.json", THEMES[i])),
            serde_json::to_vec_pretty(&theme(i))?,
        )?;
    }
    for (i, id) in IDS.iter().enumerate() {
        let s = Skill::shade(i);
        let b = serde_json::to_vec_pretty(&s)?;
        let plan = Skill::parse(&b)?.resolve(None)?;
        let v = plan.simulate()?.playback.stats;
        println!(
            "{id} {} commands {} requested {} hits {} peak",
            v["particle_commands"], v["requested_particles"], v["area_hits"], v["peak_sites"]
        );
        fs::write(root.join(format!("{id}.skill.json")), b)?;
    }
    Ok(())
}
