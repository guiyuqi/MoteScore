use anyhow::Result;
use mcfx::{accord::Policy, trial::Trial};
use std::{fs, path::Path};
fn main() -> Result<()> {
    let root = Path::new("examples/trial");
    fs::create_dir_all(root)?;
    for i in 0..5 {
        for mode in Policy::ALL {
            let s = Trial::demo(i, mode);
            let bytes = serde_json::to_vec_pretty(&s)?;
            let p = Trial::parse(&bytes)?.resolve(None)?;
            let p = p.score;
            let v = p.simulate().playback.stats;
            println!(
                "{} {}t {} cmd {} req peak {}/{} min {}/{} missing {} tests {} hits {} fly {} {}",
                s.id,
                p.duration,
                v["particle_commands"],
                v["requested_particles"],
                v["peak_sites"],
                v["peak_requested"],
                v["minimum_commands"],
                v["minimum_requests"],
                v["first_missing"],
                v["area_tests"],
                v["area_hits"],
                v["hits"],
                p.strategy()
            );
            fs::write(root.join(format!("{}.trial.json", s.id)), bytes)?;
        }
    }
    Ok(())
}
