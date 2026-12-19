use anyhow::Result;
use mcfx::{
    automation::{Control, Ease, Key, Lane},
    quality::Policy,
    scene::{Clip, Library, Mix, Scene, Source},
};
use serde_json::{Value, json};
use std::path::Path;

fn example() -> Result<(Scene, Library)> {
    let d = Scene::parse(include_bytes!("../examples/astral.scene.json"))?;
    let lib =
        d.load(|id| Source::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples"), id))?;
    Ok((d, lib))
}

#[test]
fn same_source_distinct_controls_and_consistent_bake() -> Result<()> {
    let (d, lib) = example()?;
    assert_eq!((lib.len(), d.clips.len()), (3, 12));
    let mix = Mix::new(&d, &lib, None)?;
    let mut total = 0;
    for t in 0..d.duration_ticks {
        let frame = d.frame(&lib, t, None)?;
        assert_eq!(frame.len() as u64, mix.ticks[t as usize].commands);
        total += frame.len();
    }
    assert_eq!(total, 174274);
    let pack = d.compile(&lib, "fxastral")?;
    assert_eq!(pack.stats["particle_commands"], total);
    assert_eq!(pack.stats["peak_sites"], 1236);
    let round_trip = Scene::parse(&serde_json::to_vec(&d)?)?;
    assert_eq!(round_trip, d);
    let mut changed = d.clone();
    changed.clips[0]
        .automation
        .get_mut(&Control::Radius)
        .unwrap()
        .keys[3]
        .value = 4.;
    assert_ne!(d.frame(&lib, 114, None)?, changed.frame(&lib, 114, None)?);
    assert_eq!(d.clips[4], changed.clips[4]);
    Ok(())
}

#[test]
fn repeat_and_split_preserve_source_easing_and_spin() -> Result<()> {
    let (mut d, lib) = example()?;
    d.clips.truncate(1);
    d.clips[0].length = 100;
    d.clips[0].repeats = 2;
    let mut split = d.clone();
    split.clips.clear();
    for t in [0, 100] {
        for (first, length) in [(0, 32), (32, 68)] {
            let mut c = d.clips[0].clone();
            c.start = t + first;
            c.repeats = 1;
            c.first = first;
            c.length = length;
            split.clips.push(c);
        }
    }
    for t in 0..200 {
        assert_eq!(d.frame(&lib, t, None)?, split.frame(&lib, t, None)?);
        assert_eq!(d.frame(&lib, t, None)?, d.frame(&lib, t % 100, None)?);
    }
    Ok(())
}

#[test]
fn rejects_dangling_or_unbounded_controls() -> Result<()> {
    let (doc, lib) = example()?;
    let mut d = doc.clone();
    let a = &mut d.clips[0].automation;
    let k = Control::Radius;
    let first = a[&k].keys[0];
    a.get_mut(&k).unwrap().keys.push(first);
    assert!(d.check().is_err());
    for (t, v) in [(240, 1.), (50, 6.1), (0, -1.)] {
        d = doc.clone();
        d.clips[0].automation.get_mut(&k).unwrap().put(Key {
            tick: t,
            value: v,
            easing: Ease::Linear,
        });
        assert!(d.validate(&lib).is_err());
    }
    let mut v = serde_json::to_value(&doc)?;
    v["clips"][0]["automation"]["unknown"] = json!({"value":1});
    assert!(Scene::parse(&serde_json::to_vec(&v)?).is_err());
    let mut pattern: Value = serde_json::from_slice(&lib["dial"].bytes)?;
    pattern["parameters"]["radius"]["default"] = json!(7.);
    assert!(Source::new("dial", serde_json::to_vec(&pattern)?, Policy::default()).is_err());
    Ok(())
}

#[test]
fn easing_hold_defaults_speed_and_stable_site_indices() -> Result<()> {
    let mut lane = Lane::default();
    for (t, v) in [(2, 0.), (10, 1.)] {
        lane.put(Key {
            tick: t,
            value: v,
            easing: Ease::Smooth,
        });
    }
    assert_eq!(
        [0, 4, 6, 12].map(|t| lane.at(t, 3.)),
        [0., 0.15625, 0.5, 1.]
    );
    lane.keys[0].easing = Ease::Step;
    assert_eq!(lane.at(9, 1.), 0.);
    let (mut d, lib) = example()?;
    let mut c = Clip::new("dial", 80);
    c.automation.insert(
        Control::Spin,
        serde_json::from_value(json!({"keys":[{"tick":0,"value":0},{"tick":40,"value":90}]}))?,
    );
    d.clips = vec![c];
    let rotated = d.frame(&lib, 40, None)?;
    let [x, y, z] = lib["dial"].effect.frame(40)?[0].position;
    let pos = rotated[0].position;
    assert!((pos[0] - z).abs() < 1e-9 && pos[1] == y && (pos[2] + x).abs() < 1e-9);
    let mut previous = vec![];
    for factor in [0., 0.25, 0.5, 1.] {
        d.clips[0].automation.insert(
            Control::Density,
            Lane {
                value: Some(factor),
                keys: vec![],
            },
        );
        let mut ids = vec![];
        let out = d.indexed_frame(
            &lib,
            40,
            mcfx::planning::View::Uniform(None),
            Some(&mut ids),
        )?;
        assert_eq!(out.len(), ids.len());
        for (point, id) in out.iter().zip(&ids) {
            assert_eq!(*point, rotated[*id as usize]);
        }
        assert!(previous.iter().all(|id| ids.contains(id)));
        previous = ids;
    }
    Ok(())
}

#[test]
fn dense_automation_round_trips_and_stage_resize_moves_orbits() -> Result<()> {
    let (mut d, lib) = example()?;
    let before = d.clips[6].automation[&Control::X].keys.clone();
    d.scale_layout(1.5)?;
    for (a, b) in before.iter().zip(&d.clips[6].automation[&Control::X].keys) {
        assert_eq!(a.value * 1.5, b.value);
    }
    d.validate(&lib)?;
    let lane = Lane {
        value: None,
        keys: (0..128)
            .map(|tick| Key {
                tick,
                value: 1.,
                easing: Ease::Smooth,
            })
            .collect(),
    };
    for c in &mut d.clips {
        for k in [Control::Radius, Control::Height] {
            c.automation.insert(k, lane.clone());
        }
    }
    d.validate(&lib)?;
    assert!(serde_json::to_vec_pretty(&d)?.len() > 256 * 1024);
    let saved = d.document_bytes()?;
    assert_eq!(Scene::parse(&saved)?, d);
    for c in &mut d.clips {
        for k in [Control::Blue, Control::Green, Control::Red, Control::Size] {
            c.automation.insert(k, lane.clone());
        }
    }
    assert!(d.document_bytes().is_err());
    Ok(())
}
