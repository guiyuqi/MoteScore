//! Exercise the actual ribbon, viewport, inspector and lane via egui events.
use super::*;
use egui::{Key, Modifiers};
use mcfx::effect::stroke::{Direction, Stroke as Settings};

fn write_session() -> Result<Session> {
    let mut r = motion41_session(&assembly::blank())?;
    r.click("形状");
    r.click("书写笔");
    r.draw(vec![]);
    assert!(r.app.pen_open());
    Ok(r)
}
fn field(r: &Session, label: &str) -> Rect {
    r.ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", label))))
        .unwrap_or_else(|| panic!("no field {label}"))
}
fn settings(r: &Session, i: usize) -> Settings {
    serde_json::from_value(r.app.doc["emitters"][i]["source"]["settings"].clone()).unwrap()
}
fn key(r: &mut Session, key: Key, mods: Modifiers) {
    for pressed in [true, false] {
        r.modified(
            vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: mods,
            }],
            mods,
        );
    }
    r.draw(vec![]);
}
fn drag(r: &mut Session, pts: &[Pos2], modifier: Modifiers) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: modifier,
    };
    r.modified(vec![Event::PointerMoved(pts[0])], modifier);
    r.modified(vec![button(pts[0], true)], modifier);
    for &point in &pts[1..] {
        r.modified(vec![Event::PointerMoved(point)], modifier);
    }
    r.modified(vec![button(*pts.last().unwrap(), false)], modifier);
    r.draw(vec![]);
}
fn trace(r: &mut Session) -> [Pos2; 3] {
    let p = r.app.editor.rect.unwrap().center();
    let points = [
        p - vec2(133., -72.),
        p + vec2(6., -34.),
        p + vec2(118., 12.),
    ];
    drag(r, &points, Modifiers::default());
    assert_eq!(
        r.app.doc["emitters"][r.app.selected]["source"]["kind"], "ink_stroke",
        "{}",
        r.app.message
    );
    points
}
#[test]
fn writing70_mirror_fill_cancel_undo_and_reopen() -> Result<()> {
    let mut r = write_session()?;
    let old = r.app.snapshot.clone();
    r.click("笔触面XY");
    r.click("同步镜像X");
    r.click("笔触闭合");
    r.click("笔触填充");
    let c = r.app.editor.rect.unwrap().center();
    motion41_drag(&mut r, c, c + vec2(70., 40.), true);
    assert_eq!(r.app.snapshot, old);
    trace(&mut r);
    assert_eq!(r.app.doc["emitters"].as_array().unwrap().len(), 2);
    let (a, b) = (settings(&r, 0), settings(&r, 1));
    assert!(a.closed && b.fill && a.points.len() == 3);
    for (p, q) in a.points.iter().zip(&b.points) {
        assert_eq!([-p[0], p[1], 0.], *q);
    }
    let new = r.app.snapshot.clone();
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, old);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, new);
    let mut opened = motion41_session(&new)?;
    assert!(opened.app.pen_open());
    for tab in [
        "书写笔笔形",
        "书写笔书写",
        "书写笔画笔库",
        "主页",
        "动画",
        "形状",
    ] {
        opened.click(tab);
        assert_eq!(opened.app.snapshot, new);
    }
    opened.app.density(false);
    assert_eq!(settings(&opened, 0).count, a.count.div_ceil(2));
    Ok(())
}
#[test]
fn writing70_planes_and_camera_reproject_under_pointer() -> Result<()> {
    for (name, axis) in [
        ("笔触面XZ", Some(1)),
        ("笔触面XY", Some(2)),
        ("笔触面YZ", Some(0)),
        ("笔触面视角", None),
    ] {
        let mut r = write_session()?;
        r.click(name);
        let old_area = r.app.editor.rect.unwrap();
        let points = trace(&mut r);
        let s = settings(&r, 0);
        let area = r.app.editor.rect.unwrap();
        for (q, cursor) in s.points.iter().zip(points) {
            if let Some(i) = axis {
                assert_eq!(q[i], 0.)
            }
            let p = r.app.camera.project(area, q.map(|n| n as f32)).0;
            assert!(
                p.distance(cursor) < 0.01,
                "{name} {p:?} vs {cursor:?} at {q:?} {area:?} orig {old_area:?}"
            );
        }
    }
    Ok(())
}
#[test]
fn writing70_edit_depth_duplicate_and_resize() -> Result<()> {
    let mut r = write_session()?;
    let trace = trace(&mut r);
    r.click("笔触修线");
    let old = settings(&r, 0);
    drag(
        &mut r,
        &[trace[1], trace[1] - vec2(0., 45.)],
        Modifiers::SHIFT,
    );
    let now = settings(&r, 0);
    assert_ne!(old.points[1], now.points[1]);
    assert_eq!(old.points[0], now.points[0]);
    assert_eq!(old.style, now.style);
    key(&mut r, Key::CloseBracket, Modifiers::default());
    assert_ne!(settings(&r, 0).style.width, old.style.width);
    let before_copy = r.app.snapshot.clone();
    drag(
        &mut r,
        &[trace[0], trace[0] + vec2(50., 0.)],
        Modifiers::ALT,
    );
    assert_eq!(r.app.doc["emitters"].as_array().unwrap().len(), 2);
    assert_ne!(settings(&r, 1).points[0], old.points[0]);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, before_copy);
    Ok(())
}
#[test]
fn writing70_curve_editor_and_retiming_at_release() -> Result<()> {
    let mut r = write_session()?;
    trace(&mut r);
    r.click("笔触修线");
    r.click("书写笔笔形");
    let c = field(&r, "笔形曲线画布");
    let k = settings(&r, 0).style.width.len();
    drag(
        &mut r,
        &[c.center(), c.center() + vec2(8., -17.)],
        Modifiers::default(),
    );
    assert_eq!(settings(&r, 0).style.width.len(), k + 1);
    r.click("曲线颜色");
    let c = field(&r, "笔形曲线画布");
    let k = settings(&r, 0).style.colors.len();
    drag(
        &mut r,
        &[c.center(), c.center() + vec2(15., 0.)],
        Modifiers::default(),
    );
    assert_eq!(settings(&r, 0).style.colors.len(), k + 1);
    r.click("书写笔书写");
    r.click("书写反向");
    assert_eq!(settings(&r, 0).write.direction, Direction::Reverse);
    let old = r.app.snapshot.clone();
    let rect = field(&r, "书写时间轴");
    let bar = rect.left_top() + vec2(151., 30.);
    drag(&mut r, &[bar, bar + vec2(87., 0.)], Modifiers::default());
    assert!(settings(&r, 0).write.start > 0);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, old);
    Ok(())
}
#[test]
fn writing70_surface_projects_onto_transformed_patch() -> Result<()> {
    let mut doc: Value = serde_json::from_slice(&assembly::blank())?;
    let mut patch = layers::layer("surface", 184);
    patch["id"] = json!("ink_plane");
    patch["transform"] = json!({"translation":{"const":[0.21,0.3,0.41]}});
    doc["emitters"] = json!([patch]);
    let mut r = motion41_session(&serde_json::to_vec(&doc)?)?;
    r.click("形状");
    r.click("书写笔");
    r.click("笔触面曲面");
    let rect = r.app.editor.rect.unwrap();
    let net = ink_ui::projection::net(&r.app, "ink_plane").unwrap();
    let map = r.app.effect.layer_map("ink_plane", r.app.tick).unwrap();
    let pts = [[0.31, 0.34], [0.49, 0.62], [0.68, 0.51]].map(|uv| {
        let local = mcfx::effect::morph::patch(&net, uv);
        r.app
            .camera
            .project(rect, map.point(local).map(|n| n as f32))
            .0
    });
    drag(&mut r, &pts, Modifiers::default());
    assert_eq!(
        r.app.doc["emitters"].as_array().unwrap().len(),
        2,
        "{}",
        r.app.message
    );
    let s = settings(&r, 1);
    for p in s.points {
        let (uv, _) = ink_ui::projection::mesh(&r.app, "ink_plane", rect)
            .unwrap()
            .pick(r.app.camera.project(rect, p.map(|q| q as f32)).0)
            .unwrap();
        let q = map.point(mcfx::effect::morph::patch(&net, uv));
        for a in 0..3 {
            assert!((p[a] - q[a]).abs() < 0.02);
        }
    }
    Ok(())
}

