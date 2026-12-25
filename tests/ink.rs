use anyhow::Result;
use mcfx::effect::{
    Effect,
    ink::{Flow, Key, Kind, Layer, Mask, Motion},
    morph::{self, Form, Layout, Settings, patch},
    rig::Instance,
};
use serde_json::{Value, json};

const GLOW: &[u8] = include_bytes!("../examples/glow.mcfx.json");
const GLINT: &[u8] = include_bytes!("../examples/glint.mcfx.json");
const POLLEN: &[u8] = include_bytes!("../examples/pollen.mcfx.json");
const BLACK: [f64; 3] = [0.; 3];
const RED: [f64; 3] = [1., 0., 0.];
const BLUE: [f64; 3] = [0., 0., 1.];
fn plane(count: usize, paint: Vec<Layer>) -> Settings {
    let reference = Form::Plane.net();
    Settings {
        paint,
        weights: None,
        reference,
        count,
        layout: Layout::Grid,
        keys: vec![
            morph::Key::new(0, reference),
            morph::Key::new(20, Form::Wave.net()),
        ],
        seed: 42,
        tip: None,
    }
}
fn scene(s: Settings) -> Value {
    json!({"format":"mc-particle-effect","schema_version":1,"id":"ink","minecraft_version":"1.21.8","timeline":{"duration_ticks":48,"loop":false},
        "emitters":[{"id":"main","source":{"type":"generator","kind":"surface","settings":s},
        "schedule":{"type":"repeating","start_tick":0,"end_tick":48,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":BLACK},"scale":{"const":0.5}}}}]})
}
fn solid(color: [f64; 3]) -> Layer {
    Layer {
        color,
        end: color,
        ..Default::default()
    }
}
fn line() -> Layer {
    Layer {
        kind: Kind::Line,
        samples: 9,
        path: vec![[0., 0.], [0.5, 0.5], [1., 1.]],
        color: RED,
        end: BLUE,
        ..Default::default()
    }
}
fn parse(v: &Value) -> Result<Effect> {
    Effect::parse(v.to_string().as_bytes())
}
fn near(a: [f64; 3], b: [f64; 3]) {
    for (x, y) in a.into_iter().zip(b) {
        assert!((x - y).abs() < 1e-8, "{a:?} {b:?}");
    }
}
#[test]
fn brush_is_attached_to_uv_not_projection_or_particle_number() -> Result<()> {
    let brush = Layer {
        kind: Kind::Brush,
        path: vec![[0.3, 0.5], [0.7, 0.5]],
        radius: 0.09,
        ..solid(RED)
    };
    let s = plane(9, vec![brush.clone()]).lower(48)?;
    assert_eq!(s.coverage(0).unwrap().touched, 1);
    assert_ne!(s.point(0, 4), s.point(20, 4));
    let fine = plane(81, vec![brush]).lower(48)?;
    for t in [20, 4, 0, 10] {
        near(s.color_at(t, 4, BLACK), RED);
        near(fine.color_at(t, 40, BLACK), RED);
        near(s.color_at(t, 1, BLACK), BLACK);
    }
    Ok(())
}
#[test]
fn layers_mask_restore_and_erase_are_ordered() -> Result<()> {
    let m = Mask {
        path: vec![[0.5, 0.5]],
        radius: 0.25,
        hardness: 1.,
        strength: 1.,
        restore: false,
    };
    let mut top = Layer {
        masks: vec![m.clone()],
        ..solid(BLUE)
    };
    let color = |l: Layer| -> Result<_> {
        Ok(plane(9, vec![solid(RED), l])
            .lower(48)?
            .color_at(0, 4, BLACK))
    };
    near(color(top.clone())?, RED);
    top.masks.push(Mask {
        restore: true,
        strength: 0.5,
        ..m
    });
    near(color(top.clone())?, [0.5, 0., 0.5]);
    top.visible = false;
    near(color(top)?, RED);
    let erase = Layer {
        kind: Kind::Erase,
        path: vec![[0.5; 2]],
        ..Default::default()
    };
    near(color(erase)?, BLACK);
    Ok(())
}
#[test]
fn line_reserves_exactly_the_requested_sites_and_closes_once() -> Result<()> {
    let s = plane(25, vec![line()]).lower(48)?;
    assert_eq!(s.coverage(0).unwrap().touched, 9);
    for i in 0..9 {
        let d = i as f64 / 8.;
        near(s.color_at(20, i + 16, BLACK), [1. - d, 0., d]);
        for t in [0, 7, 20] {
            near(s.point(t, i + 16), patch(&s.controls(t), [d, d]));
        }
    }
    let ring = Layer {
        path: vec![[0., 0.], [0., 1.], [1., 1.], [1., 0.], [0., 0.]],
        samples: 8,
        ..line()
    };
    let s = plane(25, vec![ring]).lower(48)?;
    assert_ne!(s.uv(17), s.uv(24));
    let e = parse(&scene(s.settings))?;
    assert_eq!(e.frame(17)?.len(), 25);
    Ok(())
}
#[test]
fn gaps_detected_and_corrected_without_an_extra_command() -> Result<()> {
    let l = Layer {
        flow: Some(Flow {
            width: 0.02,
            ..Default::default()
        }),
        ..solid(RED)
    };
    let mut s = plane(16, vec![l]);
    let c = s.clone().lower(48)?.coverage(0).unwrap();
    assert!(c.gaps > 0);
    s.paint[0].flow.as_mut().unwrap().width = c.suggested;
    let e = parse(&scene(s))?;
    assert_eq!(e.surface("main").unwrap().coverage(0).unwrap().gaps, 0);
    assert_eq!(e.counts.peak, 16);
    Ok(())
}
#[test]
fn all_flow_modes_are_seekable_and_key_strength_controls_sweep() -> Result<()> {
    for motion in [
        Motion::Sweep,
        Motion::Across,
        Motion::Along,
        Motion::Radial,
        Motion::Ripple,
        Motion::Breathe,
        Motion::Reveal,
        Motion::Fade,
        Motion::Spark,
    ] {
        let layer = Layer {
            flow: Some(Flow {
                motion,
                color: BLUE,
                ..Default::default()
            }),
            ..solid(RED)
        };
        let e = parse(&scene(plane(25, vec![layer])))?;
        let colors =
            |t| -> Result<Vec<_>> { Ok(e.frame(t)?.iter().map(|s| s.dust.color).collect()) };
        let first = colors(0)?;
        let mid = colors(10)?;
        assert!(mid != first || colors(5)? != first, "{motion:?}");
        for t in [42, 19, 0, 12, 7] {
            assert!(colors(t)?.iter().flatten().all(|v| (0.0..=1.).contains(v)));
        }
        assert_eq!(mid, colors(10)?);
    }
    let f = Flow {
        keys: vec![
            Key::at(0, 0.),
            Key {
                strength: 0.4,
                ..Key::at(5, 0.5)
            },
            Key::at(20, 1.),
        ],
        color: BLUE,
        ..Default::default()
    };
    let s = plane(
        9,
        vec![Layer {
            flow: Some(f),
            ..solid(RED)
        }],
    )
    .lower(48)?;
    near(s.color_at(5, 4, BLACK), [0.6, 0., 0.4]);
    Ok(())
}
#[test]
fn painted_link_local_time_and_tint_survive_detaching() -> Result<()> {
    let f = Flow {
        motion: Motion::Along,
        color: [1.; 3],
        draw: Some([0, 6]),
        ..Default::default()
    };
    let mut doc = scene(plane(
        20,
        vec![Layer {
            flow: Some(f),
            ..line()
        }],
    ));
    let link = Instance {
        id: "right".into(),
        delay: 3,
        rate: 0.5,
        mirror: true,
        reverse: true,
        tint: [0.4, 0.5, 1.],
        ..Default::default()
    };
    doc["emitters"][0]["copies"] = json!([link]);
    let e = parse(&doc)?;
    let child = link.detach(&doc["emitters"][0], 48)?;
    doc["emitters"][0].as_object_mut().unwrap().remove("copies");
    doc["emitters"].as_array_mut().unwrap().push(child);
    let detached = parse(&doc)?;
    for t in 0..=20 {
        let at = 3 + 2 * (20 - t);
        for (i, x) in e.frame(t)?[..20].iter().enumerate() {
            let rgb = x.dust.color;
            let expected = [rgb[0] * 0.4, rgb[1] * 0.5, rgb[2]];
            near(e.frame(at)?[i + 20].dust.color, expected);
            near(detached.frame(at)?[i + 20].dust.color, expected);
        }
    }
    Ok(())
}
#[test]
fn emitting_painted_trails_uses_birth_tick_even_without_tip() -> Result<()> {
    let f = Flow {
        motion: Motion::Breathe,
        color: BLUE,
        ..Default::default()
    };
    let mut doc = scene(plane(
        9,
        vec![Layer {
            flow: Some(f),
            ..solid(RED)
        }],
    ));
    doc["emitters"][0]["emission"] = json!({
        "enabled":true,"draw_source":false,"mode":"trail","timing":"follow",
        "delay":0,"interval":1,"period":1,"width":1,"direction":"axis",
        "axis":[0,1,0],"region":"point","extent":[0,0,0],"rate":{"const":9},
        "speed":{"const":0},"cone_deg":{"const":0},"variation":0,"seed":1,"reroll":false,
        "trail_ticks":2,"gravity":0,"drag":1,"spin_deg":0});
    let e = parse(&doc)?;
    let sites = e.frame(10)?;
    assert_eq!(sites.len(), 18);
    near(sites[0].dust.color, [0.01, 0., 0.99]);
    near(sites[9].dust.color, BLUE);
    Ok(())
}
#[test]
fn invalid_uv_flow_and_oversubscription_fail_closed() {
    for bad in [
        json!({"kind":"line","samples":10,"path":[[0,0],[1,1]]}),
        json!({"kind":"gradient","path":[[0,0],[0,0]]}),
        json!({"kind":"line","samples":2,"path":[[0,0],[0,-1]]}),
        json!({"kind":"brush","path":[]}),
        json!({"kind":"fill","opacity":1.1}),
        json!({"kind":"ink"}),
        json!({"flow":{"keys":[{"tick":0,"phase":0},{"tick":0,"phase":1}]}}),
        json!({"flow":{"width":0}}),
        json!({"flow":{"cycles":0}}),
        json!({"flow":{"draw":[3,48]}}),
        json!({"flow":{"clock":[0,0]}}),
        json!({"masks":[{"path":[],"radius":0.1,"hardness":0.5,"strength":1,"restore":true}]}),
    ] {
        let mut d = scene(plane(10, vec![]));
        d["emitters"][0]["source"]["settings"]["paint"] = json!([bad]);
        assert!(parse(&d).is_err(), "{bad}");
    }
    assert!(plane(10, vec![solid(RED); 33]).lower(48).is_err());
    let mut p = plane(10, vec![line()]);
    p.keys[0].offsets = vec![[0.; 3]; 10];
    assert!(p.lower(48).is_err());
}
#[test]
fn authored_studies_preserve_peaks_and_the_flower_uses_delayed_local_color() -> Result<()> {
    for (data, peak, total) in [
        (GLOW, 449, 60783),
        (GLINT, 243, 32889),
        (POLLEN, 415, 56162),
    ] {
        let e = Effect::parse(data)?;
        assert_eq!((e.counts.peak, e.counts.total), (peak, total));
        let profile = e.load_profile().unwrap();
        for t in 0..184 {
            let sites = e.frame(t)?;
            assert_eq!(sites.len() as u64, profile[t as usize].commands);
        }
        if peak != 415 {
            let s = e.surface("surface_1").unwrap();
            let mirror = e.surface("link_1").unwrap();
            for i in 0..4 {
                assert!(s.coverage(i).unwrap().touched > 0);
            }
            for t in [60, 74, 87, 105, 128] {
                for i in 0..s.settings.count {
                    near(s.color_at(t, i, BLACK), mirror.color_at(t, i, BLACK));
                }
            }
        }
    }
    let flower = Effect::parse(POLLEN)?;
    let a = flower.surface("surface_1").unwrap();
    let b = flower.surface("link_1").unwrap();
    let mut different = 0;
    for t in 48..130 {
        for i in 0..a.settings.count {
            let c = a.color_at(t, i, BLACK);
            near(c, b.color_at(t + 4, i, BLACK));
            different += usize::from(c != b.color_at(t, i, BLACK));
        }
    }
    assert!(different > 100);
    Ok(())
}
