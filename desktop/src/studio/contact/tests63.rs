//! Create the artwork with Studio controls. No event data or selected handles
//! are injected into the app. Read back evaluated poses to locate the grips.
use super::*;
use mcfx::effect::contact::independent::EventPose;

#[path = "tests64.rs"]
mod clip64;
#[path = "tests65.rs"]
mod ensemble65;

fn water() -> Result<Session> {
    let mut r = motion41_session(&new_project())?;
    for name in [
        "视图",
        "粒子物理",
        "添加发射器",
        "物理环境",
        "添加交互面",
        "材质",
        "水面",
    ] {
        r.click(name);
    }
    Ok(r)
}
fn emitter(r: &Session) -> &Value {
    &r.app.doc["contacts"]["simulation"]["emitters"][0]
}
fn item(r: &Session) -> &Value {
    &emitter(r)["events"][0]
}
fn create() -> Result<Session> {
    let mut r = water()?;
    for name in ["物理图案", "添加图案", "起点"] {
        r.click(name);
    }
    assert!(r.app.glyph_open());
    assert_eq!(item(&r)["event"], "contact");
    assert_eq!(item(&r)["attach"], "surface");
    Ok(r)
}
fn pose(r: &Session) -> EventPose {
    let report = r.app.effect.simulation_report().unwrap();
    let x = report
        .instances
        .iter()
        .find(|x| x.start == r.app.tick)
        .unwrap();
    r.app
        .effect
        .event_pose(x.track, x.event, x.binding, x.start)
        .unwrap()
}
fn screen(r: &Session, v: [f64; 3]) -> Pos2 {
    r.app
        .camera
        .project(r.app.editor.rect.unwrap(), v.map(|x| x as f32))
        .0
}
#[test]
fn inks_can_change_without_retiming_or_editing_the_physics() -> Result<()> {
    let mut r = water()?;
    let events = |r: &Session| {
        r.app
            .effect
            .simulation_report()
            .unwrap()
            .tracks
            .iter()
            .map(|t| t.events.clone())
            .collect::<Vec<_>>()
    };
    let before = events(&r);
    let original = r.app.snapshot.clone();
    for name in ["物理外观", "银丝"] {
        r.click(name);
    }
    assert_eq!(
        emitter(&r)["body_ink"]["particle"],
        "minecraft:dust_color_transition"
    );
    assert_eq!(emitter(&r)["trail"], 2);
    let saved = r.app.snapshot.clone();
    for name in ["独立拖尾", "原版粒子", "末地烛"] {
        r.click(name);
    }
    assert_eq!(emitter(&r)["trail_ink"]["particle"], "minecraft:end_rod");
    assert_eq!(before, events(&r));
    undo(&mut r);
    assert!(saved == r.app.snapshot);
    undo(&mut r);
    assert!(original == r.app.snapshot);
    Ok(())
}
#[test]
fn all_three_grips_are_cancelable_and_have_one_undo_record() -> Result<()> {
    let mut r = create()?;
    let original = r.app.snapshot.clone();
    let n = r.app.undo.len();
    let c = screen(&r, pose(&r).center);
    for (name, from, to) in [
        ("offset", c, c + vec2(12., 9.)),
        ("angle", c + vec2(0., 52.), c + vec2(52., 0.)),
        ("scale", c + vec2(52., -52.), c + vec2(65., -65.)),
    ] {
        motion41_drag(&mut r, from, to, true);
        assert!(original == r.app.snapshot, "Esc {name}");
        motion41_drag(&mut r, from, to, false);
        assert_eq!(r.app.undo.len(), n + 1, "{name}");
        match name {
            "offset" => assert_ne!(item(&r)["offset"], json!([0., 0., 0.])),
            "angle" => assert_eq!(item(&r)["angle"], 90.),
            _ => assert!((item(&r)["scale"].as_f64().unwrap() - 1.25).abs() < 0.001),
        }
        undo(&mut r);
        assert!(original == r.app.snapshot);
    }
    Ok(())
}