#[test]
fn writing70_schedule_cadence_and_independent_tail() -> Result<()> {
    let mut r = write_session()?;
    trace(&mut r);
    let mut d = r.app.doc.clone();
    let mut row = d["emitters"][0].clone();
    let schedule = json!({"type":"repeating","start_tick":20,"end_tick":87,"interval_ticks":2});
    row["schedule"] = schedule.clone();
    row["source"]["settings"]["write"] = json!({"start":20,"duration":32,"hold":13,"fade":22});
    row["source"]["settings"]["smooth"] = json!(0.5263621);
    let mut free = row.clone();
    free["id"] = json!("independent");
    free["schedule"]["end_tick"] = json!(162);
    d["emitters"] = json!([row, free.clone()]);
    let bytes = serde_json::to_vec(&d)?;
    let mut r = motion41_session(&bytes)?;
    r.draw(vec![]);
    assert_eq!(r.app.doc, d);
    r.click("书写笔书写");
    r.click("依次起笔");
    let first = &r.app.doc["emitters"][0];
    assert_eq!(
        first["schedule"],
        json!({"type":"repeating","start_tick":52,"end_tick":119,"interval_ticks":2})
    );
    assert_eq!(r.app.doc["emitters"][1]["schedule"], free["schedule"]);
    assert_eq!(settings(&r, 1).write.start, 60);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.doc, d);
    Ok(())
}

