use super::*;
use crate::studio::focus::{self, read};
use mcfx::effect::focus::{Role, track};

fn open(src: &[u8]) -> Result<Session> {
    let mut r = motion41_session(src)?;
    r.click("视图");
    r.click("视觉焦点");
    r.draw(vec![]);
    assert!(r.app.focus_open());
    Ok(r)
}
#[test]
fn role_and_clearance_drags_are_atomic_and_can_be_cancelled() -> Result<()> {
    let mut r = open(&new_project())?;
    let start = r.app.snapshot.clone();
    assert!(read(&r.app.doc).is_none());
    r.click("添加角色");
    assert_eq!(read(&r.app.doc).unwrap().cues[0].end, 60);
    r.click("关键轮廓");
    assert_eq!(read(&r.app.doc).unwrap().cues[0].role, Role::Contour);
    r.click("留白");
    r.draw(vec![]);
    let before = r.app.snapshot.clone();
    let n = r.app.undo.len();
    let p = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "净空"))))
        .unwrap()
        .center();
    motion41_drag(&mut r, p, p + vec2(17., 0.), true);
    assert!(r.app.snapshot == before && r.app.undo.len() == n);
    motion41_drag(&mut r, p, p + vec2(28., 0.), false);
    assert!(r.app.snapshot != before && r.app.undo.len() == n + 1);
    r.app.history(true);
    assert!(r.app.snapshot == before);
    r.app.history(true);
    r.app.history(true);
    assert!(r.app.snapshot == start);
    r.app.history(false);
    r.click("机位");
    r.click("记录当前角度");
    assert_eq!(read(&r.app.doc).unwrap().views.len(), 5);
    r.app.history(true);
    r.draw(vec![]);
    assert_eq!(read(&r.app.doc).unwrap().views.len(), 4);
    Ok(())
}

#[test]
fn pick_a_mounted_stream_from_the_viewport() -> Result<()> {
    let mut r = open(ORBS)?;
    r.app.jump(141);
    r.draw(vec![]);
    let rect = r.app.editor.rect.unwrap();
    let p = r
        .app
        .effect
        .frame(141)?
        .iter()
        .filter(|s| track(s.index) == Some(0))
        .map(|s| r.app.camera.project(rect, s.position.map(|x| x as f32)).0)
        .find(|p| rect.contains(*p))
        .unwrap();
    let before = r.app.snapshot.clone();
    r.draw(vec![Event::PointerMoved(p)]);
    r.draw(vec![down(p, true)]);
    r.draw(vec![down(p, false)]);
    assert!(r.app.snapshot == before);
    r.click("添加角色");
    let c = read(&r.app.doc).unwrap().cues.remove(0);
    assert_eq!(c.track, Some(0));
    assert_eq!(c.emitter, "skeleton_1");
    r.app.history(true);
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn review_each_lens_and_jump_to_peak_without_editing() -> Result<()> {
    let mut r = open(include_bytes!("../../../../examples/mingzhu.mcfx.json"))?;
    let before = r.app.snapshot.clone();
    r.click("留白");
    r.click("机位");
    let tick = r.app.tick;
    r.click("构图检查 · F6");
    assert!(r.app.render.is_some());
    for label in [
        "机位 0",
        "主体分离",
        "机位 1",
        "遮挡热图",
        "余辉预测",
        "视觉角色",
        "同帧对照",
        "机位 2",
        "机位 3",
        "机位 1",
        "材质",
    ] {
        r.click(label);
    }
    r.click("最大遮挡");
    let row = &r.app.effect.focus_report().unwrap().views[1];
    assert!(row.iter().all(|s| s.risk <= row[r.app.tick as usize].risk));
    r.draw(vec![Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }]);
    assert!(r.app.render.is_none());
    assert_eq!(r.app.tick, tick);
    assert!(r.app.snapshot == before);
    Ok(())
}
#[test]
fn deleting_tracks_and_layers_updates_only_their_own_references() {
    let mut v = json!({"emitters":[{"id":"one"},{"id":"two"}],"focus":{"cues":[
        {"emitter":"one","track":0},{"emitter":"two","track":0},{"emitter":"one","track":1},{"emitter":"one","body":true}
    ]}});
    focus::remove_track(&mut v, "one", 0);
    assert_eq!(
        v["focus"]["cues"],
        json!([{"emitter":"two","track":0},{"emitter":"one","track":0},{"emitter":"one","body":true}])
    );
    v["emitters"].as_array_mut().unwrap().remove(0);
    focus::prune_layers(&mut v);
    assert_eq!(v["focus"]["cues"], json!([{"emitter":"two","track":0}]));
}

fn vision68_open() -> Result<Session> {
    let mut r = motion41_session(RING)?;
    r.click("视图");
    r.click("动态轮廓");
    assert!(r.app.vision_open());
    assert!(r.app.effect.vision_report().is_none());
    r.click("启用视觉寿命");
    r.app.jump(8);
    r.draw(vec![]);
    let report = r.app.effect.vision_report().unwrap();
    assert_eq!(report.before.commands, report.after.commands);
    Ok(r)
}

