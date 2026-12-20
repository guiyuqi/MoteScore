use anyhow::Result;
use mcfx::{
    effect::{
        Effect,
        trajectory::{Form, Settings},
    },
    observer::Profile,
    pack,
    project::Project,
    skill::{
        Skill,
        shade::{self, IDS},
    },
    style::{Look, Role, Style},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn doc(s: &Settings, n: u32) -> Value {
    let mut d = shade::pattern(0);
    d["emitters"] = json!([shade::layer(s, n)]);
    d["timeline"]["duration_ticks"] = json!(n);
    d
}
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}

#[test]
fn all_forms_share_geometry_budget_and_export() -> Result<()> {
    for form in Form::ALL {
        let mut s = Settings::preset(form);
        let d = doc(&s, 24);
        let e = parse(&d)?;
        let mut count = 0;
        for t in 0..24 {
            let frame = e.frame(t)?;
            count += frame.len();
            assert!(frame.len() <= s.cap as usize);
            assert_eq!(
                frame.len() as u64,
                e.load_profile().unwrap()[t as usize].commands
            );
            assert_eq!(
                frame.len() as u64,
                e.layer_profile("stroke").unwrap()[t as usize].requested
            );
        }
        assert!(count > 10);
        let b = serde_json::to_vec(&d)?;
        let out = pack::compile(&b, "stroke")?;
        assert_eq!(out.stats["particle_commands"], count);
        s.reverse = true;
        assert_eq!(s.sections(0)[0].u, 1.);
        s.density = [0.; 3];
        assert!(parse(&doc(&s, 24))?.frame(0)?.is_empty());
        s.spacing = 0.;
        assert!(parse(&doc(&s, 24)).is_err());
    }
    Ok(())
}
#[test]
fn arc_length_and_uv_stops_survive_parent_scale() -> Result<()> {
    let mut s = Settings::preset(Form::Beam);
    s.colors = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    s.width = [0., 0.5, 0.];
    s.rows = 3;
    s.cap = 140;
    s.edge_density = 1.;
    s.edge = [0.5; 3];
    s.spacing = 0.25;
    let mut d = doc(&s, 2);
    d["transform"] = json!({"scale":{"const":[1.,1.,2.]}});
    let e = parse(&d)?;
    let f = e.frame(0)?;
    let main: Vec<_> = f.iter().filter(|a| a.dust.role == Role::Main).collect();
    assert_eq!(main.len(), 41);
    for (i, p) in main.iter().enumerate() {
        assert!((p.position[2] - i as f64 * 0.25).abs() < 1e-8);
    }
    for i in 0..3 {
        assert_eq!(main[20 * i].dust.color, s.colors[i]);
    }
    let edge = f
        .iter()
        .find(|a| a.dust.role == Role::Edge && a.position[2] == 5.)
        .unwrap();
    assert_eq!(edge.dust.color, [0., 0.5, 0.]);
    assert!(edge.dust.scale < main[20].dust.scale);
    Ok(())
}
#[test]
fn poses_are_interpolated_and_inserted_for_every_key() -> Result<()> {
    let mut s = Settings::preset(Form::Ribbon);
    let mut p = s.points.clone();
    p[1][0] += 2.;
    s.pose(6, p);
    assert!((s.controls_at(3)[1][0] - s.points[1][0] - 1.).abs() < 1e-8);
    s.insert(0);
    assert_eq!(s.keys[0].points.len(), 5);
    assert!(parse(&doc(&s, 12)).is_ok());
    s.keys[0].points.pop();
    assert!(parse(&doc(&s, 12)).is_err());
    Ok(())
}
#[test]
fn moving_origin_carries_distance_and_frozen_history() -> Result<()> {
    let mut s = Settings::preset(Form::Beam);
    s.spacing = 0.5;
    s.follow = true;
    let still = parse(&doc(&s, 11))?;
    assert_eq!(still.frame(0)?.len(), 1);
    assert!(still.frame(10)?.is_empty());
    let moving = |s: &Settings, x: f64| {
        let mut d = doc(s, 11);
        d["motion"] = json!({"kind":"polyline","points":[[0.,0.,0.],[x,0.,0.]],"ping_pong":false});
        parse(&d)
    };
    let slow = moving(&s, 2.1)?;
    let positions: Vec<_> = (0..11)
        .flat_map(|t| slow.frame(t).unwrap())
        .map(|p| p.position[0])
        .collect();
    assert_eq!(positions.len(), 5);
    for (i, x) in positions.iter().enumerate() {
        assert!((x - 0.5 * i as f64).abs() < 1e-6);
    }
    s.tail = 3;
    let e = moving(&s, 40.)?;
    let row = e.frame(2)?;
    assert!(
        row.iter()
            .any(|q| q.dust.role == Role::After && q.position[0] <= 4.)
    );
    assert!(
        row.iter()
            .filter(|q| q.dust.role != Role::After)
            .all(|q| q.position[0] > 4.)
    );
    s.cap = 4;
    let e = moving(&s, 100.)?;
    assert!(e.path_limits("stroke").unwrap() > 0);
    for t in 1..11 {
        assert_eq!(e.frame(t)?.len(), 4);
    }
    assert!((e.frame(10)?.last().unwrap().position[0] - 100.).abs() < 1e-7);
    Ok(())
}
#[test]
fn style_follow_detach_and_conflict() -> Result<()> {
    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let dir = Temp(std::env::temp_dir().join(format!("mcfx-shade-{}", std::process::id())));
    let root = &dir.0;
    fs::create_dir(root)?;
    fs::create_dir(root.join("pack"))?;
    fs::write(
        root.join("project.json"),
        br#"{"id":"s","namespace":"s","minecraft_version":"1.21.8","datapack":"pack"}"#,
    )?;
    fs::write(
        root.join("pack/pack.mcmeta"),
        br#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut p = Project::open(root)?;
    let mut style = shade::theme(0);
    let first = p.save_style(&style, None)?;
    assert_eq!(p.styles, ["ivory"]);
    let mut k = Skill::shade(0);
    let old = k.resolve(None)?;
    k.tracks[0].looks = vec![Look::Reference(style.id.clone())];
    assert!(k.resolve(None).is_err());
    let frozen = k.resolve(Some(&p))?;
    assert_eq!(old.revision, frozen.revision);
    assert_eq!(old.revision, frozen.doc.resolve(None)?.revision);
    style.inks[0].color = [0., 0., 1.];
    p.save_style(&style, Some(&first))?;
    assert_ne!(k.resolve(Some(&p))?.revision, frozen.revision);
    assert!(p.save_style(&shade::theme(0), Some(&first)).is_err());
    assert_eq!(p.read_style("ivory")?, style);
    style.id = "../bad".into();
    assert!(p.save_style(&style, None).is_err());
    style = shade::theme(1);
    style.inks[0].particle = "minecraft:unknown".into();
    assert!(style.validate().is_err());
    Ok(())
}
#[test]
fn five_strokes_preserve_temper_decisions() -> Result<()> {
    for i in 0..4 {
        let d: Value = serde_json::from_slice(&fs::read(format!(
            "examples/shade/{}.mcfx.json",
            shade::PATTERNS[i]
        ))?)?;
        assert_eq!(d, shade::pattern(i));
        let b = fs::read(format!("examples/shade/{}.style.json", shade::THEMES[i]))?;
        assert_eq!(Style::parse(&b)?, shade::theme(i));
    }
    for (i, id) in IDS.iter().enumerate() {
        let mut skill = Skill::parse(&fs::read(format!("examples/shade/{id}.skill.json"))?)?;
        assert_eq!(skill, Skill::shade(i));
        let new = skill.resolve(None)?.simulate()?;
        let old = Skill::temper(i).resolve(None)?.simulate()?;
        let decisions = |r: &mcfx::skill::Run| {
            r.decisions
                .iter()
                .map(|a| (a.tick, a.slot, a.target, a.verdict))
                .collect::<Vec<_>>()
        };
        assert_eq!(decisions(&new), decisions(&old));
        let stats = &new.playback.stats;
        assert_eq!(stats["area_hits"], if i == 4 { 24 } else { 1 });
        assert_eq!(stats["particle_commands"], [117, 169, 170, 146, 3612][i]);
        assert_eq!(stats["dropped_sites"], 0);
        skill.tracks[0].paint_slot = Some(17);
        assert!(skill.resolve(None).is_err());
    }
    Ok(())
}
#[test]
fn observer_matches_five_strokes() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_SHADE_STUDY") else {
        return Ok(());
    };
    let mut totals = [0, 0, 0];
    for (k, case) in ["arc", "pair", "pair", "cross", "duel"].iter().enumerate() {
        let mut p = Profile::open(&Path::new(&root).join(case).join("profile.zip"))?;
        let mut skill = Skill::shade(k);
        let a = p.compare_skill(&skill.resolve(None)?)?;
        assert_eq!(a.differences, 0, "{}", a.summary());
        totals[0] += a.runs;
        totals[1] += a.ticks;
        totals[2] += a.decisions;
        skill.tracks[0].looks.clear();
        assert!(p.compare_skill(&skill.resolve(None)?).is_err());
    }
    assert_eq!(totals, [20, 3960, 400]);
    Ok(())
}