#[test]
fn drawing_points_uses_the_visible_event_plane_and_is_undoable() -> Result<()> {
    let mut r = create()?;
    for name in ["图案造型", "图案形状", "自绘点集"] {
        r.click(name);
    }
    assert_eq!(item(&r)["points"].as_array().unwrap().len(), 4);
    let saved = r.app.snapshot.clone();
    let p = pose(&r);
    let at = |x: f64, z: f64| std::array::from_fn(|i| p.center[i] + p.u[i] * x + p.v[i] * z);
    let q = screen(&r, at(0.63, 0.74));
    let modifiers = egui::Modifiers::SHIFT;
    r.modified(vec![Event::PointerMoved(q)], modifiers);
    for pressed in [true, false] {
        r.modified(
            vec![Event::PointerButton {
                pos: q,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            }],
            modifiers,
        );
    }
    r.draw(vec![]);
    let v: [f64; 3] = serde_json::from_value(item(&r)["points"][4].clone())?;
    assert!((v[0] - 0.63).abs() < 0.001 && (v[2] - 0.74).abs() < 0.001 && v[1] == 0.);
    let added = r.app.snapshot.clone();
    let q2 = screen(&r, at(0.42, 0.58));
    motion41_drag(&mut r, q, q2, true);
    assert!(r.app.snapshot == added);
    motion41_drag(&mut r, q, q2, false);
    let v: [f64; 3] = serde_json::from_value(item(&r)["points"][4].clone())?;
    assert!((v[0] - 0.42).abs() < 0.001 && (v[2] - 0.58).abs() < 0.001 && v[1] == 0.);
    undo(&mut r);
    assert!(r.app.snapshot == added);
    undo(&mut r);
    assert!(r.app.snapshot == saved);
    Ok(())
}
#[test]
fn looping_solo_and_clean_view_never_modify_the_saved_project() -> Result<()> {
    let mut r = create()?;
    let original = r.app.snapshot.clone();
    let start = r.app.tick;
    for name in ["独奏图案", "循环图案", "隐藏图案手柄"] {
        r.click(name);
    }
    let (a, b) = r.app.glyph_loop().unwrap();
    assert_eq!(start, a);
    assert!(r.app.physics_solo().is_some());
    r.app.advance(b - a + 2, 60, false);
    assert_eq!(r.app.tick, a + 1);
    r.click("物理调试");
    assert!(r.app.glyph_loop().is_none() && r.app.physics_solo().is_none());
    assert!(original == r.app.snapshot);
    Ok(())
}

#[test]
fn event_shelf_returns_to_the_same_binding_and_camera() -> Result<()> {
    let mut r = create()?;
    for name in ["图案造型", "图案形状", "图案库"] {
        r.click(name);
    }
    let original = r.app.snapshot.clone();
    let before = (r.app.tick, r.app.camera.target);
    let id = item(&r)["pattern"]["source"]["id"].clone();
    r.click("编辑源图案");
    assert!(r.app.parent.is_some());
    assert_eq!(r.app.doc["id"], id);
    r.app.leave_pattern(false)?;
    assert!(r.app.glyph_open());
    assert_eq!(before, (r.app.tick, r.app.camera.target));
    assert!(original == r.app.snapshot);
    Ok(())
}

fn shortcut(r: &mut Session, key: egui::Key, modifiers: egui::Modifiers) {
    for pressed in [true, false] {
        r.modified(
            vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }],
            modifiers,
        );
    }
    r.draw(vec![]);
}

#[test]
fn duplicate_delete_and_trigger_changes_preserve_other_bindings() -> Result<()> {
    let mut r = create()?;
    let original = item(&r).clone();
    let saved = r.app.snapshot.clone();
    shortcut(&mut r, egui::Key::D, egui::Modifiers::COMMAND);
    assert_eq!(emitter(&r)["events"][1], original);
    for name in ["触发事件", "出生"] {
        r.click(name);
    }
    let b = &emitter(&r)["events"][1];
    assert_eq!(b["event"], "born");
    assert_eq!(b["surface"], "");
    assert_eq!(b["attach"], "world");
    assert_eq!(*item(&r), original);
    shortcut(&mut r, egui::Key::Delete, egui::Modifiers::NONE);
    assert!(r.app.snapshot == saved);
    undo(&mut r);
    assert_eq!(emitter(&r)["events"][1]["event"], "born");
    Ok(())
}