#[test]
fn vision68_cancel_undo_and_source_rules() -> Result<()> {
    let mut r = vision68_open()?;
    let baseline = r.app.snapshot.clone();
    for (label, mode) in [
        ("清晰", "crisp"),
        ("拖尾", "trail"),
        ("渐散", "dissolve"),
        ("自定义", "custom"),
    ] {
        r.click(label);
        assert_eq!(r.app.doc["vision"]["mode"], mode);
    }
    let before = r.app.snapshot.clone();
    let count = r.app.undo.len();
    r.draw(vec![]);
    let drag = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "最小间隔"))))
        .unwrap()
        .center();
    motion41_drag(&mut r, drag, drag + vec2(10., 0.), true);
    assert_eq!(r.app.undo.len(), count);
    assert!(r.app.snapshot == before);
    motion41_drag(&mut r, drag, drag + vec2(7., 0.), false);
    assert_eq!(r.app.undo.len(), count + 1);
    assert!(r.app.snapshot != before);
    r.app.history(true);
    assert!(r.app.snapshot == before);
    r.click("多机位避让");
    assert_eq!(r.app.doc["vision"]["avoid"], true);
    r.click("新增规则");
    assert_eq!(r.app.doc["vision"]["rules"][0]["protect"], false);
    r.click("锁定轮廓");
    assert_eq!(r.app.doc["vision"]["rules"][0]["protect"], true);
    let protected = r.app.snapshot.clone();
    r.click("删除规则");
    assert!(r.app.doc["vision"]["rules"].as_array().unwrap().is_empty());
    r.app.history(true);
    assert!(r.app.snapshot == protected);
    r.app.history(false);
    r.click("移除视觉寿命");
    assert!(r.app.effect.vision_report().is_none());
    r.app.history(true);
    assert!(r.app.effect.vision_report().is_some());
    assert!(r.app.snapshot != baseline);
    r.click("视觉焦点");
    assert!(r.app.focus_open() && !r.app.vision_open());
    Ok(())
}

#[test]
fn vision68_compare_scrub_and_trace_history() -> Result<()> {
    let mut r = vision68_open()?;
    let baseline = r.app.snapshot.clone();
    r.click("检查轮廓 · F6");
    assert!(r.app.render.as_ref().unwrap().vision.open);
    for label in [
        "优化前后",
        "当前发射",
        "年龄热图",
        "轮廓机位 1",
        "风险标记",
        "叠加",
        "轮廓机位 2",
        "轮廓机位 0",
        "优化前后",
        "仅历史",
    ] {
        r.click(label);
    }
    let chart = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "轮廓曲线"))))
        .unwrap();
    let q = chart.center();
    r.draw(vec![Event::PointerMoved(q)]);
    r.draw(vec![down(q, true)]);
    r.draw(vec![down(q, false)]);
    assert!(r.app.tick.abs_diff(20) <= 1);
    assert!(r.app.snapshot == baseline);
    let t = r.app.tick;
    let sensor = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new("vision_gate")))
        .unwrap();
    let lens = &r.app.effect.vision_report().unwrap().views[0];
    let pos = r
        .app
        .effect
        .vision_frame(t, false)
        .iter()
        .filter(|m| m.age > 0 && m.weight > 0.25)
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
    r.draw(vec![Event::PointerMoved(pos)]);
    r.draw(vec![down(pos, true)]);
    r.draw(vec![down(pos, false)]);
    r.click("返回规则");
    assert!(r.app.render.is_none() && r.app.vision_open() && r.app.tick < t);
    assert!(r.app.snapshot == baseline);
    r.click("保护所选");
    assert_eq!(r.app.doc["vision"]["rules"][0]["emitter"], "ring");
    assert_eq!(r.app.doc["vision"]["rules"][0]["protect"], true);
    r.app.history(true);
    assert!(r.app.snapshot == baseline);
    Ok(())
}

#[test]
fn vision68_dust_calibration_is_reversible_and_persisted() -> Result<()> {
    let mut r = vision68_open()?;
    let baseline = r.app.snapshot.clone();
    r.click("实测 1.21.8");
    let curve = &r.app.doc["vision"]["calibration"];
    assert_eq!(curve["radius"], json!(0.10885));
    assert_eq!(curve["scale"], json!(1.));
    assert_eq!(curve["survival"].as_array().unwrap().len(), 41);
    assert_eq!(curve["survival"][9], json!(0.91016));
    assert_eq!(curve["survival"][40], json!(0.));
    let measured = r.app.snapshot.clone();
    let reopened = Effect::parse(&measured)?;
    assert!(!reopened.vision_frame(8, false).is_empty());
    r.click("恢复内置");
    assert!(r.app.snapshot == baseline);
    r.app.history(true);
    assert!(r.app.snapshot == measured);
    r.app.history(false);
    assert!(r.app.snapshot == baseline);
    Ok(())
}

#[test]
fn vision68_open_does_not_round_authored_values_or_extend_the_clip() -> Result<()> {
    let mut doc: Value = serde_json::from_slice(RING)?;
    doc["timeline"]["loop"] = json!(false);
    doc["vision"] = json!({"mode":"crisp","strength":0.61803,"history":8});
    let mut r = motion41_session(&serde_json::to_vec(&doc)?)?;
    r.click("视图");
    r.click("动态轮廓");
    r.app.jump(18);
    r.click("检查轮廓 · F6");
    r.draw(vec![]);
    let chart = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "轮廓曲线"))))
        .unwrap();
    let t = chart.right_center() - vec2(2., 0.);
    r.draw(vec![Event::PointerMoved(t)]);
    r.draw(vec![down(t, true)]);
    r.draw(vec![down(t, false)]);
    assert!(r.app.tick >= 40 && r.app.tick < 48);
    r.draw(vec![Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }]);
    assert_eq!(r.app.tick, 18);
    assert!(r.app.render.is_none());
    assert_eq!(r.app.doc, doc);
    Ok(())
}

#[path = "vision/brush_tests.rs"]
mod brush69;
