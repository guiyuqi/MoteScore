//! cargo run --example visual -- examples/dianbo.mcfx.json 128 132 147
use anyhow::{Context, Result};
use mcfx::effect::{Effect, focus::Program};
use serde_json::{Value, json};
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let first = args.next().context(
        "visual <path.mcfx.json> [ticks...] or visual --vision <paths...> or visual --guide emitter binding group <paths...>",
    )?;
    if first == "--vision" {
        let mut out = json!({});
        for path in args {
            let bytes = std::fs::read(&path)?;
            let mut doc: Value = serde_json::from_slice(&bytes)?;
            // Compare an opt-out source with the same measurement window
            // without enabling grading in its saved document or data pack.
            if doc.get("vision").is_none() {
                doc["vision"] = json!({"history":36});
            }
            let e = Effect::parse(&serde_json::to_vec(&doc)?)?;
            let id = doc["id"].as_str().context("id")?;
            anyhow::ensure!(out.get(id).is_none(), "duplicate id {id}");
            out[id] = json!({"sha256":mcfx::pack::hash(&bytes),"peak":e.counts.peak,"total":e.counts.total,"report":e.vision_report().context("vision")?});
        }
        anyhow::ensure!(out != json!({}), "--vision requires at least one source");
        println!("{}", serde_json::to_string(&out)?);
        return Ok(());
    }
    if first == "--guide" {
        return distances(args);
    }
    let bytes = std::fs::read(first)?;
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

// Export the same continuous minima used in the 3D inspector. This is model
// geometry in blocks, kept separate from screenshots and particle packets.
fn distances(mut args: impl Iterator<Item = String>) -> Result<()> {
    let emitter = args.next().context("emitter")?.parse()?;
    let binding = args.next().context("binding")?.parse()?;
    let group = args.next().context("group")?.parse()?;
    let mut out = serde_json::Map::new();
    for path in args {
        let bytes = std::fs::read(&path)?;
        let doc: Value = serde_json::from_slice(&bytes)?;
        let id = doc["id"].as_str().context("id")?;
        let e = Effect::parse(&bytes)?;
        let r = e
            .guidance_report(emitter, binding, group)
            .context("group has no active members")?;
        anyhow::ensure!(
            !r.limited && !out.contains_key(id) && r.before.len() == r.after.len(),
            "incomplete or duplicate group {id}"
        );
        let mut ticks = Vec::new();
        for (a, b) in r.before.iter().zip(&r.after) {
            anyhow::ensure!(a.tick == b.tick, "encounter clock mismatch");
            let mm = |x: f64| (x * 1000.).round() as u64;
            ticks.push(json!([
                a.tick,
                mm(a.distance),
                mm(b.distance),
                a.locked,
                b.locked
            ]));
        }
        out.insert(
            id.into(),
            json!({"sha256":mcfx::pack::hash(&bytes),"start":r.start,"clearance":r.clearance,
            "members":r.tracks.len(),"ticks":ticks}),
        );
    }
    anyhow::ensure!(!out.is_empty(), "provide one or more effect paths");
    println!("{}", serde_json::to_string(&out)?);
    Ok(())
}
