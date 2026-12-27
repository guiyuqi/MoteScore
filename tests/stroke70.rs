//! The same sampled material must reach the viewport, the cost model and the
//! command exporter. All assertions inspect compiled effects or public tools.
use anyhow::Result;
use mcfx::effect::{
    Effect, PROTECTED_INDEX,
    stroke::{self, Stroke},
    vision::Brush,
};
use serde_json::{Value, json};

fn doc(mut settings: Value) -> Value {
    if settings.get("points").is_none() {
        settings["points"] = json!([[0, 0, 0], [0.1, 0, 0], [1, 0, 0], [8, 0, 0]]);
    }
    json!({"format":"mc-particle-effect","id":"pen","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":40,"loop":false},
        "emitters":[{"id":"line","schedule":{"type":"repeating","start_tick":0,"end_tick":40,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":1}}},
        "source":{"type":"generator","kind":"ink_stroke","settings":settings}}]})
}
fn parse(value: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(value)?)
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} != {b}")
}

#[test]
fn arc_independent_of_distance_between_controls_and_point_budget() -> Result<()> {
    let mut d = doc(json!({"count":9,"protect":[0.25],"style":{
        "colors":[[0,[1,0,0]],[1,[0,0,1]]],"grain":[[0,0.5],[1,1.5]]
    }}));
    let mut ids = vec![];
    for count in [9, 23, 60] {
        d["emitters"][0]["source"]["settings"]["count"] = json!(count);
        let pen: Stroke = serde_json::from_value(d["emitters"][0]["source"]["settings"].clone())?;
        for (i, p) in pen.centerline(9).into_iter().enumerate() {
            close(p[0], i as f64)
        }
        let e = parse(&d)?;
        let all = e.brush_points(0)?;
        assert_eq!(all.len(), count);
        for v in &all {
            let s = v.position[0] / 8.;
            close(v.color[0], 1. - s);
            close(v.scale, 0.5 + s);
        }
        let p = all
            .iter()
            .find(|v| (v.position[0] - 2.).abs() < 1e-8)
            .unwrap();
        assert_ne!(p.index & PROTECTED_INDEX, 0);
        let now = all.into_iter().map(|v| v.id).collect::<Vec<_>>();
        assert!(now.starts_with(&ids));
        ids = now;
    }
    Ok(())
}

#[test]
fn birth_clock_costs_and_pen_front_agree_in_both_directions() -> Result<()> {
    for mode in ["forward", "reverse", "center"] {
        let d = doc(
            json!({"count":32,"write":{"start":3,"duration":16,"hold":4,"fade":6,"ease":0.0,"tip":2,"direction":mode}}),
        );
        let e = parse(&d)?;
        assert!(e.frame(2)?.is_empty());
        for t in 3..19 {
            let f = (t - 3) as f64 / 16.;
            let points = e.brush_points(t)?;
            let tip = points.iter().find(|p| p.id == 16383).unwrap();
            let pos = tip.position[0];
            close(
                pos,
                match mode {
                    "forward" => 8. * f,
                    "reverse" => 8. * (1. - f),
                    _ => 4. + 4. * f,
                },
            );
            assert!(points.iter().filter(|p| p.id < 8192).all(|p| {
                let u = p.position[0] / 8.;
                match mode {
                    "forward" => u <= f + 1e-8,
                    "reverse" => u >= 1. - f - 1e-8,
                    _ => (u - 0.5).abs() <= 0.5 * f + 1e-8,
                }
            }));
        }
        assert_eq!(e.frame(19)?.len(), 30);
        assert_eq!(e.frame(22)?.len(), 30);
        close(e.frame(26)?[0].dust.scale, 0.5);
        assert!(e.frame(29)?.is_empty());
        let mut total = 0;
        for tick in 0..40 {
            let sites = e.frame(tick)?;
            let count = sites.len();
            total += count;
            assert!(count <= 32);
            assert_eq!(count as u64, e.family_tick("line", tick).unwrap().commands);
            assert_eq!(
                sites.iter().map(|p| p.dust.max_age()).max().unwrap_or(0),
                e.lifetimes()[tick as usize]
            );
        }
        assert_eq!(total, e.counts.total);
    }
    Ok(())
}

