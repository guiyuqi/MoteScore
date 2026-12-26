//! Gesture regressions for a blank Studio project. Engine poses are consulted
//! only to project visible handles to the test window.
use super::*;
use egui::{Key, Modifiers};

fn open_clip() -> Result<Session> {
    let mut r = create()?;
    let start = r.app.tick;
    r.click("建立动画片段");
    r.draw(vec![]);
    r.draw(vec![]);
    assert!(r.app.event_clip_open(), "{}", r.app.message);
    assert_eq!(r.app.glyph_loop().unwrap().0, start);
    assert_eq!(ticks(&r), vec![0]);
    Ok(r)
}
fn layers(r: &Session) -> &[Value] {
    item(r)["clip"]["layers"].as_array().unwrap()
}
fn keys(r: &Session) -> &[Value] {
    layers(r)[0]["keys"].as_array().unwrap()
}
fn ticks(r: &Session) -> Vec<u64> {
    keys(r)
        .iter()
        .map(|k| k["tick"].as_u64().unwrap())
        .collect()
}
fn row(r: &Session, i: usize, t: u32) -> Pos2 {
    let rect = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("clip_row", i))))
        .unwrap();
    let (a, b) = r.app.glyph_loop().unwrap();
    rect.left_center() + vec2(rect.width() * t as f32 / (b - a) as f32, -2.)
}
fn at(r: &mut Session, t: u32) {
    let pos = row(r, 0, t);
    tap(r, pos);
    assert_eq!(r.app.tick, r.app.glyph_loop().unwrap().0 + t);
}
fn local_pose(r: &Session) -> EventPose {
    let start = r.app.glyph_loop().unwrap().0;
    let x = r
        .app
        .effect
        .simulation_report()
        .unwrap()
        .instances
        .iter()
        .find(|s| s.start == start)
        .unwrap();
    r.app
        .effect
        .clip_pose(x.track, x.event, x.binding, 0, r.app.tick)
        .unwrap()
}

#[test]
fn local_time_and_solo_are_ephemeral_and_return_to_the_same_instance() -> Result<()> {
    let mut r = open_clip()?;
    let start = r.app.tick;
    let cam = r.app.camera.target;
    r.click("复制层");
    assert_eq!(layers(&r).len(), 2);
    let saved = r.app.snapshot.clone();
    for label in [
        "层独奏0",
        "片段净画",
        "邻帧",
        "片段采样",
        "片段姿态",
        "片段图层",
    ] {
        r.click(label);
    }
    assert!(r.app.physics_solo().is_some());
    let (a, b) = r.app.glyph_loop().unwrap();
    assert!(a > 0 && b - a == 9);
    r.app.advance(b - a + 2, 60, false);
    assert_eq!(r.app.tick, a + 1);
    assert!(r.app.snapshot == saved);
    r.click("层开关1");
    assert_eq!(layers(&r)[1]["enabled"], false);
    undo(&mut r);
    assert!(r.app.snapshot == saved);
    r.click("返回主轨");
    assert!(!r.app.event_clip_open() && r.app.glyph_open());
    assert!(r.app.glyph_loop().is_none() && r.app.physics_solo().is_none());
    assert_eq!((r.app.tick, r.app.camera.target), (start, cam));
    assert!(r.app.snapshot == saved);
    r.draw(vec![]);
    r.draw(vec![]);
    let p = r
        .ctx
        .data(|d| d.get_temp::<Pos2>(egui::Id::new(("glyph_marker", start))))
        .unwrap();
    tap(&mut r, p);
    tap(&mut r, p);
    r.draw(vec![]);
    assert!(r.app.event_clip_open(), "{}", r.app.message);
    shortcut(&mut r, Key::Escape, Modifiers::NONE);
    assert!(!r.app.event_clip_open());
    assert!(r.app.snapshot == saved);
    Ok(())
}

#[test]
fn layer_order_activation_and_duplication_are_authored_in_one_step() -> Result<()> {
    let mut r = open_clip()?;
    r.click("新增层");
    r.click("层造型");
    r.click("莲花");
    assert_eq!(layers(&r)[1]["shape"], "lotus");
    let original = layers(&r)[0].clone();
    let lotus = layers(&r)[1].clone();
    r.click("上移");
    assert_eq!(layers(&r), [lotus.clone(), original.clone()]);
    r.click("删除层");
    assert_eq!(layers(&r), std::slice::from_ref(&original));
    undo(&mut r);
    assert_eq!(layers(&r), [lotus, original]);
    r.click("层开关0");
    r.click("层开关1");
    assert!(layers(&r).iter().all(|l| l["enabled"] == false));
    assert!(r.app.event_clip_open());
    assert!(
        r.app
            .effect
            .simulation_report()
            .unwrap()
            .instances
            .iter()
            .all(|s| s.emitted == 0)
    );
    Ok(())
}