#[test]
fn writing70_select_insert_delete_and_pan_without_ink() -> Result<()> {
    fn double_click(r: &mut Session, p: Pos2) {
        // Separate distinct double clicks from the ribbon / previous one.
        // egui counts presses across widgets for a full triple-click window.
        r.time += 0.65;
        r.draw(vec![Event::PointerMoved(p)]);
        for _ in 0..2 {
            r.draw(vec![down(p, true)]);
            r.draw(vec![down(p, false)]);
        }
        r.draw(vec![]);
    }
    let mut r = write_session()?;
    let pts = trace(&mut r);
    let old = settings(&r, 0);
    double_click(&mut r, pts[0]);
    let mid = pts[0].lerp(pts[1], 0.5);
    double_click(&mut r, mid);
    assert_eq!(settings(&r, 0).points.len(), 4);
    key(&mut r, Key::Delete, Modifiers::default());
    assert_eq!(settings(&r, 0), old);
    r.click("笔触画笔");
    let old = r.app.doc.clone();
    let target = r.app.camera.target;
    let space = |pressed| Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    r.draw(vec![space(true)]);
    drag(&mut r, &pts, Modifiers::default());
    r.draw(vec![space(false)]);
    assert!(!r.app.running);
    assert_ne!(r.app.camera.target, target);
    assert_eq!(r.app.doc, old);
    key(&mut r, Key::Space, Modifiers::default());
    assert!(r.app.running);
    Ok(())
}

#[test]
fn writing70_all_samples_switch_pages_without_source_changes() -> Result<()> {
    for &(id, _, _) in PEN_LESSONS {
        let src = flow::builtin_bytes(id)?;
        let original: Value = serde_json::from_slice(src)?;
        let mut r = motion41_session(src)?;
        assert!(r.app.pen_open(), "{id}");
        assert_eq!(r.app.tick, pen_preview(id).unwrap(), "{id}");
        let frame = r.app.effect.frame(r.app.tick)?;
        assert!(!frame.is_empty(), "{id} opened on an empty frame");
        if id != "dian_a" {
            let layer = &r.app.doc["emitters"][r.app.selected];
            assert_eq!(layer["source"]["kind"], "ink_stroke");
            assert!(
                frame.iter().any(|s| layer["id"] == s.emitter),
                "{id} selected an inactive stroke"
            );
            if id == "lan70" {
                assert_eq!(layer["id"], "reed_left");
            }
        }
        assert!(r.app.doc == original, "{id} changed on open");
        let snapshot = r.app.snapshot.clone();
        for tab in [
            "书写笔笔形",
            "书写笔书写",
            "书写笔画笔库",
            "书写笔造型",
            "笔触画笔",
            "笔触修线",
            "收笔",
            "书写笔",
            "主页",
        ] {
            r.click(tab);
            r.draw(vec![]);
            assert!(
                r.app.doc == original && r.app.snapshot == snapshot,
                "{id} changed opening {tab}"
            );
        }
    }
    Ok(())
}
