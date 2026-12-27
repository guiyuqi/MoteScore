//! Test actual viewport and keyboard interactions. Only the opening input
//! bytes and a temporary directory are fixtures. Never write to a real project.
use super::*;
use mcfx::effect::vision::{Brush, Program};

fn brush_editor(bytes: &[u8]) -> Result<Session> {
    let mut r = motion41_session(bytes)?;
    let before = r.app.snapshot.clone();
    r.click("视图");
    r.click("局部绘制");
    r.app.jump(0);
    r.draw(vec![]);
    assert!(r.app.brush_open() && r.app.snapshot == before);
    Ok(r)
}

fn position(r: &Session, id: u32) -> Result<Pos2> {
    let rect = r.app.editor.rect.unwrap();
    let p = r
        .app
        .effect
        .brush_points(r.app.tick)?
        .into_iter()
        .find(|p| p.id == id)
        .unwrap();
    let pos = r.app.camera.project(rect, p.position.map(|n| n as f32)).0;
    assert!(rect.contains(pos));
    Ok(pos)
}

fn layers(r: &Session) -> Vec<Brush> {
    serde_json::from_value::<Program>(r.app.doc["vision"].clone())
        .unwrap()
        .brushes
}

fn shortcut(r: &mut Session, key: egui::Key) {
    let modifiers = egui::Modifiers::COMMAND;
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

fn editor_with_stroke() -> Result<Session> {
    let mut r = brush_editor(&new_project())?;
    let undo = r.app.undo.len();
    let before = r.app.snapshot.clone();
    let camera = r.app.camera.yaw;
    for name in [
        "局部属性",
        "笔色金",
        "局部保护",
        "锁定连续性",
        "局部笔刷",
        "画笔穿透",
    ] {
        r.click(name);
    }
    assert!(r.app.snapshot == before && r.app.undo.len() == undo);
    let (a, b) = (position(&r, 0)?, position(&r, 8)?);
    motion41_drag(&mut r, a, b, true);
    assert!(!r.app.brush_dragging() && r.app.snapshot == before && r.app.undo.len() == undo);
    motion41_drag(&mut r, a, b, false);
    assert!(r.app.snapshot != before, "{}", r.app.message);
    assert_eq!(r.app.undo.len(), undo + 1);
    assert_eq!(r.app.camera.yaw, camera);
    r.click("下次发射");
    assert_eq!(r.app.tick, 3);
    r.click("上次发射");
    assert_eq!(r.app.tick, 0);
    let mut strokes = layers(&r);
    assert_eq!(strokes.len(), 1);
    let layer = strokes.remove(0);
    assert_eq!(layer.emitter, "ring");
    assert_eq!(layer.color, Some([1., 0.62, 0.11]));
    assert!(layer.locks.continuity && !layer.signature.is_empty());
    for i in 0..=8 {
        assert!(layer.weight(i) > 0., "missing sample {i}");
    }
    assert_eq!(layer.weight(32), 0.);
    assert!(r.app.effect.vision_report().unwrap().brushes[0].matched > 0);
    Ok(r)
}

#[test]
fn draw_cancel_undo_redo_save_and_reopen() -> Result<()> {
    let mut r = editor_with_stroke()?;
    let painted = r.app.snapshot.clone();
    shortcut(&mut r, egui::Key::Z);
    assert!(r.app.doc.get("vision").is_none());
    shortcut(&mut r, egui::Key::Y);
    assert!(r.app.snapshot == painted);
    r.click("局部保护");
    r.click("添加点段");
    assert_eq!(layers(&r)[0].spans.len(), 1);
    r.click("局部笔刷");
    r.click("画笔擦除");
    let a = position(&r, 0)?;
    motion41_drag(&mut r, a, a, false);
    assert_eq!(layers(&r)[0].weight(0), 0.);
    assert_eq!(layers(&r)[0].weights.get(&0), Some(&0.));
    shortcut(&mut r, egui::Key::Z);
    assert_eq!(layers(&r)[0].weight(0), 1.);
    r.click("画笔平滑");
    let old = layers(&r)[0].weights.clone();
    let b = position(&r, 8)?;
    motion41_drag(&mut r, b, b, false);
    assert_ne!(layers(&r)[0].weights, old);
    let dir = test_directory("brush69")?;
    r.app.root = dir.clone();
    shortcut(&mut r, egui::Key::S);
    assert!(!r.app.dirty(), "{}", r.app.message);
    let saved = fs::read(dir.join("projects/custom-001.mcfx.json"))?;
    fs::remove_dir_all(dir)?;
    let reopened = brush_editor(&saved)?;
    assert_eq!(layers(&r), layers(&reopened));
    assert_eq!(r.app.doc, reopened.app.doc);
    Ok(())
}

#[test]
fn layers_protection_and_picker_are_independent() -> Result<()> {
    let mut r = editor_with_stroke()?;
    let before = r.app.snapshot.clone();
    r.click("画笔拾取");
    let q = position(&r, 0)?;
    motion41_drag(&mut r, q, q, false);
    r.click("取色");
    assert!(r.app.snapshot == before);
    r.click("保护此点");
    let guard = layers(&r).remove(1);
    assert!(guard.locks.emission && guard.locks.position && guard.locks.intensity);
    assert_eq!(guard.weights.len(), 1);
    assert_eq!(guard.weight(0), 1.);
    r.click("上移属性层");
    assert_eq!(layers(&r)[0], guard);
    r.click("下移属性层");
    r.click("复制属性层");
    assert_eq!(layers(&r).len(), 3);
    r.click("启用属性层");
    assert!(!layers(&r)[2].enabled);
    r.click("删除属性层");
    r.click("删除属性层");
    assert!(r.app.snapshot == before);
    r.click("新建属性层");
    r.click("取色");
    let p = position(&r, 32)?;
    motion41_drag(&mut r, p, p, false);
    let all = layers(&r);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].color, all[1].color);
    assert_eq!(all[0].weight(32), 0.);
    assert_eq!(all[1].weight(32), 1.);
    Ok(())
}

