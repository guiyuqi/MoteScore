use anyhow::Result;
use mcfx::{
    planning::{Plan, Priority, View},
    quality::Quality,
    scene::{Clip, Library, Mix, Scene, Source},
};
use std::{fs, path::Path};
fn sample(name: &str) -> Result<(Scene, Library)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let d = Scene::parse(&fs::read(dir.join(format!("{name}.scene.json")))?)?;
    let l = d.load(|k| Source::read(&dir, k))?;
    Ok((d, l))
}
#[test]
fn saved_twin_scores_match_optimizer_and_master() -> Result<()> {
    let (doc, lib) = sample("twins")?;
    let p = Plan::compute(&doc, &lib)?;
    assert_eq!(doc.clips, sample("twins")?.0.clips);
    assert_eq!(p.staggered.clips, sample("twins_shift")?.0.clips);
    assert_eq!(p.result.clips, sample("twins_smart")?.0.clips);
    assert_eq!(p.before["peak_sites"], 5184);
    assert_eq!(p.shifted["peak_sites"], 3096);
    assert_eq!(p.after["peak_sites"], 2000);
    assert_eq!(p.after["peak_per_queue"], 15274);
    assert_eq!(p.after["within_target"], true);
    assert_eq!(p.after["queue_risk"], true);
    assert_eq!(p.after["particle_commands"], 149056);
    assert_eq!(&p.result.clips[8..], &doc.clips[8..]);
    assert_eq!(
        p.result.compile(&lib, "fxsmart")?.stats["scene_budget"],
        p.after
    );
    Ok(())
}
#[test]
fn scene_budget_works_beyond_one_view_and_one_instance() -> Result<()> {
    let (mut doc, lib) = sample("twins_smart")?;
    let near = Mix::at(&doc, &lib, View::Together)?;
    assert_eq!(near.summary()["peak_sites"], 2000);
    for (o, expected) in doc.budget.observers.iter().zip([2000, 1710, 706, 0]) {
        let v = View::Observer(*o);
        let m = Mix::at(&doc, &lib, v)?;
        assert_eq!(m.summary()["peak_sites"], expected);
        for t in [0, 33, 93, 170, 213] {
            assert_eq!(
                doc.frame_at(&lib, t, v)?.len(),
                m.ticks[t as usize].commands as usize
            );
        }
    }
    doc.budget.instances = 2;
    assert_eq!(doc.budget.peaks(&near)[0], 4000);
    assert!(!doc.budget.fits(&near));
    let p = Plan::compute(&doc, &lib)?;
    assert_eq!(p.after["within_target"], false);
    assert_eq!(&doc.clips[8..], &p.result.clips[8..]);
    Ok(())
}
#[test]
fn priority_is_separate_from_timing_and_unreachable_caps_are_reported() -> Result<()> {
    let (_, lib) = sample("twins")?;
    let mut d = Scene::empty("priority");
    let mut a = Clip::new("fall", 1);
    a.priority = Priority::Important;
    let mut b = a.clone();
    b.priority = Priority::Decorative;
    d.clips = vec![a, b];
    d.budget.commands = 300;
    d.budget.reserve = 0;
    let p = Plan::compute(&d, &lib)?;
    assert_eq!(p.result.clips[0], d.clips[0]);
    assert_eq!(p.result.clips[1].quality, Some(Quality::Balanced));
    d.budget.commands = 100;
    d.clips[0].priority = Priority::Core;
    let p = Plan::compute(&d, &lib)?;
    assert_eq!(p.result.clips[0], d.clips[0]);
    assert_eq!(p.after["within_target"], false);
    d.budget.commands = 500;
    d.clips[1].window = Some([0, 1]);
    let p = Plan::compute(&d, &lib)?;
    assert_eq!(p.result, d);
    assert_eq!(p.staggered.clips[1].start, 1);
    Ok(())
}
#[test]
fn malformed_plans_are_rejected_and_old_sources_remain_compatible() -> Result<()> {
    let (mut d, _) = sample("skyfall")?;
    let raw = serde_json::to_value(&d)?;
    assert!(raw.get("budget").is_none());
    assert!(raw["clips"][0].get("priority").is_none());
    d.clips[0].lane = 65;
    assert!(d.check().is_err());
    d.clips[0].lane = 0;
    d.budget.observers.clear();
    assert!(d.check().is_err());
    d.budget.observers = vec![[0., 1., 8.]; 9];
    assert!(d.check().is_err());
    d.budget.observers.truncate(1);
    d.budget.reserve = 91;
    assert!(d.check().is_err());
    d.budget.reserve = 0;
    d.budget.instances = 0;
    assert!(d.check().is_err());
    Ok(())
}
#[test]
fn observer_moves_across_lod_and_indexed_preview_matches_compiler() -> Result<()> {
    let (_, lib) = sample("twins")?;
    let mut d = Scene::empty("views");
    let mut c = Clip::new("fall", 2);
    c.offset = [12., 0., 0.];
    d.clips.push(c);
    d.budget.distance_lod = true;
    for (x, full) in [(0., true), (-0.1, false), (24., true), (24.1, false)] {
        let v = View::Observer([x, 0., 0.]);
        let mut ids = vec![];
        let sites = d.indexed_frame(&lib, 1, v, Some(&mut ids))?;
        assert_eq!(ids.len(), sites.len());
        assert_eq!(sites.len() == 168, full);
        assert_eq!(sites, d.frame_at(&lib, 1, v)?);
    }
    let a = d.frame(&lib, 0, Some(0.))?[0].dust.color;
    d.clips[0].swap_rb = true;
    assert_eq!(
        d.frame(&lib, 0, Some(0.))?[0].dust.color,
        [a[2], a[1], a[0]]
    );
    Ok(())
}
