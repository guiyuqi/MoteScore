#[path = "support/petal_archive.rs"]
mod petal_archive;
use anyhow::Result;
use mcfx::{
    effect::{
        Effect,
        morph::{Easing, Form, Key, Layout, Settings, patch},
    },
    observer::Profile,
    pack,
};
use serde_json::{Value, json};
use std::{fs, io::Read, path::PathBuf};
const FULL: &[u8] = include_bytes!("../examples/petal.mcfx.json");
const LIGHT: &[u8] = include_bytes!("../examples/petal_s.mcfx.json");
fn close(a: [f64; 3], b: [f64; 3]) {
    for (x, y) in a.into_iter().zip(b) {
        assert!((x - y).abs() < 1e-9, "{a:?} != {b:?}");
    }
}
fn sample(layout: Layout, count: usize) -> Settings {
    let net = Form::Plane.net();
    Settings {
        weights: None,
        paint: vec![],
        count,
        layout,
        seed: 35,
        tip: None,
        reference: net,
        keys: vec![Key::new(2, net), Key::new(12, Form::Wave.net())],
    }
}
#[test]
fn area_corrects_distortion_and_open_pose_owns_the_distribution() -> Result<()> {
    // x = u^3, z = v. Uniform UV would put half of our particles in the first eighth.
    let mut s = sample(Layout::Area, 1000);
    s.reference = std::array::from_fn(|i| [f64::from(i % 4 == 3), 0., (i / 4) as f64 / 3.]);
    s.keys[0].net = s.reference;
    s.keys[1].net = [[1.; 3]; 16];
    let p = s.clone().lower(16)?;
    let n = (0..1000).filter(|&i| p.point(2, i)[0] < 0.125).count();
    assert!((115..135).contains(&n), "{n}");
    s.keys[0].net = Form::Bud.net();
    let changed = s.lower(16)?;
    for i in 0..1000 {
        assert_eq!(p.uv(i), changed.uv(i));
        close(p.point(0, i), patch(&p.settings.reference, p.uv(i)));
        close(p.point(15, i), [1.; 3]);
    }
    Ok(())
}
#[test]
fn topology_remains_attached_through_easing_spread_wind_and_insertion() -> Result<()> {
    for layout in [Layout::Grid, Layout::Mixed, Layout::Area, Layout::Border] {
        for n in [1, 2, 31, 128] {
            let mut s = sample(layout, n);
            s.keys[0].spread = [4., 1., 0.8];
            s.keys[1].wind = [2., 0.5, 0.2];
            let p = s.clone().lower(16)?;
            s.set(s.pose(7));
            let q = s.lower(16)?;
            for i in 0..n {
                let uv = p.uv(i);
                assert!(uv.into_iter().all(|x| (0.0..=1.).contains(&x)));
                if layout == Layout::Border {
                    assert!(uv.contains(&1.) || uv.contains(&0.));
                }
                let later = p.point(12, i);
                close(q.point(7, i), p.point(7, i));
                close(q.point(0, i), p.point(2, i));
                assert_eq!(later, p.point(12, i));
            }
        }
    }
    for (e, f) in [
        (Easing::Step, 0.),
        (Easing::Linear, 0.3),
        (Easing::Smooth, 0.216),
        (Easing::EaseIn, 0.09),
        (Easing::EaseOut, 0.51),
    ] {
        let mut s = sample(Layout::Grid, 1);
        s.keys[0].easing = e;
        s.keys[1].net = [[1.; 3]; 16];
        let p = s.lower(16)?;
        close(p.point(5, 0), [f; 3]);
        close(p.point(12, 0), [1.; 3]);
    }
    Ok(())
}
#[test]
fn point_cloud_matches_once_preserves_duplicates_and_roundtrips() -> Result<()> {
    let mut s = sample(Layout::Area, 57);
    s.keys[1].wind = [2., 0., 0.];
    let p = s.clone().lower(16)?;
    let here: Vec<_> = (0..57).map(|i| p.point(12, i)).collect();
    let mut there: Vec<_> = here.iter().copied().rev().collect();
    assert!(p.capture(12, &there[1..], true).is_err());
    let direct = p.capture(12, &there, false)?;
    s.set(direct);
    let reversed = s.clone().lower(16)?;
    for (i, &x) in there.iter().enumerate() {
        close(x, reversed.point(12, i));
    }
    s.set(p.capture(12, &there, true)?);
    let q = s.clone().lower(16)?;
    for (i, &x) in here.iter().enumerate() {
        close(x, q.point(12, i));
    }
    there[2] = there[3];
    s.set(p.capture(12, &there, true)?);
    let q = s.clone().lower(16)?;
    for i in 0..57 {
        let at = q.point(12, i);
        let j = there
            .iter()
            .position(|x| x.iter().zip(at).all(|(x, y)| (x - y).abs() < 1e-9))
            .unwrap();
        there.swap_remove(j);
    }
    s.set(s.pose(6));
    let parsed: Settings = serde_json::from_str(&serde_json::to_string(&s)?)?;
    let r = parsed.lower(16)?;
    for i in 0..57 {
        close(q.point(6, i), r.point(6, i));
    }
    Ok(())
}
#[test]
fn malformed_surfaces_are_rejected_before_sampling() {
    let mut doc: Value = serde_json::from_slice(LIGHT).unwrap();
    doc["emitters"].as_array_mut().unwrap().truncate(1);
    for (path, value) in [
        ("/count", json!(0)),
        ("/count", json!(4097)),
        ("/layout", json!("other")),
        ("/reference", json!(vec![[0.; 3]; 16])),
        ("/keys", json!([])),
        ("/keys/1/tick", json!(0)),
        ("/keys/1/tick", json!(152)),
        ("/keys/0/net", json!([[1, 2, 3]])),
        ("/keys/0/spread", json!([-1, 0, 1])),
        ("/keys/1/wind", json!([1000001, 1, 0])),
        ("/tip", json!([1.1, 0, 0])),
    ] {
        let mut v = doc.clone();
        *v["emitters"][0]["source"]["settings"]
            .pointer_mut(path)
            .unwrap() = value;
        assert!(Effect::parse(v.to_string().as_bytes()).is_err(), "{path}");
    }
    let mut s = sample(Layout::Area, 64);
    s.keys[0].offsets = vec![[0.; 3]];
    assert!(s.lower(16).is_err());
}
#[test]
fn flower_staggers_each_petal_keeps_indices_and_stays_under_budget() -> Result<()> {
    for (bytes, peak, total) in [(FULL, 415, 46029), (LIGHT, 223, 24741)] {
        let e = Effect::parse(bytes)?;
        let mut times = vec![];
        for i in 0..12 {
            let layer = e.surface(&format!("silk_{i}")).unwrap();
            let keys = &layer.settings.keys;
            times.push(keys[3].tick);
            assert_eq!(keys[3].net, layer.settings.reference);
            assert!(keys[0].spread[0] > 4. && keys.last().unwrap().wind[0] > 5.);
        }
        assert!(times[..7].is_sorted() && times[7..].is_sorted());
        assert_eq!((e.counts.peak, e.counts.total), (peak, total));
        let expected = e.load_profile().unwrap();
        for t in (0..152).rev() {
            let frame = e.frame(t)?;
            assert_eq!(frame.len() as u64, expected[t as usize].commands);
            if t > 146 {
                assert!(frame.is_empty());
            }
            for site in frame {
                let surface = e.surface(site.emitter).unwrap();
                let i = site.index as usize;
                close(site.position, surface.point(t, i));
                let base = match site.emitter {
                    "silk_0" => [0.65, 0.07, 0.46],
                    "silk_12" => [1., 0.5, 0.04],
                    _ => continue,
                };
                close(site.dust.color, surface.color(i, base));
            }
        }
        let artifact = pack::compile(bytes, "flower")?;
        assert_eq!(artifact.stats["particle_commands"], total);
        assert_eq!(artifact.stats["peak_sites"], peak);
    }
    Ok(())
}

