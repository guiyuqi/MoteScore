//! Interactions start in a blank Studio document. Only clicks, drags, keys and
//! the regular undo path create or mutate the saved surfaces.
use super::*;
use mcfx::effect::contact::{Shape, surface::Mode};

fn surface() -> Result<Session> {
    let mut r = motion41_session(&new_project())?;
    for name in ["视图", "交互造型", "添加交互面", "启用造型"] {
        r.click(name);
    }
    r.draw(vec![]);
    let s = r
        .app
        .effect
        .contact_surface(0, r.app.tick)
        .context("缺少交互面")?
        .0;
    assert_eq!(s.shape, Shape::Panel);
    assert_eq!(s.design.as_ref().unwrap().mode, Mode::Outline);
    assert!(r.app.effect.surface_stats(0).unwrap().emitted > 0);
    Ok(r)
}

fn key(r: &mut Session, key: egui::Key, modifiers: egui::Modifiers) {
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
fn design(r: &Session) -> &Value {
    &r.app.doc["contacts"]["surfaces"][0]["design"]
}

#[test]
fn appearance_copy_bake_and_undo_keep_the_original_collider() -> Result<()> {
    let mut r = surface()?;
    for name in ["面样式", "双边", "竹青", "隐藏输出层原造型"] {
        r.click(name);
    }
    r.draw(vec![]);
    assert_eq!(design(&r)["mode"], "rails");
    assert_eq!(design(&r)["replace"], true);
    let before = r.app.snapshot.clone();
    key(&mut r, egui::Key::D, egui::Modifiers::COMMAND);
    let a = &r.app.doc["contacts"]["surfaces"][0];
    let b = &r.app.doc["contacts"]["surfaces"][1];
    assert_eq!(a["design"], b["design"]);
    assert_ne!(a["id"], b["id"]);
    undo(&mut r);
    assert!(r.app.snapshot == before);
    r.click("将此刻外观转为点集");
    r.draw(vec![]);
    assert_eq!(design(&r)["mode"], "hidden");
    assert_eq!(
        r.app.doc["emitters"][1]["source"]["points"]
            .as_array()
            .unwrap()
            .len(),
        20
    );
    assert_eq!(r.app.doc["emitters"][1]["output"]["point_color"], "replace");
    undo(&mut r);
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn motion_handles_cancel_then_commit_one_transaction() -> Result<()> {
    let mut r = surface()?;
    r.click("交互面动画");
    r.draw(vec![]);
    assert!(r.app.design_motion_open());
    let before = r.app.snapshot.clone();
    let undo_depth = r.app.undo.len();
    let pose = r.app.effect.surface_pose(0, r.app.tick).unwrap();
    let rect = r.app.editor.rect.unwrap();
    let c = r.app.camera.project(rect, pose.center.map(|x| x as f32)).0;
    r.click("隐藏交互面手柄");
    assert!(r.app.contact.hide_surfaces);
    motion41_drag(&mut r, c, c + vec2(0., 12.), false);
    assert!(r.app.snapshot == before);
    r.click("隐藏交互面手柄");
    assert!(!r.app.contact.hide_surfaces);
    let c = r.app.camera.project(rect, pose.center.map(|x| x as f32)).0;
    for (grip, from, to) in [
        ("offset", c, c + vec2(15., -9.)),
        ("angle", c + vec2(0., 58.), c + vec2(58., 0.)),
        ("pivot", c + vec2(-18., -18.), c + vec2(-34., -18.)),
        ("scale", c + vec2(58., -58.), c + vec2(79., -79.)),
    ] {
        motion41_drag(&mut r, from, to, true);
        assert!(r.app.snapshot == before, "Esc {grip}");
        motion41_drag(&mut r, from, to, false);
        assert_eq!(r.app.undo.len(), undo_depth + 1, "{grip}");
        let d = design(&r);
        let frame = &d["keys"][0];
        match grip {
            "offset" => assert_ne!(frame["offset"], json!([0., 0., 0.])),
            "angle" => assert_eq!(frame["angle"], 90.),
            "pivot" => assert_ne!(d["pivot"], json!([0., 0., 0.])),
            _ => assert!(frame["scale"].as_f64().unwrap() > 1.2),
        }
        undo(&mut r);
        assert!(r.app.snapshot == before);
    }
    Ok(())
}

#[test]
fn timeline_records_retimes_and_deletes_the_evaluated_key() -> Result<()> {
    let mut r = surface()?;
    r.click("交互面动画");
    r.draw(vec![]);
    let before = r.app.snapshot.clone();
    key(&mut r, egui::Key::K, egui::Modifiers::NONE);
    let initial = r.app.tick;
    assert_eq!(design(&r)["keys"][0]["tick"], initial);
    let bottom = r.app.editor.rect.unwrap().bottom();
    let marker = frame(&mut r, vec![])
        .shapes
        .into_iter()
        .find_map(|s| match s.shape {
            egui::Shape::Circle(c)
                if c.center.y > bottom && c.radius == 3. && c.fill == Color32::WHITE =>
            {
                Some(c.center)
            }
            _ => None,
        })
        .context("未显示动画帧")?;
    let sign = if initial > 30 { -1. } else { 1. };
    let at = marker + vec2(sign * 1.5, 0.);
    let target = at + vec2(sign * 135., 0.);
    motion41_drag(&mut r, at, target, true);
    assert_eq!(design(&r)["keys"][0]["tick"], initial);
    motion41_drag(&mut r, at, target, false);
    assert_ne!(r.app.tick, initial);
    assert_eq!(design(&r)["keys"][0]["tick"], r.app.tick);
    key(&mut r, egui::Key::Delete, egui::Modifiers::NONE);
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn surface_budget_and_particle_inspection_do_not_retime_hits() -> Result<()> {
    let mut r = motion41_session(&new_project())?;
    for name in [
        "视图",
        "粒子物理",
        "添加发射器",
        "物理环境",
        "添加交互面",
        "交互面外观",
        "启用造型",
        "交互面检查",
    ] {
        r.click(name);
    }
    r.draw(vec![]);
    let hits = r.app.effect.simulation_report().unwrap().collisions;
    let emitted = r.app.effect.surface_stats(0).unwrap().emitted;
    assert!(hits > 0);
    r.click("减半细分");
    r.draw(vec![]);
    assert_eq!(r.app.effect.simulation_report().unwrap().collisions, hits);
    assert!(r.app.effect.surface_stats(0).unwrap().emitted < emitted);
    let before = r.app.snapshot.clone();
    r.click("检查命中粒子");
    assert_eq!(r.app.contact.page, 5);
    r.click("定位交互面");
    r.draw(vec![]);
    assert_eq!(r.app.contact.page, 4);
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn point_attach_and_release_keep_the_center_and_can_be_undone() -> Result<()> {
    let mut r = surface()?;
    r.click("交互面几何");
    // The default ring emits every third tick. Always pick on an emission
    // frame, regardless of how much wall time the previous clicks took.
    r.app.jump(0);
    r.draw(vec![]);
    let initial = r.app.snapshot.clone();
    let t = r.app.tick;
    let rect = r.app.editor.rect.unwrap();
    let position = r.app.effect.surface_pose(0, t).unwrap().center;
    let screen = |p: [f64; 3]| r.app.camera.project(rect, p.map(|x| x as f32)).0;
    let target = r
        .app
        .effect
        .frame(t)?
        .iter()
        .filter(|s| s.emitter == "ring")
        .filter_map(|s| {
            r.app
                .effect
                .probe_position(s.emitter, (s.index & !PROTECTED_INDEX) as usize, t)
        })
        .map(screen)
        .filter(|&q| rect.contains(q))
        .max_by(|p, q| {
            p.distance(screen(position))
                .total_cmp(&q.distance(screen(position)))
        })
        .context("没有可跟随的造型点")?;
    let modifiers = egui::Modifiers::SHIFT;
    r.modified(vec![Event::PointerMoved(target)], modifiers);
    for pressed in [true, false] {
        r.modified(
            vec![Event::PointerButton {
                pos: target,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            }],
            modifiers,
        );
    }
    r.draw(vec![]);
    let attached = r.app.snapshot.clone();
    let s = r.app.effect.contact_surface(0, t).unwrap().0;
    assert!(s.bind.as_deref() == Some("ring") && s.anchor.is_some());
    let same = |other: [f64; 3]| {
        other
            .iter()
            .zip(position)
            .all(|(a, b)| (a - b).abs() < 1e-6)
    };
    assert!(same(r.app.effect.surface_pose(0, t).unwrap().center));
    r.click("解除跟随");
    r.draw(vec![]);
    assert!(same(r.app.effect.surface_pose(0, t).unwrap().center));
    assert_eq!(r.app.effect.contact_surface(0, t).unwrap().0.bind, None);
    undo(&mut r);
    assert!(attached == r.app.snapshot);
    undo(&mut r);
    assert!(initial == r.app.snapshot);
    Ok(())
}
