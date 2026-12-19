use anyhow::Result;
use mcfx::{
    planning::Plan,
    quality::Quality::*,
    scene::{Clip, Cue, Library, Mix, QualityKey, Scene, Source},
};
use std::path::Path;
fn load(s: &Scene) -> Result<Library> {
    s.load(|id| Source::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples"), id))
}
fn demo() -> Result<Scene> {
    Scene::parse(include_bytes!("../examples/resonance.scene.json"))
}
#[test]
fn cues_are_atomic_and_cannot_split_during_scheduling() -> Result<()> {
    let mut s = Scene::empty("linked");
    s.duration_ticks = 12;
    s.clips = vec![Clip::new("bloom", 1); 4];
    s.clips[1].enabled = false;
    s.cues.push(Cue {
        id: "echo".into(),
        label: "Echo".into(),
        tick: 1,
        window: Some([1, 9]),
    });
    for i in 1..=3 {
        s.bind(i, "echo", if i == 3 { 1 } else { -1 })?;
    }
    let lib = load(&s)?;
    let mut m = Mix::new(&s, &lib, Some(0.))?;
    let peak = m.summary()["peak_sites"].as_u64().unwrap();
    m.stagger(&s);
    assert!(m.summary()["peak_sites"].as_u64().unwrap() < peak);
    assert_eq!(m.starts[1], m.starts[2]);
    assert_eq!(m.starts[2] + 2, m.starts[3]);
    let mut bad = m.starts.clone();
    bad[1] += 1;
    let original = s.clone();
    assert!(s.apply_starts(&bad).is_err());
    assert!(s.bind(3, "echo", 6).is_err());
    assert!(s.move_cue("echo", 0).is_err());
    assert_eq!(s, original);
    s.apply_starts(&m.starts)?;
    assert_eq!(s.cues[0].tick, s.clips[2].start + 1);
    assert_eq!(m.summary(), Mix::new(&s, &lib, Some(0.))?.summary());
    let plan = Plan::compute(&original, &lib)?;
    plan.result.validate(&lib)?;
    assert_eq!(plan.result.clips[2].start + 2, plan.result.clips[3].start);
    Ok(())
}

#[test]
fn invalid_links_and_intervals_rejected() -> Result<()> {
    for i in 0..8 {
        let mut s = demo()?;
        match i {
            0 => s.cues.push(s.cues[0].clone()),
            1 => s.clips[0].window = Some([0, 1]),
            2 => s.clips[0].link.as_mut().unwrap().cue = "gone".into(),
            3 => s.clips[0].link.as_mut().unwrap().offset = i32::MIN,
            4 => s.clips[0].quality_keys[0].tick = 100,
            5 => s.clips[0].quality_keys.push(QualityKey {
                tick: 35,
                quality: None,
            }),
            6 => s.cues[1].window = Some([14, 17]),
            _ => s.clips[0].start = 3,
        }
        assert!(s.check().is_err(), "{i}");
    }
    Ok(())
}
#[test]
fn repeat_trim_restore_and_compiled_frames_use_the_same_steps() -> Result<()> {
    let mut s = Scene::empty("steps");
    s.duration_ticks = 24;
    let mut c = Clip::new("bloom", 12);
    c.first = 20;
    c.quality = Some(High);
    c.repeats = 2;
    c.set_key(QualityKey {
        tick: 8,
        quality: None,
    });
    c.set_key(QualityKey {
        tick: 4,
        quality: Some(Balanced),
    });
    c.set_key(QualityKey {
        tick: 4,
        quality: Some(Economy),
    });
    assert_eq!(c.quality_keys.len(), 2);
    s.clips.push(c.clone());
    let lib = load(&s)?;
    let mix = Mix::new(&s, &lib, Some(0.))?;
    for t in 0..24 {
        assert_eq!(
            s.frame(&lib, t, Some(0.))?.len() as u64,
            mix.ticks[t as usize].commands
        );
        assert_eq!(
            mix.ticks[t as usize].commands,
            mix.ticks[(t % 12) as usize].commands
        );
    }
    assert!(mix.ticks[4].commands < mix.ticks[8].commands);
    let a = s.compile(&lib, "fxsteps")?;
    assert_eq!(
        a.stats["particle_commands"],
        mix.summary()["particle_commands"]
    );
    let actual = a.stats["stored_particle_commands"].as_u64().unwrap();
    assert_eq!(
        actual * 2,
        mix.summary()["particle_commands"].as_u64().unwrap()
    );
    c.length = 6;
    c.trim_keys(6);
    assert_eq!(c.quality_at(0), Some(Economy));
    assert_eq!(c.quality_at(2), Some(High));
    c.length = 2;
    c.trim_keys(0);
    assert_eq!(c.quality_keys.len(), 1);
    Ok(())
}

#[test]
fn resonance_enlarges_space_without_adding_sites() -> Result<()> {
    let s = demo()?;
    let lib = load(&s)?;
    let mut small = s.clone();
    assert!(small.scale_layout(1000.).is_err());
    assert_eq!(s, small);
    small.scale_layout(1. / 2.6)?;
    let near = Mix::new(&s, &lib, Some(0.))?.summary();
    assert_eq!(near["particle_commands"], 154638);
    assert_eq!(near["peak_sites"], 2025);
    assert_eq!(near, Mix::new(&small, &lib, Some(0.))?.summary());
    for t in [30, 86, 162, 174] {
        let a = s.frame(&lib, t, Some(0.))?;
        let b = small.frame(&lib, t, Some(0.))?;
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b) {
            for k in 0..3 {
                assert!((x.position[k] - 2.6 * y.position[k]).abs() < 1e-7);
            }
            assert_eq!(x.dust.scale, y.dust.scale);
        }
    }
    Ok(())
}
#[test]
fn optional_recovery_tests_the_entire_clock_and_leaves_manual_keys_intact() -> Result<()> {
    let mut s = Scene::empty("auto");
    s.duration_ticks = 24;
    s.budget.commands = 300;
    s.budget.reserve = 0;
    let mut hit = Clip::new("fall", 4);
    hit.priority = mcfx::planning::Priority::Core;
    hit.set_key(QualityKey {
        tick: 2,
        quality: Some(High),
    });
    let mut background = Clip::new("fall", 24);
    background.priority = mcfx::planning::Priority::Decorative;
    s.clips = vec![hit, background];
    let lib = load(&s)?;
    let old = Plan::compute(&s, &lib)?;
    let p = Plan::segmented(&s, &lib)?;
    let render = Mix::new(&p.result, &lib, Some(0.))?;
    assert_eq!(p.result.clips[0], s.clips[0]);
    assert_eq!(p.result.clips[1].quality_at(2), Some(Balanced));
    assert_eq!(p.result.clips[1].quality_at(6), None);
    assert!(p.after["particle_commands"].as_u64() > old.after["particle_commands"].as_u64());
    assert_eq!(s.budget.assess(&render), p.after);
    assert!(s.budget.fits(&render));
    Ok(())
}