#[test]
fn transformed_copies_and_thinning_preserve_source_ids() -> Result<()> {
    let mut doc: Value = serde_json::from_slice(FULL)?;
    doc["emitters"].as_array_mut().unwrap().truncate(1);
    let layer = &mut doc["emitters"][0];
    layer["transform"] = json!({"translation":{"const":[2,4,8]},"rotation_deg":{"const":[-23,8,13]},"scale":{"const":[2,0.5,1]}});
    layer["modifiers"] = json!([{"type":"radial","settings":{"copies":{"const":3},"distance":{"const":2},"phase_deg":{"const":22},"turns":{"const":1}}}]);
    layer["density"] = json!({"const":0.5});
    let e = Effect::parse(doc.to_string().as_bytes())?;
    let f = e.frame(89)?;
    assert_eq!(f.len(), 60);
    for (a, b) in f.iter().take(20).zip(&f[20..]) {
        let i = a.index as usize;
        let local = e.surface("silk_0").unwrap().point(89, i);
        close(a.position, e.layer_map("silk_0", 89).unwrap().point(local));
        assert_eq!(a.index + 40, b.index);
        assert_eq!(a.dust, b.dust);
    }
    Ok(())
}

#[test]
fn moving_surface_emits_at_birth_and_leaves_previous_trail_in_place() -> Result<()> {
    let mut doc: Value = serde_json::from_slice(FULL)?;
    doc["emitters"].as_array_mut().unwrap().truncate(1);
    let l = &mut doc["emitters"][0];
    l["reveal"] = json!({"const":1.});
    l["emission"] = json!({
        "enabled":true,"draw_source":false,"mode":"trail","timing":"follow",
        "delay":0,"interval":1,"period":1,"width":1,"direction":"axis",
        "axis":[0,1,0],"region":"point","extent":[0,0,0],"rate":{"const":40},
        "speed":{"const":0},"cone_deg":{"const":0},"variation":0,"seed":1,"reroll":false,
        "trail_ticks":2,"gravity":0,"drag":1,"spin_deg":0
    });
    let e = Effect::parse(doc.to_string().as_bytes())?;
    let surface = e.surface("silk_0").unwrap();
    let sites = e.frame(44)?;
    assert_eq!(sites.len(), 80);
    for (j, row) in sites.chunks(40).enumerate() {
        for (i, p) in row.iter().enumerate() {
            assert_eq!(p.index, i as u32);
            close(p.position, surface.point(43 + j as u32, i));
            close(p.dust.color, surface.color(i, [0.65, 0.07, 0.46]));
        }
    }
    Ok(())
}