#[test]
fn painted_arc_survives_editing_and_nearest_lower_budget() -> Result<()> {
    let mut d = doc(json!({"count":33}));
    let e = parse(&d)?;
    let points = e.brush_points(0)?;
    let p = points
        .iter()
        .find(|p| (p.position[0] - 2.25).abs() < 1e-8)
        .unwrap();
    let mut b = Brush::from_point(p);
    b.weights.insert(p.id, 1.);
    b.color = Some([1., 0., 0.]);
    d["vision"] = json!({"brushes":[b]});
    for count in [33, 9, 65] {
        let pen = &mut d["emitters"][0]["source"]["settings"];
        pen["count"] = count.into();
        pen["points"] = json!([[0, 0, 0], [16, 0, 0]]);
        let e = parse(&d)?;
        let stats = &e.vision_report().unwrap().brushes[0];
        assert_eq!((stats.matched, stats.missing, stats.stale), (40, 0, false));
        let colored = e
            .frame(0)?
            .into_iter()
            .find(|p| p.dust.color == [1., 0., 0.])
            .unwrap();
        close(colored.position[0], if count == 9 { 4. } else { 4.5 });
    }
    Ok(())
}

#[test]
fn concave_fill_does_not_bridge_a_notch_or_duplicate_the_seam() -> Result<()> {
    let d = doc(
        json!({"points":[[0,0,0],[4,0,0],[4,1,0],[1,1,0],[1,4,0],[0,4,0]],"count":81,"smooth":0,"closed":true,"fill":true}),
    );
    let p = parse(&d)?.brush_points(0)?;
    assert_eq!(p.len(), 81);
    assert_eq!(p.iter().filter(|v| v.position == [0.; 3]).count(), 1);
    assert_eq!(p.iter().filter(|v| v.id >= 8192).count(), 27);
    for item in p.iter().filter(|v| v.id >= 8192) {
        let [x, y, z] = item.position;
        assert!(x > 0. && y > 0. && (x < 1. || y < 1.) && x < 4. && y < 4. && z == 0.);
    }
    Ok(())
}

#[test]
fn changing_density_keeps_anchors_and_identical_motion() -> Result<()> {
    let mut d = doc(
        json!({"count":32,"protect":[0.25,0.75],"wind":{"vector":[0,1,0],"phase":0.1,"period":20}}),
    );
    let e = parse(&d)?;
    d["emitters"][0]["density"] = json!({"const":0.125});
    let sparse = parse(&d)?;
    let retained = sparse.frame(5)?;
    assert_eq!(retained.len(), 4);
    assert!(retained.iter().all(|p| p.index & PROTECTED_INDEX != 0));
    for (a, b) in retained.iter().zip(sparse.frame(25)?) {
        close(a.position[1], b.position[1]);
    }
    assert_ne!(retained, sparse.frame(10)?);
    for p in retained {
        assert!(e.frame(5)?.contains(&p));
    }
    Ok(())
}

#[test]
fn styles_are_valid_deterministic_and_serializable() -> Result<()> {
    let presets = stroke::presets();
    assert_eq!(presets.len(), 9);
    for (name, style) in presets {
        style.validate()?;
        assert_eq!(name, style.name);
        let d = doc(json!({"count":48,"style":style}));
        let a = parse(&d)?;
        let b = parse(&d)?;
        assert_eq!(a.frame(0)?, b.frame(24)?);
        assert!(a.frame(0)?.len() <= 48);
        let p: Stroke = serde_json::from_value(d["emitters"][0]["source"]["settings"].clone())?;
        assert_eq!(
            p,
            serde_json::from_value::<Stroke>(serde_json::to_value(&p)?)?
        );
    }
    Ok(())
}

#[test]
fn tip_budget_and_noisy_line_stay_bounded() -> Result<()> {
    let d = doc(
        json!({"count":14,"points":[[0,0,0],[0,0,0],[0,1,0],[0,1,0],[0,1,3]],
        "style":{"width":[[0,1],[1,2]],"feather":0.4,"scatter":0.14,"twist":240},"normal":[0,1,0],
        "write":{"tip":3,"duration":29,"glow":0.8}}),
    );
    let e = parse(&d)?;
    for t in 0..40 {
        let row = e.frame(t)?;
        assert!(!row.is_empty() && row.len() <= 14);
        assert!(row.iter().all(
            |p| p.position.iter().all(|x| x.is_finite()) && (0.01..=4.).contains(&p.dust.scale)
        ));
        assert_eq!(row, e.frame(t)?);
    }
    Ok(())
}

