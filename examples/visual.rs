//! cargo run --example visual -- examples/dianbo.mcfx.json 128 132 147
use anyhow::{Context, Result};
use mcfx::effect::{Effect, focus::Program};
use serde_json::{Value, json};
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let bytes = std::fs::read(args.next().context("visual <path.mcfx.json> [ticks...]")?)?;
    let doc: Value = serde_json::from_slice(&bytes)?;
    let e = Effect::parse(&bytes)?;
    let mut out = json!({"id":doc["id"],"peak":e.counts.peak,"total":e.counts.total});
    if let Some(r) = e.simulation_report() {
        out["simulation"] = json!(r);
    }
    if let Some(surfaces) = doc["contacts"]["surfaces"].as_array() {
        for (i, s) in surfaces.iter().enumerate() {
            if let Some(stats) = e.surface_stats(i)
                && s.get("design").is_some()
            {
                out["surfaces"][s["id"].as_str().unwrap_or("surface")] = json!(stats);
            }
        }
    }
    if let Some(r) = e.contact_report() {
        out["contacts"] = json!(r);
    }
    if let Some(r) = e.focus_report() {
        let p: Program = serde_json::from_value(doc["focus"].clone())?;
        out["views"] = json!(p.views);
        out["analysis"] = json!(r);
    }
    for tick in args {
        let t = tick.parse()?;
        let mut centers = Vec::new();
        for layer in doc["emitters"].as_array().context("emitters")? {
            let id = layer["id"].as_str().context("id")?;
            if let Some(a) = e.accents(id, t) {
                for m in &a.members {
                    centers.push(json!({"emitter":id,"track":m.track,"birth":m.start,"position":m.pose.center}));
                }
            }
        }
        out["centers"][tick] = json!(centers);
    }
    println!("{}", serde_json::to_string(&out)?);
    Ok(())
}
