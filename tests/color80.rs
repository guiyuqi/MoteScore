use anyhow::Result;
use mcfx::{
    effect::{
        Effect,
        stroke::{
            palette::{Grade, Mode, Score, Space, Tone, ToneKey, bind, extract, isolate},
            refine::{RefineEdit, edit_refine},
        },
    },
    project::{LibraryLook, Project},
};
use serde_json::{Value, json};
use std::fs;

fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn stems() -> Value {
    let layer = |id: &str, points: Value| {
        json!({"id":id,"source":{"type":"generator","kind":"ink_stroke","settings":{
        "points":points,"count":9}},"schedule":{"type":"repeating","start_tick":0,"end_tick":80,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":1}}}})
    };
    let mut child = layer("bud", json!([[0, 0, 0], [0, 2, 0]]));
    child["source"]["settings"]["bind"] = json!({"parent":"branch","arc":0.25,"tangent":false});
    json!({"format":"mc-particle-effect","id":"autumn","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":80,"loop":false},"emitters":[layer("branch",json!([[0,3,0],[4,3,0]])),child]})
}
fn pair() -> [String; 2] {
    ["branch".into(), "bud".into()]
}
fn score() -> Value {
    let mut d = stems();
    d["color_score"] = json!({"active":"","swatches":[{"id":"red","rgb":[1,0,0]}],
        "schemes":[{"id":"winter","label":"深雪","swatches":[{"id":"red","rgb":[0,0,1]}]}],
        "assets":[{"id":"sun","label":"染秋","grade":{"stops":[{"at":0,"color":"red"},{"at":1,"color":[0,1,0]}]},
        "flow":{"mode":"branch","pace":5,"start":15,"edge":6}}]});
    bind(&d, &pair(), "sun").unwrap()
}
fn eq(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-6, "{x} <> {y}");
}
#[test]
fn attached_fork_matches_at_root_and_all_six_clocks_use_geometry() -> Result<()> {
    for mode in Mode::ALL {
        let mut d = score();
        d["color_score"]["assets"][0]["flow"] = json!({"mode":mode,"start":35,"step":3,"span":16,"edge":4,"pace":4,
            "axis":if mode==Mode::Wave{[1,0,0]}else{[0,0,1]},"center":[0,3,0]});
        let fx = parse(&d)?;
        let at = |id, s| fx.color_passage(id, 60, s).unwrap().begin;
        let a = at("branch", 0.25);
        let b = at("bud", 0.);
        match mode {
            Mode::Sequence => {
                eq(a, 39.);
                eq(b, 38.);
            }
            Mode::Branch => {
                eq(a, 39.);
                eq(a, b);
                eq(at("bud", 1.), 47.);
            }
            Mode::Arrival => {
                eq(at("bud", 1.), 35.);
                eq(at("branch", 1.), 35.);
                eq(at("branch", 0.), 19.);
                eq(at("bud", 0.), 27.);
            }
            Mode::Wave => {
                eq(at("branch", 1.), 51.);
                eq(at("bud", 1.), 39.);
            }
            Mode::Radial => {
                eq(a, b);
                eq(at("bud", 1.), 35. + 4. * 5f64.sqrt());
            }
            Mode::Ring => {
                eq(a, 35.);
                eq(at("bud", 0.5), 37.);
            }
        }
    }
    Ok(())
}
#[test]
fn local_mask_delay_reverse_and_a_bounded_travelling_band() -> Result<()> {
    let mut d = score();
    d["emitters"][1]["refine"]["color"] =
        json!({"style":"sun","reverse":true,"delay":3,"amount":0.8,"mask":[[0,0],[0.5,0.5],[1,1]]});
    d["color_score"]["assets"][0]["flow"]["hold"] = json!(5);
    let fx = parse(&d)?;
    let p = |t, a| fx.color_passage("bud", t, a).unwrap();
    eq(p(50, 0.).begin, 33.);
    eq(p(50, 1.).begin, 23.);
    eq(p(24, 1.).full, 29.);
    eq(p(24, 1.).end.unwrap(), 40.);
    eq(p(50, 0.).weight, 0.);
    eq(p(31, 1.).weight, 0.8);
    eq(p(34, 0.5).weight, 0.4);
    eq(p(37, 1.).weight, 0.4);
    eq(p(41, 1.).weight, 0.);
    Ok(())
}
#[test]
fn palette_variants_perceptual_midpoint_and_frozen_copy() -> Result<()> {
    let d = score();
    let a = Score::read(&d)?;
    let mut g = a.assets[0].grade.clone();
    let c = g.gradient(&a, 0.5).unwrap();
    assert!(c[0] > 0.8 && c[1] > 0.62 && c[2] < 0.01);
    g.space = Space::Rgb;
    assert_eq!(g.gradient(&a, 0.5), Some([0.5, 0.5, 0.]));
    let mut other = isolate(&d, "bud", "private")?;
    let fx = parse(&d)?;
    let before = fx.sampling_delta(&parse(&other)?)?;
    assert!(before.identical && before.resized + before.recolored == 0);
    other["color_score"]["active"] = json!("winter");
    let variant = parse(&other)?;
    let after = fx.sampling_delta(&variant)?;
    assert!(after.identical && after.resized == 0 && after.recolored > 0);
    for (a, b) in fx
        .frame(65)?
        .iter()
        .zip(variant.frame(65)?)
        .filter(|(a, _)| a.emitter == "bud")
    {
        assert_eq!(a.dust.color, b.dust.color);
    }
    Ok(())
}
#[test]
fn key_edits_preserve_mask_timing_and_selected_stops() -> Result<()> {
    let mut d = score();
    let mut grade = Grade::default();
    for (tick, lightness) in [(35, 0.25), (5, -0.3), (5, -0.15)] {
        grade.put_key(ToneKey {
            tick,
            tone: Tone {
                lightness,
                ..Default::default()
            },
            smooth: true,
        });
    }
    eq(grade.at(0).lightness, 0.);
    eq(grade.at(20).lightness, 0.05);
    eq(grade.at(60).lightness, 0.25);
    d["emitters"][1]["refine"]["color"]["grade"] = json!(grade);
    let e = edit_refine(
        &d,
        &["bud".into()],
        &[RefineEdit::Balance {
            delta: Tone {
                lightness: 0.1,
                ..Default::default()
            },
        }],
    )?;
    let t = &e["emitters"][1]["refine"]["color"];
    assert_eq!(t["style"], "sun");
    eq(
        t["grade"]["keys"][1]["tone"]["lightness"].as_f64().unwrap(),
        0.35,
    );
    assert_eq!(e["color_score"], d["color_score"]);
    let b = parse(&d)?.sampling_delta(&parse(&e)?)?;
    assert!(b.identical && b.resized == 0 && b.recolored > 0);
    Ok(())
}
#[test]
fn extract_preserves_staggered_marks_and_rejects_data_loss() -> Result<()> {
    let mut d = stems();
    for i in 0..2 {
        d["emitters"][i]["refine"] = json!({"base":{"size":0.81},"sweep":{"from":0,"to":1,
            "start":15-3*i,"end":52-3*i,"radius":0.22,"look":{"size":1.3,"tint":[0.5,0.7,0.8],"mix":0.75}}});
    }
    let b = extract(&d, &pair(), "frost", "凝霜")?;
    assert_eq!(b["emitters"][1]["refine"]["color"]["sweep_delay"], -3);
    let delta = parse(&d)?.sampling_delta(&parse(&b)?)?;
    assert!(delta.identical && delta.recolored + delta.resized == 0);
    d["emitters"][0]["refine"]["base"]["gain"] = json!(0.4);
    assert!(extract(&d, &pair(), "frost", "凝霜").is_err());
    assert!(extract(&b, &pair(), "frost", "凝霜").is_err());
    Ok(())
}
#[test]
fn fast_path_is_equivalent_and_rejects_dangling_swatches_without_mutation() -> Result<()> {
    let d = score();
    let mut b = d.clone();
    b["color_score"]["assets"][0]["ink"] = json!({"base":{"size":0.6}});
    b["color_score"]["master"] = json!({"tone":{"hue":-48,"warmth":0.3}});
    let mut fx = parse(&d)?;
    let bytes = serde_json::to_vec(&b)?;
    assert!(fx.try_refine_edit(&serde_json::to_vec(&d)?, &bytes)?);
    let golden = parse(&b)?;
    let delta = golden.sampling_delta(&fx)?;
    assert!(delta.identical && delta.resized + delta.recolored == 0);
    assert_eq!(json!(golden.finish_stats()), json!(fx.finish_stats()));
    b["color_score"]["swatches"] = json!([]);
    assert!(
        fx.try_refine_edit(&bytes, &serde_json::to_vec(&b)?)
            .is_err()
    );
    assert_eq!(golden.frame(47)?, fx.frame(47)?);
    let a = stems();
    let mut m = a.clone();
    m["color_score"] = json!({"master":{"tone":{"lightness":-0.35}}});
    let delta = parse(&a)?.sampling_delta(&parse(&m)?)?;
    assert!(delta.identical && delta.resized == 0 && delta.recolored == delta.compared);
    Ok(())
}
#[test]
fn invalid_clocks_recursion_duplicate_keys_and_missing_links_are_rejected() {
    let d = score();
    for (ptr, value) in [
        ("/color_score/assets/0/flow", json!({"mode":"spiral"})),
        ("/color_score/assets/0/flow", json!({"axis":[0,0,0]})),
        ("/color_score/assets/0/flow", json!({"start":80})),
        (
            "/color_score/assets/0",
            json!({"id":"sun","label":"嵌套","ink":{"color":{"style":"sun"}}}),
        ),
        (
            "/color_score/assets/0",
            json!({"id":"sun","label":"重排","ink":{"locked":false}}),
        ),
        ("/color_score/active", json!("missing")),
        (
            "/color_score/assets/0/grade",
            json!({"keys":[{"tick":2,"tone":{}},{"tick":2,"tone":{}}]}),
        ),
        (
            "/color_score/assets/0/grade",
            json!({"stops":[{"at":0.3,"color":"missing"}]}),
        ),
        (
            "/emitters/1/refine/color",
            json!({"mask":[[0.2,1],[0.2,0]]}),
        ),
        ("/emitters/1/refine/color", json!({"style":"missing"})),
        (
            "/emitters/1/refine/color",
            json!({"grade":{"tone":{"mix":-0.1}}}),
        ),
    ] {
        let mut x = d.clone();
        x["color_score"]["active"] = json!("");
        *x.pointer_mut(ptr).expect("test field") = value;
        assert!(parse(&x).is_err(), "{ptr} {x}");
    }
}
#[test]
fn library_preview_impact_conflict_refresh_and_standalone_export() -> Result<()> {
    let root = std::env::temp_dir().join(format!(
        "mcfx-looks-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir_all(root.join("src/game"))?;
    fs::write(
        root.join("src/game/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    fs::write(
        root.join("project.json"),
        r#"{"minecraft_version":"1.21.8","id":"game","namespace":"game","datapack":"src/game"}"#,
    )?;
    let mut p = Project::open(&root)?;
    let mut a = LibraryLook::capture(&Score::read(&score())?, "sun")?;
    let first = p.save_look(&a, None)?;
    assert!(p.save_look(&a, None).is_err());
    assert!(p.read_look("../sun").is_err());
    assert_eq!(p.looks, ["sun"]);
    let original = bind(&a.import(&stems(), "light", false)?, &pair(), "light")?;
    let old = serde_json::to_vec(&original)?;
    p.save("autumn", &old, None)?;
    let users = p.look_users(&a)?;
    assert!(
        users.len() == 1 && !users[0].outdated && !users[0].edited && users[0].layers == pair()
    );
    let mut local = original.clone();
    local["color_score"]["assets"][0]["ink"]["base"]["size"] = json!(0.72);
    p.save("autumn", &serde_json::to_vec(&local)?, Some(&old))?;
    a.asset.grade.tone.hue = 90.;
    assert!(p.look_users(&a)?[0].outdated && p.look_users(&a)?[0].edited);
    let latest = p.save_look(&a, Some(&first))?;
    assert!(p.save_look(&a, Some(&first)).is_err());
    assert_eq!(p.read_look("sun")?.1, latest);
    let review = a.import(&original, "light", true)?;
    assert!(
        parse(&original)?
            .sampling_delta(&parse(&review)?)?
            .recolored
            > 0
    );
    assert!(a.import(&original, "light", false).is_err());
    assert!(a.import(&score(), "sun", true).is_err());
    fs::remove_dir_all(&root)?;
    assert!(parse(&original)?.frame(50)?.len() > 1);
    Ok(())
}

#[test]
fn global_and_group_draft_changes_are_complete_and_graded_only() -> Result<()> {
    use mcfx::{
        effect::stroke::palette::{GradePatch, GradeTarget},
        exchange::Draft,
    };
    let mut source = score();
    let d = Draft::copy(&source, &Default::default())?;
    let tune = Tone {
        warmth: 0.28,
        saturation: 1.05,
        ..Default::default()
    };
    let shared = GradePatch::balanced(&source, Some("sun"), tune)?;
    assert_eq!(shared["emitters"], source["emitters"]);
    assert_eq!(
        shared["color_score"]["assets"][0]["flow"],
        source["color_score"]["assets"][0]["flow"]
    );
    let group = GradeTarget::Shared("sun".into());
    let single = GradeTarget::Local("branch".into());
    group.check(&source, &shared)?;
    assert!(GradeTarget::Master.check(&source, &shared).is_err());
    let edits = [
        RefineEdit::Lock { locked: true },
        RefineEdit::Balance { delta: tune },
    ];
    let local = edit_refine(&source, &pair()[..1], &edits)?;
    single.check(&source, &local)?;
    assert!(
        single
            .check(&source, &edit_refine(&source, &pair(), &edits)?)
            .is_err()
    );
    assert!(group.check(&source, &local).is_err());
    let mut moved = local;
    moved["emitters"][0]["refine"]["color"]["delay"] = json!(15);
    assert!(single.check(&source, &moved).is_err());
    let finished = GradePatch::balanced(&shared, None, tune)?;
    GradeTarget::Master.check(&shared, &finished)?;
    assert!(group.check(&source, &finished).is_err());
    let delta = parse(&source)?.sampling_delta(&parse(&finished)?)?;
    assert!(delta.identical && delta.output_resized == 0 && delta.output_recolored > 0);
    let patch = d.patch(&finished)?;
    assert_eq!(patch["format"], "mcfx-grading-patch-v1");
    let next = d.preview(&patch.to_string())?;
    assert_eq!(next.document, finished);
    assert_eq!(next.emitters, pair());
    let mut forged = patch.clone();
    forged["grading"]["shared"]["sun"]["origin"] = json!("other");
    assert!(d.preview(&forged.to_string()).is_err());
    let mut wrong = finished.clone();
    wrong["color_score"]["assets"][0]["flow"]["start"] = json!(10);
    assert!(d.patch(&wrong).is_err());
    assert!(GradePatch::balanced(&source, Some("ghost"), tune).is_err());
    source["emitters"][0]["enabled"] = json!(false);
    assert!(GradePatch::balanced(&source, Some("sun"), tune).is_err());
    source["emitters"][0]["enabled"] = json!(true);
    source["emitters"][1]["refine"]["locked"] = json!(false);
    assert!(GradePatch::balanced(&source, None, tune).is_err());
    let old = stems();
    let ticket = Draft::copy(&old, &Default::default())?;
    let tinted = GradePatch::balanced(&old, None, tune)?;
    GradeTarget::Master.check(&old, &tinted)?;
    single.check(&old, &edit_refine(&old, &pair()[..1], &edits)?)?;
    assert_eq!(
        ticket
            .preview(&ticket.patch(&tinted)?.to_string())?
            .document,
        tinted
    );
    Ok(())
}
