use anyhow::{Context, Result};
use mcfx::effect::Effect;
use serde_json::Value;
pub fn source(id: &str) -> Result<Value> {
    let doc: Value = serde_json::from_slice(&std::fs::read(format!("examples/{id}.mcfx.json"))?)?;
    assert_eq!(doc["id"], id);
    Ok(doc)
}

pub fn check(doc: &Value, duration: u32, peak: usize, total: usize, limit: u64) -> Result<Effect> {
    let id = doc["id"].as_str().unwrap();
    let fx = Effect::parse(&serde_json::to_vec(doc)?)?;
    assert_eq!(doc["timeline"]["duration_ticks"], duration);
    let r = fx.cadence_report().context("missing cadence analysis")?;
    assert!(r.warning.is_empty(), "{id} {}", r.warning);
    assert_eq!((r.before.peak, r.before.total), (peak, total));
    assert_eq!((r.after.peak, r.after.total), (peak, total));
    let life = fx.lifetime_range().context("missing lifetime")?;
    assert_eq!(r.after.alive, life.expected);
    assert_eq!(r.alive_limit, limit);
    assert!(life.upper <= limit, "{id} {life:?}");
    // Seek backwards to catch stale brush, sweep or wind state.
    let mut count = (0, 0);
    for t in (0..duration).rev() {
        let frame = fx.frame(t)?;
        count.0 = count.0.max(frame.len());
        count.1 += frame.len();
        for layer in &r.layers {
            assert_eq!(
                frame.iter().filter(|s| s.emitter == layer.id).count(),
                layer.frames[t as usize].after as usize,
                "{id} {} t={t}",
                layer.id
            );
        }
    }
    assert_eq!(count, (peak, total));
    for layer in &r.layers {
        assert!(
            layer
                .screen
                .as_ref()
                .context("missing screen profile")?
                .warning
                .is_empty()
        );
    }
    Ok(fx)
}
