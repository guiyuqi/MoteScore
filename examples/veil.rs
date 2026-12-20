use anyhow::Result;
use mcfx::skill::{Skill, veil::*};
use std::{fs, path::Path};
fn main() -> Result<()> {
    let root = Path::new("examples/veil");
    fs::create_dir_all(root)?;
    for (i, id) in PATTERNS.iter().enumerate() {
        fs::write(
            root.join(format!("{id}.mcfx.json")),
            serde_json::to_vec_pretty(&pattern(i))?,
        )?;
    }
    for d in (0..5)
        .flat_map(|i| (0..3).map(move |v| Skill::veil(i, v)))
        .chain([proof()])
    {
        let b = serde_json::to_vec_pretty(&d)?;
        let plan = Skill::parse(&b)?.resolve(None)?;
        let v = plan.simulate()?.playback.stats;
        let q = &v["quality"];
        println!(
            "{} {} cmds {} req peak {}/{} min {}/{} lost {} hits {} reduced {}",
            d.id,
            v["particle_commands"],
            v["requested_particles"],
            v["peak_sites"],
            v["peak_requested"],
            q["minimum_commands"],
            q["minimum_requests"],
            v["dropped_sites"],
            v["area_hits"],
            q["reduced_sites"]
        );
        fs::write(root.join(format!("{}.skill.json", d.id)), b)?;
    }
    Ok(())
}
