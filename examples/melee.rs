use anyhow::Result;
use mcfx::melee::{Melee, Policy};
use std::{fs, path::Path};
fn main() -> Result<()> {
    let dir = Path::new("examples/melee");
    fs::create_dir_all(dir)?;
    for i in 0..5 {
        for policy in Policy::ALL {
            let d = Melee::demo(i, policy);
            let bytes = serde_json::to_vec_pretty(&d)?;
            let p = Melee::parse(&bytes)?.resolve()?;
            let r = p.simulate()?;
            let s = &r.playback.stats;
            println!(
                "{} {}t active{} start{} hit{} combo{} wall{} lost{} {}cmd {}req peak {}/{} missing{} at{}",
                d.id,
                s["duration_ticks"],
                s["instances"],
                s["casts"],
                s["hits"],
                s["combos"],
                s["walls"],
                s["lost"],
                s["particle_commands"],
                s["requested_particles"],
                s["peak_sites"],
                s["peak_requested"],
                s["missing"],
                r.ticks
                    .iter()
                    .enumerate()
                    .max_by_key(|a| a.1.demand)
                    .unwrap()
                    .0
            );
            fs::write(dir.join(format!("{}.melee.json", d.id)), bytes)?;
        }
    }
    Ok(())
}