#[test]
fn copying_rig_preserves_bind_positions_and_follows_its_action() -> Result<()> {
    let fish: Value = serde_json::from_str(include_str!("../examples/dian69.mcfx.json"))?;
    let rig = &fish["emitters"][1]["source"]["settings"];
    let mut points = vec![];
    for p in rig["points"].as_array().unwrap().iter().take(3) {
        points.push(p["at"].clone())
    }
    let d = doc(json!({"rig":rig,"points":points,"count":9}));
    let stroke: Stroke = serde_json::from_value(d["emitters"][0]["source"]["settings"].clone())?;
    let e = parse(&d)?;
    let a = e.frame(1)?;
    let b = e.frame(12)?;
    assert_ne!(a, b);
    assert_eq!(a[0].position, stroke.centerline_at(1, 9)[0]);
    assert_eq!(b[1].position, stroke.centerline_at(12, 9)[8]);
    Ok(())
}

#[test]
fn malformed_strokes_fail_before_baking() {
    for input in [
        json!({"points":[[0,0,0],[0,0,0]]}),
        json!({"count":2049}),
        json!({"smooth":-1}),
        json!({"normal":[0,0,0]}),
        json!({"fill":true}),
        json!({"protect":[0.5],"count":2}),
        json!({"style":{"colors":[[0,[0,0,2]]]}}),
        json!({"style":{"density":[[0.5,1],[0.4,1]]}}),
        json!({"write":{"tip":17}}),
        json!({"write":{"duration":20,"tip":5},"count":6}),
        json!({"write":{"direction":"invalid"}}),
        json!({"wind":{"period":0}}),
    ] {
        assert!(parse(&doc(input.clone())).is_err(), "{input}");
    }
}

#[test]
fn array_copies_keep_distinct_arc_bindings_through_lod() -> Result<()> {
    let mut d = doc(json!({"count":33}));
    d["emitters"][0]["modifiers"] = json!([{"type":"radial","settings":{"copies":{"const":2},"distance":{"const":1},"phase_deg":{"const":0},"turns":{"const":0}}}]);
    let e = parse(&d)?;
    let p = e.brush_points(0)?;
    let pick = p.iter().find(|v| v.id == 16384 + 4096).unwrap();
    let mut paint = Brush::from_point(pick);
    paint.weights.insert(pick.id, 1.);
    paint.color = Some([0., 1., 0.]);
    d["vision"] = json!({"brushes":[paint]});
    d["emitters"][0]["source"]["settings"]["count"] = 9.into();
    d["emitters"][0]["density"] = json!({"const":0.5});
    let resized = parse(&d)?;
    let first = resized.frame(0)?;
    assert_eq!(first.len(), 10);
    assert_eq!(
        first
            .iter()
            .filter(|p| p.dust.color == [0., 1., 0.])
            .count(),
        1
    );
    assert!(first[..5].iter().all(|p| p.dust.color == [1.; 3]));
    let marked = resized.vision_frame(0, false);
    let id = marked.iter().find(|p| p.brushes == [0]).unwrap().id;
    assert_eq!(id, pick.id);
    Ok(())
}

#[test]
fn sparse_glow_follows_the_newest_material_without_extra_commands() -> Result<()> {
    let e = parse(&doc(
        json!({"count":3,"write":{"duration":30,"glow":0.8,"ease":0}}),
    ))?;
    let first = e.frame(12)?;
    let second = e.frame(27)?;
    assert_eq!((first.len(), second.len(), e.frame(30)?.len()), (1, 2, 3));
    close(first[0].dust.scale, 1.8);
    close(second[0].dust.scale, 1.);
    close(second[1].dust.scale, 1.8);
    assert!(e.frame(30)?.iter().all(|p| p.dust.scale == 1.));
    Ok(())
}

#[test]
fn curved_budget_refines_a_bend_before_straight_runs() -> Result<()> {
    let e = parse(&doc(
        json!({"count":3,"smooth":0,"points":[[0,0,0],[0,2,0],[4,2,0]]}),
    ))?;
    let pos = e.frame(0)?[2].position;
    close(pos[0], 0.);
    close(pos[1], 2.);
    Ok(())
}
