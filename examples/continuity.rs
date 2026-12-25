//! Source-side contribution of the moving highlight. The screenshots are
//! separate observations and can include surviving dust from earlier ticks.
use anyhow::Result;
use mcfx::{effect::Effect, pack};
use serde_json::json;

fn main() -> Result<()> {
    let mut report = json!({});
    for (id, bytes) in [
        ("gilt", include_bytes!("gilt.mcfx.json").as_slice()),
        ("fleck", include_bytes!("fleck.mcfx.json").as_slice()),
        ("scales", include_bytes!("scales.mcfx.json").as_slice()),
        ("fan", include_bytes!("fan.mcfx.json").as_slice()),
        ("silk", include_bytes!("silk.mcfx.json").as_slice()),
        ("glow", include_bytes!("glow.mcfx.json").as_slice()),
        ("glint", include_bytes!("glint.mcfx.json").as_slice()),
        ("halo", include_bytes!("halo.mcfx.json").as_slice()),
    ] {
        let route = matches!(id, "fan" | "silk" | "gilt" | "fleck").then_some("path_1");
        let effect = Effect::parse(bytes)?;
        let scan = effect.continuity("surface_1", 3, route, 0.015, 5)?;
        report[id] = json!({"source":pack::hash(bytes), "route":route, "threshold":0.015,
           "counts":scan.counts, "gaps":scan.gaps, "tail":5, "estimated_gaps":scan.cloud_gaps});
    }
    println!("{report}");
    Ok(())
}