#[test]
fn observer_replays_match_source_and_each_tick() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_PETAL_STUDY") else {
        return Ok(());
    };
    let path = PathBuf::from(&folder).join("profile.zip");
    let report = Profile::open(&path)?.report;
    let mut z = zip::ZipArchive::new(fs::File::open(path)?)?;
    assert!(report.warnings.is_empty());
    assert_eq!(report.plan.packs.len(), 2);
    assert_eq!(report.plan.views, ["front", "detail"]);
    assert!(report.plan.runs >= 1);
    for (key, id, bytes) in [("A", "petal", FULL), ("B", "petal_s", LIGHT)] {
        let e = Effect::parse(bytes)?;
        let expected = e.load_profile().unwrap();
        let zip = PathBuf::from(format!("dist/{id}-1.21.8.zip"));
        let record = report.plan.packs.iter().find(|p| p.id == id).unwrap();
        let legacy = PathBuf::from(&folder)
            .join("legacy")
            .join(zip.file_name().unwrap());
        if legacy.is_file() {
            petal_archive::original(&legacy, &zip, &record.sha256)?;
        } else {
            assert_eq!(record.sha256, pack::hash(&fs::read(&zip)?));
        }
        pack::compile(bytes, &format!("fx{id}"))?.write_zip(&zip, true)?;
        for view in &report.plan.views {
            let row = report
                .rows
                .iter()
                .find(|r| r.key == key && &r.view == view)
                .unwrap();
            assert_eq!(row.exact.evictions, 0);
            assert_eq!(row.exact.remaining, 0);
            for n in 0..=report.plan.runs {
                let phase = if n == 0 {
                    "exact".to_string()
                } else {
                    format!("live-{n}")
                };
                let mut raw = String::new();
                z.by_name(&format!("{key}/{view}/{phase}/raw.json"))?
                    .read_to_string(&mut raw)?;
                let data: Value = serde_json::from_str(&raw)?;
                let fences = data["fences"].as_array().unwrap();
                assert_eq!(fences.len(), report.plan.length);
                for (t, f) in fences.iter().enumerate() {
                    let (commands, requested) = expected
                        .get(t)
                        .map_or((0, 0), |x| (x.commands, x.requested));
                    assert_eq!(f["tick"], t);
                    assert_eq!(f["packets"], commands, "{id} {view} {phase} {t}");
                    assert_eq!(f["requested"], requested);
                }
            }
        }
    }
    Ok(())
}