#[test]
fn diagnose_compare_seek_and_recover_from_history() -> Result<()> {
    let mut r = editor_with_stroke()?;
    let before = r.app.snapshot.clone();
    r.click("检查轮廓 · F6");
    for name in [
        "优化前后",
        "同层遮挡",
        "同层峰值",
        "轮廓连续",
        "最弱轮廓",
        "亮度",
        "亮度峰值",
        "仅历史",
    ] {
        r.click(name);
    }
    let timeline = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "轮廓曲线"))))
        .unwrap();
    let point = timeline.center();
    motion41_drag(&mut r, point, point, false);
    let tick = r.app.tick;
    assert!(tick.abs_diff(30) <= 1);
    let sensor = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new("vision_gate")))
        .unwrap();
    let lens = &r.app.effect.vision_report().unwrap().views[0];
    let p = r
        .app
        .effect
        .vision_frame(tick, false)
        .iter()
        .filter(|m| m.age > 0 && !m.brushes.is_empty() && m.weight > 0.25)
        .filter_map(|m| lens.project(m.position))
        .map(|([x, y], _)| {
            sensor.center()
                + vec2(
                    sensor.width() * x as f32 * 0.5,
                    -sensor.height() * y as f32 * 0.5,
                )
        })
        .find(|p| sensor.contains(*p))
        .unwrap();
    motion41_drag(&mut r, p, p, false);
    r.click("返回笔刷");
    assert!(r.app.brush_open() && r.app.render.is_none() && r.app.tick < tick);
    assert!(r.app.snapshot == before);
    r.click("保护此点");
    assert!(layers(&r)[1].locks.emission);
    Ok(())
}

#[test]
fn authored_precision_survives_all_property_pages() -> Result<()> {
    let mut doc: Value = serde_json::from_slice(&new_project())?;
    doc["vision"] = json!({"brushes":[{"name":"细线","emitter":"ring","weights":{"1":0.618034},
        "spans":[{"first":1,"last":7,"weight":0.97714}],
        "color":[0.42,0.83,0.19],"grain":0.719504,"opacity":0.357091,
        "density":0.831733,"glow":1.723975,"fade_in":9,"fade_out":7}]});
    doc["vision"]["brushes"][0]["spans"][0]["first"] = json!(mcfx::effect::RELEASE_INDEX + 1);
    doc["vision"]["brushes"][0]["spans"][0]["last"] = json!(mcfx::effect::RELEASE_INDEX + 7);
    let mut r = brush_editor(&serde_json::to_vec(&doc)?)?;
    for name in ["局部属性", "局部保护", "局部笔刷", "整体轮廓", "笔刷页"] {
        r.click(name);
        assert_eq!(r.app.doc, doc);
    }
    Ok(())
}