#[test]
fn key_drags_respect_occupied_ticks_escape_and_undo() -> Result<()> {
    let mut r = open_clip()?;
    at(&mut r, 3);
    shortcut(&mut r, Key::K, Modifiers::NONE);
    shortcut(&mut r, Key::D, Modifiers::COMMAND);
    assert_eq!(ticks(&r), [0, 3, 4]);
    let saved = r.app.snapshot.clone();
    let n = r.app.undo.len();
    let (a, b, c) = (row(&r, 0, 3), row(&r, 0, 4), row(&r, 0, 7));
    motion41_drag(&mut r, a, b, false);
    assert!(r.app.snapshot == saved);
    motion41_drag(&mut r, a, c, true);
    assert!(r.app.event_clip_open());
    assert!(r.app.snapshot == saved);
    motion41_drag(&mut r, a, c, false);
    assert_eq!(ticks(&r), [0, 4, 7]);
    assert_eq!(r.app.undo.len(), n + 1);
    undo(&mut r);
    assert!(r.app.snapshot == saved);
    at(&mut r, 4);
    shortcut(&mut r, Key::Delete, Modifiers::NONE);
    assert_eq!(ticks(&r), [0, 3]);
    tap(&mut r, c);
    tap(&mut r, c);
    assert_eq!(ticks(&r), [0, 3, 7]);
    r.click("删键");
    assert_eq!(ticks(&r), [0, 3]);
    Ok(())
}

#[test]
fn viewport_inserts_pose_keys_in_layer_space_without_moving_the_parent() -> Result<()> {
    let mut r = open_clip()?;
    at(&mut r, 3);
    let saved = r.app.snapshot.clone();
    let n = r.app.undo.len();
    let c = screen(&r, local_pose(&r).center);
    for (name, from, to) in [
        ("offset", c, c + vec2(13., 8.)),
        ("angle", c + vec2(0., 52.), c + vec2(52., 0.)),
        ("scale", c + vec2(52., -52.), c + vec2(65., -65.)),
    ] {
        motion41_drag(&mut r, from, to, true);
        assert!(r.app.snapshot == saved && r.app.event_clip_open(), "{name}");
        motion41_drag(&mut r, from, to, false);
        assert_eq!(ticks(&r), [0, 3], "{name}");
        assert_ne!(keys(&r)[0][name], keys(&r)[1][name]);
        assert_eq!(item(&r)[name], keys(&r)[0][name]);
        assert_eq!(r.app.undo.len(), n + 1);
        undo(&mut r);
        assert!(r.app.snapshot == saved);
    }
    Ok(())
}

#[test]
fn topology_changes_propagate_but_point_motion_stays_on_one_key() -> Result<()> {
    let mut r = open_clip()?;
    r.click("层造型");
    r.click("自绘点集");
    at(&mut r, 5);
    r.click("插键");
    assert_eq!(ticks(&r), [0, 5]);
    let count = |r: &Session, n| {
        assert!(
            keys(r)
                .iter()
                .all(|k| k["points"].as_array().unwrap().len() == n)
        )
    };
    count(&r, 3);
    let p = local_pose(&r);
    let q = screen(&r, p.point([0.76, 0., -0.62]));
    let modifiers = Modifiers::SHIFT;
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
    count(&r, 4);
    let saved = r.app.snapshot.clone();
    let next = screen(&r, p.point([0.47, 0., -0.45]));
    motion41_drag(&mut r, q, next, true);
    assert!(r.app.snapshot == saved);
    motion41_drag(&mut r, q, next, false);
    let read = |i: usize| keys(&r)[i]["points"][3][0].as_f64().unwrap();
    assert!((read(0) - 0.76).abs() < 0.001);
    assert!((read(1) - 0.47).abs() < 0.001);
    undo(&mut r);
    assert!(r.app.snapshot == saved);
    shortcut(&mut r, Key::D, Modifiers::COMMAND);
    count(&r, 5);
    shortcut(&mut r, Key::Delete, Modifiers::NONE);
    count(&r, 4);
    assert_eq!(ticks(&r), [0, 5]);
    Ok(())
}

#[test]
fn clip_buffer_copies_layers_and_keys_and_undo_preserves_the_event() -> Result<()> {
    let mut r = open_clip()?;
    at(&mut r, 2);
    for name in ["插键", "复制层", "智能采样", "片段库", "复制片段"] {
        r.click(name);
    }
    let copy = item(&r).clone();
    assert_eq!(copy["clip"]["smart"], true);
    for name in ["片段图层", "删除层", "智能采样", "片段库"] {
        r.click(name);
    }
    let before = r.app.snapshot.clone();
    assert_eq!(layers(&r).len(), 1);
    r.click("粘贴片段");
    assert_eq!(item(&r), &copy);
    undo(&mut r);
    assert!(r.app.snapshot == before);
    assert!(r.app.physics_solo().is_none());
    Ok(())
}

#[test]
fn sparse_layer_marks_a_missed_key_and_can_navigate_to_it() -> Result<()> {
    let mut r = open_clip()?;
    r.click("新增层");
    r.draw(vec![]);
    let pos = row(&r, 1, 3);
    tap(&mut r, pos);
    r.click("插键");
    r.click("片头");
    r.click("片段采样");
    r.click("定位漏采");
    let start = r.app.glyph_loop().unwrap().0;
    assert_eq!(r.app.tick, start + 3);
    r.click("智能采样");
    let report = r.app.effect.simulation_report().unwrap();
    let s = report.instances.iter().find(|s| s.start == start).unwrap();
    assert!(s.layers[1].ticks.contains(&3));
    assert!(s.layers[1].missed.is_empty());
    Ok(())
}
