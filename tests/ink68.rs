//! Art-direction checks for the editable ink drawings and the three
//! single-variable versions of the moving lanterns.
use anyhow::{Result, ensure};
use mcfx::effect::Effect;
use serde_json::{Value, json};
use std::fs;

fn bytes(id: &str) -> Result<Vec<u8>> {
    Ok(fs::read(format!("examples/{id}.mcfx.json"))?)
}
fn source(id: &str) -> Result<Value> {
    let mut doc: Value = serde_json::from_slice(&bytes(id)?)?;
    let d = doc.as_object_mut().unwrap();
    assert_eq!(d.remove("id").unwrap(), id);
    d.remove("label");
    Ok(doc)
}
#[test]
fn original_flow_and_single_variable_versions() -> Result<()> {
    let a = source("flow_a")?;
    let mut b = source("flow_b")?;
    let mut c = source("flow_c")?;
    assert_eq!(source("flow67")?, a);
    assert_eq!(c["vision"]["avoid"], true);
    c["vision"]["avoid"] = false.into();
    assert_eq!(b, c);
    b.as_object_mut().unwrap().remove("vision");
    assert_eq!(a, b);
    let e = Effect::parse(&bytes("flow_a")?)?;
    let b = Effect::parse(&bytes("flow_b")?)?;
    let c = Effect::parse(&bytes("flow_c")?)?;
    let plain = &b.vision_report().unwrap().before;
    let soft = &b.vision_report().unwrap().after;
    let clear = &c.vision_report().unwrap().after;
    assert!(plain.live > soft.live && soft.live > clear.live);
    assert!(plain.glow > soft.glow && soft.glow > clear.glow);
    assert!(clear.commands > plain.commands * 9 / 10);
    let risk = |v: &[f64]| v.iter().copied().fold(0., f64::max);
    assert!(risk(&soft.risk) > risk(&clear.risk));
    for t in 0..240 {
        let centers = |fx: &Effect| fx.spatial_frame(0, 2, 0, t).map(|s| s.centers);
        assert_eq!(centers(&e), centers(&b));
        assert_eq!(centers(&e), centers(&c));
    }
    Ok(())
}
#[test]
fn measured_sources_and_bounded_tail() -> Result<()> {
    let all: Value = serde_json::from_slice(&fs::read("examples/ink68.vision.json")?)?;
    for id in [
        "koi68", "solo68", "flow_a", "flow_b", "flow_c", "ember68", "trace68", "cross68",
    ] {
        let raw = bytes(id)?;
        let e = Effect::parse(&raw)?;
        let saved = &all[id];
        assert_eq!(saved["sha256"], mcfx::pack::hash(&raw));
        assert_eq!(saved["peak"], e.counts.peak);
        assert_eq!(saved["total"], e.counts.total);
        ensure!(
            e.counts.peak <= 90 && e.counts.total <= 11359,
            "{id} exceeds the reference budget"
        );
        let mut v: Value = serde_json::from_slice(&raw)?;
        if id == "flow_a" {
            v["vision"] = json!({"history":36});
        }
        let measured = Effect::parse(&serde_json::to_vec(&v)?)?;
        let r = measured.vision_report().unwrap();
        assert!(r.unmatched.is_empty());
        if id != "flow_a" {
            ensure!(
                r.after.commands < r.before.commands && r.after.glow < r.before.glow,
                "{id} must change both the delivered schedule and the afterglow"
            );
        }
        if matches!(id, "solo68" | "koi68") {
            assert!(r.after.over < 1e-6);
        }
        assert_eq!(r.views.len(), 4);
        let final_frame = r.frames.last().unwrap();
        if id.starts_with("flow_") {
            // The last original lantern birth can outlive the 36-tick window.
            assert!(r.truncated);
            assert!((0.0..0.02).contains(&final_frame.after.live));
        } else {
            assert_eq!(final_frame.after.live, 0.0);
        }
        assert_eq!(r.after.commands, e.counts.total);
        ensure!(saved["report"] == json!(r), "{id} stale prediction");
        for f in &r.frames {
            if f.tick < v["timeline"]["duration_ticks"].as_u64().unwrap() as u32 {
                assert_eq!(f.after.commands, e.frame(f.tick)?.len());
            } else {
                assert_eq!(f.after.commands, 0);
            }
        }
    }
    Ok(())
}
#[test]
fn paired_drawings_share_the_same_base_tracks() -> Result<()> {
    let simple = source("solo68")?;
    let full = source("koi68")?;
    assert_eq!(
        simple["emitters"].as_array().unwrap(),
        &full["emitters"].as_array().unwrap()[..2]
    );
    let e = Effect::parse(&bytes("koi68")?)?;
    let marks = e.vision_frame(180, false);
    for name in ["ivory", "wash"] {
        let parts: Vec<_> = marks.iter().filter(|m| m.emitter == name).collect();
        assert!(parts.len() > 10);
        assert!(
            parts
                .iter()
                .all(|m| m.position.iter().all(|x| x.is_finite()))
        );
    }
    let cross = source("cross68")?;
    assert_eq!(source("trace68")?["emitters"][0], cross["emitters"][0]);
    Ok(())
}