#[test]
fn fish_eye_from_the_legacy_study_follows_the_same_material_id() -> Result<()> {
    let mut r = motion41_session(include_bytes!("../../../../../examples/koi68.mcfx.json"))?;
    assert!(r.app.vision_open());
    let before = r.app.snapshot.clone();
    r.click("笔刷页");
    r.click("画笔拾取");
    r.app.jump(151);
    r.draw(vec![]);
    let rect = r.app.editor.rect.unwrap();
    let camera = r.app.camera;
    let (eye, pos) = r
        .app
        .effect
        .brush_points(151)?
        .into_iter()
        .filter(|p| p.emitter == "ivory" && [10, 29].contains(&p.id))
        .map(|p| {
            let pos = camera.project(rect, p.position.map(|v| v as f32)).0;
            (p, pos)
        })
        .find(|(_, p)| rect.contains(*p))
        .unwrap();
    motion41_drag(&mut r, pos, pos, false);
    assert!(r.app.snapshot == before);
    r.click("保护此点");
    let guard = layers(&r).pop().unwrap();
    assert_eq!(guard.emitter, "ivory");
    assert_eq!(guard.weight(eye.id), 1.);
    assert_eq!(guard.weights.len(), 1);
    let mut samples = 0;
    for t in 151..=196 {
        if let Some(m) = r
            .app
            .effect
            .vision_frame(t, false)
            .into_iter()
            .find(|m| m.age == 0 && m.emitter == "ivory" && m.id == eye.id)
        {
            assert_eq!(m.signature, eye.signature);
            assert!(m.brushes.contains(&0));
            samples += 1;
        }
    }
    assert!(samples > 2);
    shortcut(&mut r, egui::Key::Z);
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn timed_layer_properties_commit_once_and_can_be_cancelled() -> Result<()> {
    let mut r = editor_with_stroke()?;
    r.click("局部属性");
    r.type_text("属性层名称", "月光");
    r.click("笔刷随片尾");
    r.draw(vec![]);
    let layer = layers(&r).remove(0);
    assert_eq!(layer.name, "月光");
    assert_eq!(layer.end, 60);
    let before = r.app.snapshot.clone();
    let n = r.app.undo.len();
    let pos = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "淡入"))))
        .unwrap()
        .center();
    motion41_drag(&mut r, pos, pos + vec2(9., 0.), true);
    assert!(r.app.snapshot == before && r.app.undo.len() == n);
    motion41_drag(&mut r, pos, pos + vec2(9., 0.), false);
    let layer = layers(&r).remove(0);
    assert!(layer.fade_in > 0 && layer.opacity_at(0, 60) == 0.);
    assert_eq!(r.app.undo.len(), n + 1);
    shortcut(&mut r, egui::Key::Z);
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn stale_source_needs_an_explicit_rebind() -> Result<()> {
    let mut doc: Value = serde_json::from_slice(&new_project())?;
    doc["vision"] = json!({"brushes":[{"emitter":"ring","signature":"old_source","weights":{"0":1.},"grain":0.7}]});
    let mut r = brush_editor(&serde_json::to_vec(&doc)?)?;
    assert!(r.app.effect.vision_report().unwrap().brushes[0].stale);
    let point = position(&r, 0)?;
    r.click("画笔拾取");
    motion41_drag(&mut r, point, point, false);
    r.click("属性层列表");
    r.click("属性层 1");
    r.click("局部保护");
    assert_eq!(r.app.doc, doc);
    r.click("重新绑定");
    let stats = &r.app.effect.vision_report().unwrap().brushes[0];
    assert!(!stats.stale && stats.matched > 0);
    assert_eq!(layers(&r)[0].weight(0), 1.);
    shortcut(&mut r, egui::Key::Z);
    assert_eq!(r.app.doc, doc);
    Ok(())
}
