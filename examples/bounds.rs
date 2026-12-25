use anyhow::Result;
use mcfx::{accord::Policy, trial::Trial};
use std::{fs, path::Path};
fn main() -> Result<()> {
    let root = Path::new("examples/bounds");
    fs::create_dir_all(root)?;
    fs::write(
        root.join("bref.trial.json"),
        serde_json::to_vec_pretty(&Trial::bounds_reference(false))?,
    )?;
    fs::write(
        root.join("bcalf.trial.json"),
        serde_json::to_vec_pretty(&Trial::bounds_reference(true))?,
    )?;
    for i in 0..5 {
        for mode in Policy::ALL {
            let d = Trial::bounds(i, mode);
            let p = d.resolve(None)?;
            let s = p.score.simulate().playback.stats;
            let b = p.battle.unwrap();
            println!(
                "{} {}t {} cmd peak {}/{} min {}/{} miss {} tests {} hits {} fly {} outcomes {:?} {} signals {} events",
                d.id,
                p.score.duration,
                s["particle_commands"],
                s["peak_sites"],
                s["peak_requested"],
                s["minimum_commands"],
                s["minimum_requests"],
                s["first_missing"],
                s["area_tests"],
                s["area_hits"],
                s["hits"],
                b.receipts.iter().map(|v| v.result).collect::<Vec<_>>(),
                b.trace.len(),
                b.events.len()
            );
            fs::write(
                root.join(format!("{}.trial.json", d.id)),
                serde_json::to_vec_pretty(&d)?,
            )?;
        }
    }
    Ok(())
}