#[test]
fn observer_rejects_mismatched_or_incomplete_reports() -> Result<()> {
    use mcfx::observer::Profile;
    use serde_json::json;
    use std::io::Write;
    let temp = std::env::temp_dir().join(format!(
        "mcfx-obs-{}-{}.zip",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    let digest = "a".repeat(64);
    for (idx, peak) in [2, 1].iter().enumerate() {
        let s = json!({"plan":{"version":"1.21.8","length":1,"runs":0,"views":["wide"],"shots":[0],"packs":[{"id":"a","duration":1,"sha256":digest}]},
            "warnings":[],"rows":[{"id":"a","view":"wide","key":"A","exact":{"peak":peak,"peakTick":0,"packets":1,"evictions":0,"lastAlive":0,"remaining":1,"layers":{}}}]});
        let ticks = json!({"samples":[{"tick":0,"alive":1,"evicted":0}],"fences":[{"tick":0,"packets":1,"requested":1}]});
        let mut zip = zip::ZipWriter::new(std::fs::File::create_new(&temp)?);
        for (key, value) in [
            ("summary.json", s.to_string()),
            ("A/wide/exact/raw.json", ticks.to_string()),
            ("A/wide/exact/0000.png", "sample".into()),
        ] {
            zip.start_file(key, zip::write::SimpleFileOptions::default())?;
            zip.write_all(value.as_bytes())?;
        }
        drop(zip.finish()?);
        if idx == 0 {
            assert!(Profile::open(&temp).is_err());
        } else {
            let mut p = Profile::open(&temp)?;
            assert!(p.matches(std::slice::from_ref(&digest)));
            assert!(!p.matches(&["b".repeat(64)]));
            assert!(p.frame(0, 100).is_err());
            assert_eq!(p.frame(0, 0)?, b"sample");
        }
        std::fs::remove_file(&temp)?;
    }
    Ok(())
}
