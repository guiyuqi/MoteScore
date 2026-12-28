//! Regenerate the reference centerlines for comparison against Observer frames.
//! Sampling the authored spine avoids favoring any of the three emission schemes.
use anyhow::{Result, ensure};
use mcfx::effect::{Effect, stroke::Stroke};
use serde_json::{Value, json};
use std::io;

fn main() -> Result<()> {
    let mut out = json!({});
    for (name, source, ticks, n) in [
        ("lan_a", "lan70", vec![200, 212, 225, 241, 255], 420),
        ("dian_c", "dian_c", (130..=273).collect::<Vec<u32>>(), 256),
    ] {
        let bytes = std::fs::read(format!("examples/{source}.mcfx.json"))?;
        let effect = Effect::parse(&bytes)?;
        let doc: Value = serde_json::from_slice(&bytes)?;
        let mut layers = vec![];
        for l in doc["emitters"].as_array().unwrap() {
            if l["source"]["kind"] != "ink_stroke" {
                continue;
            }
            let stroke: Stroke = serde_json::from_value(l["source"]["settings"].clone())?;
            layers.push((
                l["id"].as_str().unwrap(),
                stroke,
                l["schedule"]["end_tick"].as_u64().unwrap() as u32,
            ));
        }
        for t in ticks {
            let mut lines = vec![];
            for (id, stroke, end) in &layers {
                let w = &stroke.write;
                if t < w.start
                    || t >= *end
                    || ((w.fade + w.hold) > 0 && t >= w.start + w.duration + w.fade + w.hold)
                {
                    continue;
                }
                ensure!(
                    w.progress(t) >= 1.,
                    "use fully written strokes for comparison"
                );
                let map = effect.layer_map(id, t).unwrap();
                let points: Vec<_> = stroke
                    .centerline_at(t, n)
                    .into_iter()
                    .map(|p| map.point(p).map(|x| (x * 10000.).round() / 10000.))
                    .collect();
                ensure!(points.len() == n);
                lines.push(json!({"id":id,"points":points}));
            }
            out[name][t.to_string()] = json!(lines);
        }
    }
    serde_json::to_writer(io::stdout().lock(), &out)?;
    Ok(())
}
