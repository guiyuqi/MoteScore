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
            "书写笔采样",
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

// Position the mouse on the animated line in the same view as a user. The
// edit itself only goes through the ribbon, inspector and viewport events.
fn at_arc(r: &Session, u: f64) -> Pos2 {
    let row = &r.app.doc["emitters"][r.app.selected];
    let map = r
        .app
        .effect
        .layer_map(row["id"].as_str().unwrap(), r.app.tick)
        .unwrap();
    let line = settings(r, r.app.selected).centerline_at(r.app.tick, 1001);
    let point = line[(u * (line.len() - 1) as f64).round() as usize];
    let rect = r.app.editor.rect.unwrap();
    let pos = r
        .app
        .camera
        .project(rect, map.point(point).map(|x| x as f32))
        .0;
    assert!(rect.contains(pos));
    pos
}

#[test]
fn writing71_modes_controls_new_stroke_and_restore_defaults() -> Result<()> {
    use mcfx::effect::stroke::{Temporal, TemporalMode::*};
    let mut r = write_session()?;
    let before = r.app.snapshot.clone();
    r.click("笔触采样");
    r.click("采样智能");
    r.click("采样相位5");
    for label in ["采样保护转折", "采样尊重原有疏密", "采样稳定局部颜色"] {
        r.click(label);
    }
    for label in ["采样连续性", "采样余辉利用", "采样运动补偿"] {
        let p = field(&r, label).left_center();
        drag(
            &mut r,
            &[p + vec2(76., 0.), p + vec2(30., 0.)],
            Modifiers::default(),
        );
    }
    assert_eq!(
        r.app.snapshot, before,
        "next-pen options dirtied the canvas"
    );
    trace(&mut r);
    let t = settings(&r, 0).temporal;
    assert_eq!((t.mode, t.phases), (Smart, 5));
    assert!(!t.corners && !t.preserve_gaps && !t.stable_color);
    assert!(
        t.continuity < 0.5 && t.persistence < 0.5 && t.compensation < 0.5,
        "{t:?}"
    );
    r.click("编辑已有");
    for (label, mode) in [
        ("采样交错", Interleave),
        ("采样渐进", Progressive),
        ("采样智能", Smart),
        ("采样固定", Fixed),
    ] {
        r.click(label);
        assert_eq!(settings(&r, 0).temporal.mode, mode);
    }
    let prior = r.app.snapshot.clone();
    r.click("复位采样");
    assert_eq!(settings(&r, 0).temporal, Temporal::default());
    assert!(
        r.app.doc["emitters"][0]["source"]["settings"]
            .get("temporal")
            .is_none()
    );
    let reset = r.app.snapshot.clone();
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, prior);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, reset);
    Ok(())
}

#[test]
fn writing71_viewport_protect_gap_cancel_merge_erase_undo_and_reopen() -> Result<()> {
    let mut r = write_session()?;
    trace(&mut r);
    r.click("笔触修线");
    r.click("书写笔采样");
    let before = settings(&r, 0);
    let pin = at_arc(&r, 0.4);
    drag(&mut r, &[pin], Modifiers::default());
    let pinned = settings(&r, 0);
    assert_eq!(pinned.protect.len(), 1);
    assert!((pinned.protect[0] - 0.4).abs() < 0.002);
    assert_eq!(pinned.points, before.points);
    let old = r.app.snapshot.clone();
    let count = r.app.effect.frame(r.app.tick)?.len();
    r.click("采样留白");
    let (a, b, c) = (at_arc(&r, 0.25), at_arc(&r, 0.56), at_arc(&r, 0.78));
    motion41_drag(&mut r, a, b, true);
    assert_eq!(r.app.snapshot, old);
    drag(&mut r, &[a, pin, b], Modifiers::default());
    let gaps = settings(&r, 0).temporal.gaps;
    assert_eq!(gaps.len(), 1);
    assert!((gaps[0][0] - 0.25).abs() < 0.002 && (gaps[0][1] - 0.56).abs() < 0.002);
    assert!(r.app.effect.frame(r.app.tick)?.len() < count);
    let once = r.app.snapshot.clone();
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, old);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, once);
    drag(&mut r, &[c, b, pin], Modifiers::default());
    let merged = settings(&r, 0);
    assert_eq!(merged.temporal.gaps.len(), 1);
    assert!((merged.temporal.gaps[0][1] - 0.78).abs() < 0.002);
    assert_eq!(merged.points, before.points);
    assert_eq!(merged.protect, pinned.protect);
    let mut opened = motion41_session(&r.app.snapshot)?;
    opened.click("书写笔采样");
    assert_eq!(settings(&opened, 0), merged);
    assert_eq!(opened.app.snapshot, r.app.snapshot);
    drag(&mut r, &[pin], Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, old);
    r.click("采样擦除");
    drag(&mut r, &[pin], Modifiers::default());
    assert_eq!(settings(&r, 0), before);
    r.click("采样保护");
    drag(&mut r, &[a, b], Modifiers::default());
    assert!(settings(&r, 0).protect.len() > 2);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(settings(&r, 0), before);
    Ok(())
}

#[test]
fn writing71_closed_stroke_uses_animated_arc_across_seam() -> Result<()> {
    let mut r = write_session()?;
    r.click("笔触闭合");
    trace(&mut r);
    let mut doc = r.app.doc.clone();
    let row = &mut doc["emitters"][0];
    row["source"]["settings"]["wind"] = json!({"vector":[0.65,0.4,0.56],"period":40,"phase":0.45});
    row["transform"] = json!({"translation":{"const":[0.21,0.3,0.41]}});
    let mut r = motion41_session(&serde_json::to_vec(&doc)?)?;
    r.click("书写笔采样");
    r.click("采样智能");
    let p = at_arc(&r, 0.5);
    drag(&mut r, &[p], Modifiers::default());
    assert!((settings(&r, 0).protect[0] - 0.5).abs() < 0.002);
    r.click("采样留白");
    let before = r.app.snapshot.clone();
    let (a, b) = (at_arc(&r, 0.96), at_arc(&r, 0.04));
    drag(&mut r, &[a, b], Modifiers::default());
    let gaps = settings(&r, 0).temporal.gaps;
    assert_eq!(gaps.len(), 2, "{gaps:?}");
    assert_eq!((gaps[0][0], gaps[1][1]), (0., 1.));
    assert!((gaps[0][1] - 0.04).abs() < 0.002 && (gaps[1][0] - 0.96).abs() < 0.002);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, before);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    r.click("用这支画笔继续绘制");
    trace(&mut r);
    let next = settings(&r, 1);
    assert_eq!(next.temporal.mode, settings(&r, 0).temporal.mode);
    assert!(next.temporal.gaps.is_empty() && next.protect.is_empty());
    Ok(())
}

#[test]
fn writing71_mark_limits_and_reserved_budget_keep_imported_stroke_intact() -> Result<()> {
    let mut r = write_session()?;
    trace(&mut r);
    let mut doc = r.app.doc.clone();
    let source = &mut doc["emitters"][0]["source"]["settings"];
    source["count"] = json!(96);
    source["protect"] = json!((1..=64).map(|n| n as f64 * 0.004).collect::<Vec<_>>());
    let gaps: Vec<_> = (0..32)
        .map(|i| {
            let x = 0.30 + i as f64 * 0.01;
            [x, x + 0.005]
        })
        .collect();
    source["temporal"] = json!({"gaps":gaps});
    let mut r = motion41_session(&serde_json::to_vec(&doc)?)?;
    r.click("书写笔采样");
    let point = at_arc(&r, 0.8);
    for (tool, limit) in [("采样保护", "64"), ("采样留白", "32")] {
        r.click(tool);
        drag(&mut r, &[point], Modifiers::default());
        assert!(r.app.message.contains(limit), "{}", r.app.message);
        assert_eq!(r.app.doc, doc);
    }
    let p = field(&r, "落笔预算").center();
    drag(
        &mut r,
        &[p, p - vec2(10., 0.), p - vec2(125., 0.)],
        Modifiers::default(),
    );
    let current = settings(&r, 0);
    assert_eq!(current.count, 66 + current.write.tip);
    assert_eq!(current.protect.len(), 64);
    assert_eq!(current.temporal.gaps.len(), 32);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.doc, doc);
    Ok(())
}

#[test]
fn writing72_brush_marks_do_not_rebind_the_stroke_and_can_be_undone() -> Result<()> {
    let mut r = write_session()?;
    trace(&mut r);
    r.click("笔触修线");
    r.click("书写笔节奏");
    r.click("改为隔刻");
    r.click("节奏匀时");
    let original = settings(&r, 0);
    let before = r.app.snapshot.clone();
    let a = at_arc(&r, 0.18);
    let b = at_arc(&r, 0.43);
    motion41_drag(&mut r, a, b, true);
    assert_eq!(before, r.app.snapshot);
    drag(&mut r, &[a, b], Modifiers::default());
    let marked = r.app.snapshot.clone();
    let pins = r.app.doc["emitters"][0]["cadence"]["pins"].clone();
    assert_eq!(pins.as_array().unwrap().len(), 1);
    assert!((pins[0][0].as_f64().unwrap() - 0.18).abs() < 0.005);
    assert!((pins[0][1].as_f64().unwrap() - 0.43).abs() < 0.005);
    assert_eq!(settings(&r, 0), original);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, before);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, marked);
    let mut restored = motion41_session(&marked)?;
    restored.click("书写笔节奏");
    restored.click("还原节奏");
    assert_eq!(restored.app.doc["emitters"][0]["cadence"]["pins"], pins);
    assert!(restored.app.effect.cadence_report().is_none());
    key(&mut restored, Key::Z, Modifiers::COMMAND);
    assert_eq!(restored.app.snapshot, marked);
    restored.click("节奏擦除");
    let p = at_arc(&restored, 0.3);
    drag(&mut restored, &[p], Modifiers::default());
    assert_eq!(restored.app.snapshot, before);
    Ok(())
}

#[test]
fn writing72_sparse_turn_has_a_reversible_contour_control() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("swift_b")?)?;
    r.click("书写笔节奏");
    let selected = r.app.selected;
    let id = r.app.doc["emitters"][selected]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let snapshot = r.app.snapshot.clone();
    r.click("定位稀疏处");
    assert_eq!(r.app.tick, 254);
    assert_eq!(snapshot, r.app.snapshot);
    let frame = |r: &Session| {
        r.app
            .effect
            .cadence_report()
            .unwrap()
            .layer(&id)
            .unwrap()
            .frames[254]
    };
    assert_eq!(frame(&r).after, 2);
    r.click("保底 3 点");
    assert_eq!(r.app.doc["emitters"][selected]["cadence"]["minimum"], 3);
    assert_eq!(frame(&r).after, 0);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, snapshot);
    assert_eq!(frame(&r).after, 2);
    Ok(())
}

#[test]
fn writing72_graph_jump_and_dual_schedule_review_leave_the_document_untouched() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("pace72")?)?;
    let snapshot = r.app.snapshot.clone();
    r.click("书写笔节奏");
    r.click("最快一刻");
    assert_eq!(
        r.app.tick,
        r.app.effect.cadence_report().unwrap().layers[0].peaks[0]
    );
    let peak = r.app.tick;
    r.click("节奏图缩放");
    let plot = field(&r, "发射节奏图");
    let a = plot.center();
    let b = a + vec2(plot.shrink(4.).width() * 0.26, 0.);
    drag(&mut r, &[a, b], Modifiers::default());
    assert_eq!(r.app.tick, peak + 12);
    // The next click resolves against the same 48 ticks, not a sliding origin.
    drag(&mut r, &[a], Modifiers::default());
    assert!(r.app.tick.abs_diff(peak) <= 1);
    r.click("节奏图缩放");
    let a = field(&r, "发射节奏图").center();
    drag(&mut r, &[a], Modifiers::default());
    assert!(r.app.tick.abs_diff(120) < 2);
    r.app.start_render(&r.ctx);
    r.app.running = false;
    r.click("笔迹检查");
    r.click("原排程对照");
    r.click("最快一刻");
    assert_eq!(r.app.tick, 84);
    r.click("下一速度峰");
    assert_eq!(r.app.tick, 128);
    r.click("最大滞后");
    let frames = &r.app.effect.cadence_report().unwrap().layers[0].frames;
    assert!(
        frames
            .iter()
            .all(|f| f.lag_after <= frames[r.app.tick as usize].lag_after)
    );
    let panel = &r.app.render.as_ref().unwrap().continuity;
    assert!(panel.open && panel.compare);
    r.click("发射节奏");
    r.click("固定对照");
    assert!(!r.app.render.as_ref().unwrap().continuity.compare);
    assert_eq!(snapshot, r.app.snapshot);
    Ok(())
}

fn draw_narrow(r: &mut Session, events: Vec<Event>) {
    r.time += 0.035;
    let _ = r.ctx.run(
        egui::RawInput {
            time: Some(r.time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 640.))),
            events,
            ..Default::default()
        },
        |ctx| r.app.draw(ctx),
    );
}

fn narrow_click(r: &mut Session, label: &str) {
    let id = egui::Id::new(("assembly", label));
    r.ctx.data_mut(|data| data.remove::<Rect>(id));
    draw_narrow(r, vec![]);
    draw_narrow(r, vec![]);
    let p = field(r, label).center();
    assert!(r.ctx.content_rect().contains(p), "{label} at {p:?}");
    for event in [Event::PointerMoved(p), down(p, true), down(p, false)] {
        draw_narrow(r, vec![event]);
    }
}

#[test]
fn writing73_ribbon_keeps_the_first_practice_export_and_the_narrow_menu_reachable() -> Result<()> {
    let mut r = write_session()?;
    r.click("一笔起线");
    r.draw(vec![]);
    // The raw horizontal scroll area reports hit rects even outside the window.
    assert!(field(&r, "独立导出").right() <= r.ctx.content_rect().right());
    assert!(field(&r, "提按收锋").right() < field(&r, "保存副本").left());
    let mut r = write_session()?;
    narrow_click(&mut r, "选择作品");
    narrow_click(&mut r, "一笔起线");
    assert_eq!(r.app.doc["emitters"][0]["id"], "practice");
    narrow_click(&mut r, "选择练习");
    narrow_click(&mut r, "借墨还形");
    assert_eq!(r.app.doc["emitters"][0]["cadence"]["mode"], "contour");
    Ok(())
}

#[test]
fn writing86_ribbon_reserves_export_space_for_both_lists() -> Result<()> {
    let mut r = write_session()?;
    for step in ["选择作品", "选择练习"] {
        if step == "选择练习" {
            r.click("一笔起线");
        }
        for width in [960., 1220., 1240., 1480., 1540., 1800., 2100.] {
            r.ctx.data_mut(|d| {
                d.insert_temp(egui::Id::new("creation.viewport"), vec2(width, 800.));
            });
            r.draw(vec![]);
            r.draw(vec![]);
            let export = field(&r, "独立导出");
            assert!(
                export.right() <= width,
                "{step} at {width}, export {export:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn writing73_view_and_lookahead_are_reversible() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("thin73")?)?;
    r.click("书写笔节奏");
    let before = r.app.snapshot.clone();
    r.click("保真机位");
    r.click("保真机位侧面");
    assert_eq!(r.app.doc["emitters"][0]["cadence"]["view"], "side");
    let side = r.app.snapshot.clone();
    let p = field(&r, "轮廓前瞻").center();
    motion41_drag(&mut r, p, p + vec2(22., 0.), false);
    assert!(
        r.app.doc["emitters"][0]["cadence"]["forecast"]
            .as_u64()
            .is_some_and(|v| (5..=12).contains(&v))
    );
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, side);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, before);
    Ok(())
}

#[test]
fn writing73_contour_chart_jumps_both_ways_and_tracks_the_same_48_ticks() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("loan73")?)?;
    let before = r.app.snapshot.clone();
    r.click("书写笔节奏");
    let layer = &r.app.effect.cadence_report().unwrap().layers[0];
    let report = layer.contour.as_ref().unwrap();
    let peak = report
        .frames
        .iter()
        .zip(&layer.frames)
        .filter(|(_, pulse)| pulse.active)
        .map(|(f, _)| f.risk)
        .fold(0., f64::max);
    let start = r.app.tick;
    let to = report
        .transfers
        .iter()
        .map(|row| row.to)
        .min_by_key(|t| (*t <= start, *t))
        .unwrap();
    let tr = *report.transfers.iter().find(|row| row.to == to).unwrap();
    let link = format!("{} → {}  ·  {} 点", tr.from, tr.to, tr.count);
    r.click("下次借点");
    assert_eq!(r.app.tick, tr.to);
    r.click(&link);
    assert_eq!(r.app.tick, tr.from);
    r.click(&link);
    assert_eq!(r.app.tick, tr.to);
    r.click("最差轮廓");
    let i = r.app.tick as usize;
    let layer = &r.app.effect.cadence_report().unwrap().layers[0];
    assert!(layer.frames[i].active);
    assert_eq!(layer.contour.as_ref().unwrap().frames[i].risk, peak);
    r.app.start_render(&r.ctx);
    r.app.running = false;
    r.click("笔迹检查");
    r.click("原排程对照");
    r.click("节奏图缩放");
    let heat = field(&r, "轮廓热图");
    let pulse = field(&r, "发射节奏图");
    let p = heat.center() + vec2(34., 0.);
    drag(&mut r, &[p], Modifiers::default());
    let heat_tick = r.app.tick;
    drag(
        &mut r,
        &[Pos2::new(p.x, pulse.center().y)],
        Modifiers::default(),
    );
    assert_eq!(heat_tick, r.app.tick);
    for _ in 0..3 {
        draw_narrow(&mut r, vec![]);
    }
    let heat = field(&r, "轮廓热图");
    assert!(r.ctx.content_rect().contains_rect(heat), "{heat:?}");
    narrow_click(&mut r, "下次借点");
    assert_ne!(r.app.tick, heat_tick);
    assert_eq!(before, r.app.snapshot);
    Ok(())
}

fn screen74_cursor(r: &Session, u: f64) -> Pos2 {
    let rect = field(r, "补笔画面");
    let row = &r.app.doc["emitters"][r.app.selected];
    let s = settings(r, r.app.selected);
    let path = s.centerline_at(r.app.tick, 257);
    let map = r
        .app
        .effect
        .layer_map(row["id"].as_str().unwrap(), r.app.tick)
        .unwrap();
    let lens = mcfx::effect::cadence::screen::Camera::default();
    let point = map.point(path[(u * 256.) as usize]);
    let [x, y, _] = lens.project(point, r.app.tick, 240).unwrap();
    rect.center() + vec2((x - 639.5) as f32, (y - 359.5) as f32) * (rect.width() / 1280.)
}

#[test]
fn screen74_draw_cancel_compare_and_single_undo() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("thin73")?)?;
    r.click("书写笔补笔");
    r.click("框选保护");
    r.click("补笔仅本刻");
    let before = r.app.snapshot.clone();
    let full = field(&r, "补笔画面");
    let pos = screen74_cursor(&r, 0.5);
    assert!(full.contains(pos));
    let a = pos - vec2(16., 14.);
    let b = pos + vec2(16., 14.);
    motion41_drag(&mut r, a, b, true);
    assert!(!r.app.pen_dragging());
    motion41_drag(&mut r, a, b, false);
    let selected = r.app.tick;
    r.click("试算补笔");
    r.draw(vec![]);
    assert_eq!(r.app.snapshot, before);
    assert!(field(&r, "补笔画面").width() < full.width());
    r.click("补笔检查");
    r.click("最长缺口");
    assert_eq!(r.app.snapshot, before);
    r.click("应用补笔");
    let s = &r.app.doc["emitters"][0]["cadence"]["screen"];
    assert_eq!(s["profile"], "repair", "{}", r.app.message);
    let rules = s["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["action"], "protect");
    assert_eq!(rules[0]["start"], selected);
    assert_eq!(rules[0]["end"], selected + 1);
    assert!(
        rules[0]["arc"][0].as_f64().unwrap() < 0.5 && rules[0]["arc"][1].as_f64().unwrap() > 0.5
    );
    let changed = r.app.snapshot.clone();
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, before);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, changed);
    Ok(())
}

#[test]
fn screen74_camera_draft_ignores_view_changes_and_invalidates_on_edit() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("line74")?)?;
    let old = r.app.snapshot.clone();
    r.click("补笔镜头");
    r.click("复制机位");
    r.click("补笔运镜");
    r.click("试算补笔");
    r.click("补笔热区");
    r.click("补笔机位");
    r.click("补笔机位1");
    r.click("应用补笔");
    let list = r.app.doc["emitters"][0]["cadence"]["screen"]["cameras"]
        .as_array()
        .unwrap();
    assert_eq!(list.len(), 5);
    assert_eq!(list[4]["eye"], list[4]["end_eye"]);
    assert_eq!(list[4]["target"], list[4]["end_target"]);
    let applied = r.app.snapshot.clone();
    r.click("补笔镜头");
    r.click("标准四机位");
    r.click("试算补笔");
    r.click("复制机位");
    r.click("应用补笔");
    assert_eq!(r.app.snapshot, applied);
    r.click("还原补笔");
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, old);
    Ok(())
}

#[test]
fn screen74_explicit_step_change_and_disable_preserve_cadence() -> Result<()> {
    let mut r = write_session()?;
    trace(&mut r);
    r.click("笔触修线");
    r.click("书写笔补笔");
    let old = r.app.snapshot.clone();
    r.click("试算补笔");
    r.click("应用补笔");
    assert_eq!(r.app.snapshot, old);
    r.click("补笔隔刻");
    r.click("试算补笔");
    assert_eq!(r.app.snapshot, old);
    r.click("应用补笔");
    let row = &r.app.doc["emitters"][0];
    assert_eq!(row["schedule"]["interval_ticks"], 2, "{}", r.app.message);
    assert_eq!(row["cadence"]["screen"]["profile"], "screen");
    let enabled = r.app.snapshot.clone();
    r.click("关闭补笔");
    r.click("试算补笔");
    r.click("应用补笔");
    let row = &r.app.doc["emitters"][0];
    assert_eq!(row["cadence"]["mode"], "contour");
    assert!(row["cadence"].get("screen").is_none());
    assert_eq!(row["schedule"]["interval_ticks"], 2);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, enabled);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, old);
    Ok(())
}

#[test]
fn screen74_orbit_escape_and_budget_change_require_new_preview() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("line74")?)?;
    let old = r.app.snapshot.clone();
    r.click("补笔镜头");
    let turn = |r: &mut Session, cancel: bool| {
        let from = field(r, "补笔画面").center();
        let to = from + vec2(54., 26.);
        let secondary = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::default(),
        };
        r.draw(vec![Event::PointerMoved(from)]);
        r.draw(vec![secondary(from, true)]);
        assert!(r.app.pen_dragging());
        r.draw(vec![Event::PointerMoved(to)]);
        if cancel {
            key(r, Key::Escape, Modifiers::default());
        }
        r.draw(vec![secondary(to, false)]);
        r.draw(vec![]);
        assert!(!r.app.pen_dragging());
    };
    turn(&mut r, true);
    r.click("试算补笔");
    r.click("应用补笔");
    assert_eq!(r.app.snapshot, old);
    turn(&mut r, false);
    r.click("试算补笔");
    r.app.perf.policy.commands += 1;
    r.app.refresh_output();
    r.click("应用补笔");
    assert_eq!(r.app.snapshot, old);
    r.click("试算补笔");
    r.click("应用补笔");
    let camera = &r.app.doc["emitters"][0]["cadence"]["screen"]["cameras"][0];
    assert_ne!(camera["eye"], json!([0., 3.22, 8.]));
    assert_eq!(camera["target"], json!([0., 3.15, 0.]));
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, old);
    Ok(())
}

fn screen75_seek(r: &mut Session, layer: usize, tick: u32) {
    let row = field(r, &format!("风险轨道{layer}"));
    let x = r
        .app
        .tools
        .view
        .x(tick, row.left() + 116., row.width() - 126.);
    let at = Pos2::new(x, row.center().y);
    r.draw(vec![Event::PointerMoved(at)]);
    r.draw(vec![down(at, true)]);
    r.draw(vec![down(at, false)]);
    r.draw(vec![]);
}

#[test]
fn screen75_risks_focus_the_right_stroke_and_quick_fix_is_a_trial() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("fish_c")?)?;
    let original = r.app.snapshot.clone();
    r.click("补笔连续");
    r.draw(vec![]);
    screen75_seek(&mut r, 4, 250);
    assert_eq!((r.app.selected, r.app.tick), (4, 250));
    let report = r
        .app
        .effect
        .cadence_report()
        .unwrap()
        .layer("tail_high")
        .unwrap();
    let f = report.screen.as_ref().unwrap().frames[250];
    assert!(f.longest_px > 200.);
    r.click("连续试修");
    r.draw(vec![]);
    let compare = field(&r, "补笔画面");
    r.click("补笔划屏");
    r.draw(vec![]);
    let rect = field(&r, "补笔画面");
    assert!(rect.width() > compare.width());
    motion41_drag(&mut r, rect.center(), rect.center() + vec2(53., 4.), false);
    assert!(!r.app.pen_dragging());
    screen75_seek(&mut r, 5, 258);
    assert_eq!((r.app.selected, r.app.tick), (4, 250));
    assert_eq!(r.app.snapshot, original);
    r.click("应用补笔");
    let changed = &r.app.doc["emitters"][4]["cadence"]["screen"];
    assert_eq!(changed["continuity"], "contour");
    assert_eq!(changed["rules"][0]["action"], "essential");
    assert_eq!(changed["rules"][0]["start"], 250);
    assert_eq!(changed["rules"][0]["end"], 251);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, original);
    Ok(())
}

#[test]
fn screen75_box_tools_keep_whitespace_and_continuity_in_a_single_edit() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("line74")?)?;
    let original = r.app.snapshot.clone();
    r.click("框选关键");
    let pos = screen74_cursor(&r, 0.5);
    motion41_drag(&mut r, pos - vec2(10., 7.), pos + vec2(10., 7.), false);
    r.click("框选留白");
    let pos = screen74_cursor(&r, 0.7);
    motion41_drag(&mut r, pos - vec2(10., 7.), pos + vec2(10., 7.), false);
    r.click("补笔连续");
    r.click("连续意境优先");
    r.click("试算补笔");
    assert_eq!(r.app.snapshot, original);
    r.click("应用补笔");
    let changed = &r.app.doc["emitters"][0]["cadence"]["screen"];
    assert_eq!(changed["continuity"], "expressive");
    let rules = changed["rules"].as_array().unwrap();
    assert!(rules.iter().any(|r| r["action"] == "essential"));
    assert!(rules.iter().any(|r| r["action"] == "blank"));
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, original);
    Ok(())
}

#[test]
fn screen76_drag_reveals_one_draft_and_one_undo() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("line74")?)?;
    let old = r.app.snapshot.clone();
    r.click("补笔分段");
    r.draw(vec![]);
    let bar = field(&r, "分段选区");
    let at = |q: f32| Pos2::new(bar.left() + bar.width() * q, bar.center().y);
    motion41_drag(&mut r, at(0.6), at(0.4), false);
    r.draw(vec![]);
    r.click("分段锁定");
    r.click("分段行笔");
    r.click("试算补笔");
    assert_eq!(r.app.snapshot, old);
    r.click("应用补笔");
    let s = &r.app.doc["emitters"][0]["cadence"]["screen"];
    assert_eq!(s["balance"], "joint");
    let q = &s["segments"][0];
    assert_eq!(q["policy"], "hold");
    assert!((95..=97).contains(&q["start"].as_u64().unwrap()));
    assert!((144..=146).contains(&q["end"].as_u64().unwrap()));
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, old);
    Ok(())
}

#[test]
fn links77_gesture_rehearsal_from_empty_canvas() -> Result<()> {
    let mut r = write_session()?;
    let p = trace(&mut r);
    r.click("笔触修线");
    r.click("书写笔关联");
    let original = r.app.snapshot.clone();
    motion41_drag(&mut r, p[2], p[2] + vec2(6., -52.), true);
    assert_eq!(r.app.snapshot, original);
    drag(&mut r, &[p[2], p[2] - vec2(20., 35.)], Modifiers::default());
    assert!(settings(&r, 0).flex.is_some(), "{}", r.app.message);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, original);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    r.click("新笔触");
    let root = p[0] + vec2(0., -75.);
    drag(
        &mut r,
        &[root, root + vec2(23., -23.), root + vec2(63., -38.)],
        Modifiers::default(),
    );
    r.click("笔触修线");
    r.click("书写笔关联");
    let cursor = |r: &Session, index: usize, arc: f64| {
        let id = r.app.doc["emitters"][index]["id"].as_str().unwrap();
        let q = r.app.effect.stroke_anchor(id, r.app.tick, arc).unwrap();
        r.app
            .camera
            .project(r.app.editor.rect.unwrap(), q.map(|v| v as f32))
            .0
    };
    let a = cursor(&r, 1, 0.);
    let b = cursor(&r, 0, 0.34);
    drag(&mut r, &[a, b], Modifiers::default());
    let bind = settings(&r, 1).bind.unwrap();
    assert!((bind.arc - 0.34).abs() < 0.01);
    let before = r.app.snapshot.clone();
    let a = cursor(&r, 1, 0.);
    let b = cursor(&r, 0, 0.79);
    drag(&mut r, &[a, b], Modifiers::ALT);
    assert_eq!(
        r.app.doc["emitters"].as_array().unwrap().len(),
        3,
        "{}",
        r.app.message
    );
    let master = settings(&r, 2).bind.unwrap().master.unwrap();
    assert_eq!(r.app.doc["emitters"][1]["id"], master);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, before);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    let restored = r.app.snapshot.clone();
    let leaf = cursor(&r, 2, 0.7);
    let empty = r.app.editor.rect.unwrap().left_top() + vec2(44., 55.);
    r.app.focus_node(Node::Layer(2));
    r.click("笔触修线");
    r.click("书写笔关联");
    for (target, expected) in [(empty, 2), (leaf, 1)] {
        r.time += 0.65;
        r.draw(vec![Event::PointerMoved(target)]);
        for _ in 0..2 {
            r.draw(vec![down(target, true)]);
            r.draw(vec![down(target, false)]);
        }
        r.draw(vec![]);
        assert_eq!(r.app.selected, expected);
        assert_eq!(r.app.snapshot, restored);
    }
    Ok(())
}

fn motion78_cursor(r: &Session, arc: f64) -> Pos2 {
    let id = r.app.doc["emitters"][r.app.selected]["id"]
        .as_str()
        .unwrap();
    let v = r.app.effect.stroke_anchor(id, r.app.tick, arc).unwrap();
    r.app
        .camera
        .project(r.app.editor.rect.unwrap(), v.map(|x| x as f32))
        .0
}

fn motion78_at(r: &Session, t: u32, track: f32) -> Pos2 {
    let lane = field(r, "书写时间轴");
    let width = lane.width() - 126.;
    let x = r.app.tools.view.x(t, lane.left() + 116., width);
    Pos2::new(x, lane.top() + track)
}

#[test]
fn motion78_tip_mask_and_local_correction_from_blank() -> Result<()> {
    let mut r = write_session()?;
    trace(&mut r);
    r.click("笔触修线");
    r.click("书写笔动作");
    let before = r.app.snapshot.clone();
    r.click("新建动作");
    assert_ne!(r.app.snapshot, before, "{}", r.app.message);
    let start = r.app.snapshot.clone();
    let t = motion78_at(&r, 27, 10.);
    drag(&mut r, &[t], Modifiers::default());
    assert_eq!(r.app.tick, 27);
    let p = motion78_cursor(&r, 1.);
    let q = p + vec2(16., -32.);
    motion41_drag(&mut r, p, q, true);
    assert_eq!(r.app.snapshot, start);
    r.time += 0.8;
    drag(&mut r, &[p, q], Modifiers::default());
    let keys = &r.app.doc["stroke_motions"][0]["keys"];
    assert_eq!(keys[1]["tick"], 27, "{}", r.app.message);
    assert!(motion78_cursor(&r, 1.).distance(q) < 1.);
    let moved = r.app.snapshot.clone();
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, start);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, moved);
    let bank = r.app.doc["stroke_motions"].clone();
    r.click("动作本笔");
    let p = motion78_cursor(&r, 1.);
    drag(&mut r, &[p, p + vec2(-29., -18.)], Modifiers::SHIFT);
    assert!(settings(&r, 0).flex.is_some(), "{}", r.app.message);
    assert_eq!(r.app.doc["stroke_motions"], bank);
    r.click("动作遮罩");
    let a = motion78_cursor(&r, 0.39);
    let b = motion78_cursor(&r, 0.71);
    drag(&mut r, &[a, b], Modifiers::default());
    let masked = settings(&r, 0).drives[0].clone();
    assert!(masked.weight(0.54) < 0.1 && masked.weight(0.07) > 0.97);
    let a = motion78_cursor(&r, 0.39);
    let b = motion78_cursor(&r, 0.71);
    drag(&mut r, &[a, b], Modifiers::CTRL);
    assert!(settings(&r, 0).drives[0].weight(0.54) > 0.92);
    assert_eq!(r.app.doc["stroke_motions"], bank);
    Ok(())
}

#[test]
fn motion78_field_drag_path_and_retime_rehearsal() -> Result<()> {
    let mut r = write_session()?;
    trace(&mut r);
    r.click("笔触修线");
    r.click("笔触动作");
    r.click("新建动作");
    r.click("动作风场");
    r.click("启用空间风场");
    r.click("风场过境");
    let t = motion78_at(&r, 34, 10.);
    drag(&mut r, &[t], Modifiers::default());
    let zone = |r: &Session| -> mcfx::effect::stroke::WindZone {
        serde_json::from_value(r.app.doc["stroke_motions"][0]["field"].clone()).unwrap()
    };
    let center = |r: &Session| {
        r.app
            .camera
            .project(
                r.app.editor.rect.unwrap(),
                zone(r).origin(f64::from(r.app.tick)).map(|v| v as f32),
            )
            .0
    };
    assert_eq!(zone(&r).kind, mcfx::effect::stroke::WindKind::Front);
    let start = r.app.snapshot.clone();
    let camera = r.app.camera;
    r.click("取景风场");
    assert!(r.app.editor.rect.unwrap().center().distance(center(&r)) < 1.);
    assert!(zone(&r).radius as f32 * r.app.camera.zoom <= 3.11);
    r.click("还原镜头");
    assert_eq!(r.app.camera.target, camera.target);
    assert_eq!(r.app.camera.zoom, camera.zoom);
    assert_eq!(r.app.snapshot, start);
    let p = center(&r);
    motion41_drag(&mut r, p, p + vec2(-31., 12.), true);
    assert_eq!(r.app.snapshot, start);
    r.time += 0.8;
    let q = p - vec2(24., 34.);
    drag(&mut r, &[p, q], Modifiers::default());
    assert!(center(&r).distance(q) < 1., "{}", r.app.message);
    assert!(zone(&r).path.is_empty());
    let origin = zone(&r).center;
    r.click("移动时记录路径");
    let p = center(&r);
    drag(&mut r, &[p, p + vec2(47., 11.)], Modifiers::default());
    assert_eq!(zone(&r).center, origin);
    assert_eq!(zone(&r).path[1].tick, 34);
    let a = motion78_at(&r, 34, 50.);
    let b = motion78_at(&r, 51, 50.);
    drag(&mut r, &[a, b], Modifiers::default());
    assert_eq!(zone(&r).path[1].tick, 51, "{}", r.app.message);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(zone(&r).path[1].tick, 34);
    Ok(())
}

#[test]
fn motion78_extract_and_drag_a_named_crest_keeps_release_offsets() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("reed77")?)?;
    r.click("笔触动作");
    r.click("提取同形动作");
    assert_eq!(
        r.app.doc["stroke_motions"][0]["markers"]["crest"], 146,
        "{}",
        r.app.message
    );
    let before = r.app.snapshot.clone();
    let a = motion78_at(&r, 146, 30.);
    let b = motion78_at(&r, 161, 30.);
    motion41_drag(&mut r, a, b, true);
    assert_eq!(r.app.snapshot, before);
    r.time += 0.8;
    drag(&mut r, &[a, b], Modifiers::default());
    assert_eq!(
        r.app.doc["stroke_motions"][0]["markers"]["crest"], 161,
        "{}",
        r.app.message
    );
    assert_eq!(r.app.effect.stroke_release("dew"), Some(157));
    assert_eq!(r.app.effect.stroke_release("sun"), Some(179));
    let c = motion78_at(&r, 171, 30.);
    let after = r.app.snapshot.clone();
    drag(&mut r, &[b, c], Modifiers::default());
    assert_eq!(r.app.snapshot, after, "must refuse a duplicate key");
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, before);
    Ok(())
}

#[test]
fn frost79_paint_cancel_erase_and_reopen_without_moving_sites() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("pin79")?)?;
    r.click("书写笔外观");
    let original = r.app.snapshot.clone();
    let effect = mcfx::effect::Effect::parse(&original)?;
    r.click("细一档");
    assert!(
        r.app.doc["emitters"][0]["refine"]["base"]["size"]
            .as_f64()
            .unwrap()
            < 0.9
    );
    r.click("精修局部");
    let before = r.app.snapshot.clone();
    let a = at_arc(&r, 0.19);
    let b = at_arc(&r, 0.55);
    motion41_drag(&mut r, a, b, true);
    assert_eq!(r.app.snapshot, before);
    drag(&mut r, &[a, b], Modifiers::default());
    let marked = r.app.snapshot.clone();
    let count = |r: &Session| {
        r.app.doc["emitters"][0]["refine"]["marks"]
            .as_array()
            .map_or(0, Vec::len)
    };
    let n = count(&r);
    assert!(n > 1);
    let delta = effect.sampling_delta(&r.app.effect)?;
    assert!(delta.identical && delta.resized > 0 && delta.recolored > 0);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, before);
    let mut restored = motion41_session(&marked)?;
    restored.click("书写笔外观");
    restored.click("精修局部");
    let p = at_arc(&restored, 0.23);
    drag(&mut restored, &[p], Modifiers::CTRL);
    assert!(count(&restored) < n);
    key(&mut restored, Key::Z, Modifiers::COMMAND);
    assert_eq!(restored.app.snapshot, marked);
    Ok(())
}

#[test]
fn frost79_keys_have_their_own_lane_and_can_freeze_a_new_layout() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("pin79")?)?;
    r.click("书写笔外观");
    r.click("锁定采样");
    assert_eq!(r.app.doc["emitters"][0]["refine"]["locked"], false);
    r.click("锁定采样");
    assert!(r.app.doc["emitters"][0]["refine"]["reference"].is_object());
    let write = settings(&r, 0).write;
    r.click("精修动画");
    r.app.jump(42);
    r.click("加外观帧");
    r.click("霜白");
    r.draw(vec![]);
    let from = motion78_at(&r, 42, 29.);
    let to = motion78_at(&r, 61, 29.);
    let before = r.app.snapshot.clone();
    motion41_drag(&mut r, from, to, true);
    assert_eq!(r.app.snapshot, before);
    motion41_drag(&mut r, from, to, false);
    let k = &r.app.doc["emitters"][0]["refine"]["keys"][0];
    assert_eq!(k["tick"], 61);
    assert_eq!(k["look"]["mix"], 0.95);
    assert_eq!(settings(&r, 0).write, write);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, before);
    Ok(())
}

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

fn color_session(id: &str) -> Result<Session> {
    let mut r = motion41_session(flow::builtin_bytes(id)?)?;
    r.click("书写笔外观");
    r.click("精修色彩");
    r.app.jump(104);
    r.draw(vec![]);
    Ok(r)
}
#[test]
fn autumn80_move_add_stops_and_reopen_shared_ink() -> Result<()> {
    let mut r = color_session("link80")?;
    let start = r.app.snapshot.clone();
    let original = mcfx::effect::Effect::parse(&start)?;
    let stops = "/color_score/assets/0/grade/stops";
    let a = at_arc(&r, 0.50);
    let b = at_arc(&r, 0.76);
    motion41_drag(&mut r, a, b, true);
    assert_eq!(r.app.snapshot, start);
    motion41_drag(&mut r, a, b, false);
    let mid = r.app.doc.pointer(stops).unwrap()[1]["at"].as_f64().unwrap();
    // The selected returning stroke maps screen arc 0.76 to material 0.24.
    // Both opposite directions share the same movable gradient stop.
    let reverse = r.app.doc["emitters"][r.app.selected]["refine"]["color"]["reverse"] == true;
    let expected = if reverse { 0.24 } else { 0.76 };
    assert!((mid - expected).abs() < 0.04, "{mid} {}", r.app.message);
    assert!(!r.app.message.contains("已取消"));
    let moved = r.app.snapshot.clone();
    assert_eq!(
        r.app.doc["emitters"],
        serde_json::from_slice::<Value>(&start)?["emitters"]
    );
    let delta = original.sampling_delta(&r.app.effect)?;
    assert!(delta.identical && delta.resized == 0 && delta.output_recolored > 0);
    let p = at_arc(&r, 0.30);
    drag(&mut r, &[p], Modifiers::SHIFT);
    assert_eq!(
        r.app.doc.pointer(stops).unwrap().as_array().unwrap().len(),
        4
    );
    let saved = r.app.snapshot.clone();
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, moved);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, start);
    let restored = motion41_session(&saved)?;
    assert_eq!(restored.app.snapshot, saved);
    Ok(())
}
#[test]
fn autumn80_three_timing_lanes_are_independent_and_undoable() -> Result<()> {
    let mut r = color_session("link80")?;
    let start = r.app.snapshot.clone();
    let mut docs = vec![start.clone()];
    let h = (field(&r, "书写时间轴").height() - 22.) / 3.;
    let local = format!("/emitters/{}/refine/color/grade/keys", r.app.selected);
    for (i, path) in [
        "/color_score/master/keys",
        "/color_score/assets/0/grade/keys",
        &local,
    ]
    .into_iter()
    .enumerate()
    {
        let y = 21. + (i as f32 + 0.5) * h;
        let t = 26 + 46 * i as u32;
        let p = motion78_at(&r, t, y);
        let q = motion78_at(&r, t + 23, y);
        double_click(&mut r, p);
        let key_at = |r: &Session| r.app.doc.pointer(path).and_then(|k| k[0]["tick"].as_u64());
        assert_eq!(key_at(&r), Some(t as u64), "{path}: {}", r.app.message);
        let created = r.app.snapshot.clone();
        motion41_drag(&mut r, p, q, true);
        assert_eq!(r.app.snapshot, created);
        motion41_drag(&mut r, p, q, false);
        assert_eq!(key_at(&r), Some((t + 23) as u64));
        docs.push(r.app.snapshot.clone());
        key(&mut r, Key::Delete, Modifiers::default());
        assert_eq!(key_at(&r), None);
        key(&mut r, Key::Z, Modifiers::COMMAND);
        assert_eq!(&r.app.snapshot, docs.last().unwrap());
    }
    for doc in docs[..3].iter().rev() {
        key(&mut r, Key::Z, Modifiers::COMMAND);
        key(&mut r, Key::Z, Modifiers::COMMAND);
        assert_eq!(&r.app.snapshot, doc);
    }
    Ok(())
}
#[test]
fn autumn80_scheme_and_local_copy_preserve_locked_budget() -> Result<()> {
    let mut r = color_session("red80")?;
    let start = r.app.snapshot.clone();
    let original = mcfx::effect::Effect::parse(&start)?;
    r.click("色彩色板");
    r.click("配色霜蓝");
    assert_eq!(r.app.doc["color_score"]["active"], "snow");
    let cold = r.app.snapshot.clone();
    let d = original.sampling_delta(&r.app.effect)?;
    assert!(d.identical && d.resized == 0 && d.output_recolored > 1000);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, start);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, cold);
    r.click("色彩关联");
    r.click("当前笔转为独立副本");
    assert_eq!(
        r.app.doc["color_score"]["assets"].as_array().unwrap().len(),
        4
    );
    let d = mcfx::effect::Effect::parse(&cold)?.sampling_delta(&r.app.effect)?;
    assert!(d.identical && d.resized + d.recolored == 0);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, cold);
    Ok(())
}

#[test]
fn autumn80_library_refresh_rejects_stale_disk_and_undo_only_changes_the_work() -> Result<()> {
    use mcfx::project::Project;
    use std::{
        fs,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };
    fn wait_button(r: &mut Session, label: &str) {
        let key = egui::Id::new(("assembly", label));
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            r.ctx.data_mut(|d| d.remove::<Rect>(key));
            r.draw(vec![]);
            if r.ctx.data(|d| d.get_temp::<Rect>(key)).is_some() {
                break;
            }
            assert!(Instant::now() < until, "{label} · {}", r.app.message);
            std::thread::sleep(Duration::from_millis(18));
        }
    }
    let root = std::env::temp_dir().join(format!(
        "mcfx-shared-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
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
    let mut r = color_session("link80")?;
    r.app.workspace.project = Some(Project::open(&root)?);
    r.click("色彩工程库");
    r.click("保存为工程外观");
    let mut second = Project::open(&root)?;
    let (mut look, first) = second.read_look("lantern")?;
    let linked = r.app.snapshot.clone();
    assert_eq!(
        r.app.doc["color_score"]["assets"][0]["origin"]["revision"],
        look.revision()?
    );
    r.click("预览刷新本作");
    wait_button(&mut r, "应用到作品 · 可撤销");
    look.asset.grade.tone.lightness = 0.17;
    let changed = second.save_look(&look, Some(&first))?;
    r.click("应用到作品 · 可撤销");
    assert!(
        r.app.message.contains("预览期间已更改"),
        "{}",
        r.app.message
    );
    assert_eq!(r.app.snapshot, linked);
    r.click("重新读取");
    r.click("预览刷新本作");
    wait_button(&mut r, "应用到作品 · 可撤销");
    r.click("应用到作品 · 可撤销");
    assert_eq!(
        r.app.doc["color_score"]["assets"][0]["origin"]["revision"],
        look.revision()?
    );
    let delta = mcfx::effect::Effect::parse(&linked)?.sampling_delta(&r.app.effect)?;
    assert!(delta.identical && delta.output_recolored > 0 && delta.output_resized == 0);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, linked);
    assert_eq!(second.read_look("lantern")?.1, changed);
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn autumn80_flow_inspector_keeps_long_shared_timings_on_short_works() -> Result<()> {
    let mut d: Value = serde_json::from_slice(flow::builtin_bytes("link80")?)?;
    d["emitters"][0]["refine"]["color"]["delay"] = json!(-487);
    d["color_score"]["assets"][0]["flow"] =
        json!({"mode":"sequence","span":462.0,"hold":690,"step":289.0});
    let mut r = motion41_session(&serde_json::to_vec(&d)?)?;
    let saved = r.app.snapshot.clone();
    r.click("书写笔外观");
    r.click("精修色彩");
    for name in [
        "色彩流动",
        "色彩关联",
        "色彩色板",
        "色彩工程库",
        "色彩调色",
        "色彩流动",
    ] {
        r.click(name);
        r.draw(vec![]);
        assert_eq!(saved, r.app.snapshot, "打开 {name} 不应改写时长或延迟");
    }
    Ok(())
}

#[test]
fn lamp81_reopen_and_scrub_each_study_keeps_original_palette_and_animation() -> Result<()> {
    for id in [
        "lamp81", "wick81", "pool81", "hues81", "gaze81", "qiu81_a", "qiu81_b", "qiu81_c",
    ] {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        let before = r.app.snapshot.clone();
        r.click("书写笔外观");
        r.click("精修色彩");
        r.click("色彩光色");
        for (i, page) in ["光色叠层", "光色光调", "光色焦点", "光色检查", "光色光区"]
            .into_iter()
            .enumerate()
        {
            r.click(page);
            let tick = 48 + 37 * i as u32;
            let a = motion78_at(&r, tick - 17, 10.);
            let b = motion78_at(&r, tick, 10.);
            drag(&mut r, &[a, b], Modifiers::default());
            assert_eq!(r.app.tick, tick, "{id} {page}");
            assert_eq!(r.app.snapshot, before, "{id} {page}");
        }
        assert_eq!(r.app.doc, serde_json::from_slice::<Value>(src)?);
        assert!(!r.app.dirty());
    }
    Ok(())
}

#[test]
fn lamp81_direct_motion_cancels_and_commits_once() -> Result<()> {
    let mut r = color_session("link80")?;
    let original = r.app.snapshot.clone();
    r.click("色彩光色");
    for name in ["光色焦点", "光色检查", "光色叠层", "光色光区"] {
        r.click(name);
    }
    assert_eq!(r.app.snapshot, original);
    r.click("新建光区");
    let pos = |r: &Session| {
        let center = r.app.doc["color_score"]["lighting"]["layers"][0]["pose"]["center"].clone();
        let p: [f32; 3] = serde_json::from_value(center).unwrap();
        r.app.camera.project(r.app.editor.rect.unwrap(), p).0
    };
    let a = pos(&r);
    let b = a + egui::vec2(41., -22.);
    let initial = r.app.snapshot.clone();
    motion41_drag(&mut r, a, b, true);
    assert_eq!(r.app.snapshot, initial);
    motion41_drag(&mut r, a, b, false);
    assert!(
        pos(&r).distance(b) < 1.5,
        "{:?} {:?} {}",
        pos(&r),
        b,
        r.app.message
    );
    let moved = r.app.snapshot.clone();
    let delta = mcfx::effect::Effect::parse(&original)?.sampling_delta(&r.app.effect)?;
    assert!(delta.identical && delta.resized == 0 && delta.output_recolored > 0);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, initial);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, moved);
    r.click("跟随选中笔");
    let l = mcfx::effect::stroke::palette::Score::read(&r.app.doc)?
        .lighting
        .unwrap()
        .layers
        .remove(0);
    let c = l.world(&r.app.effect, r.app.tick).unwrap().center;
    assert!(
        r.app
            .camera
            .project(r.app.editor.rect.unwrap(), c.map(|x| x as f32))
            .0
            .distance(b)
            < 1.5
    );
    r.click("加空间帧");
    r.app.jump(130);
    r.draw(vec![]);
    let c = l.world(&r.app.effect, r.app.tick).unwrap().center;
    let q = r
        .app
        .camera
        .project(r.app.editor.rect.unwrap(), c.map(|x| x as f32))
        .0;
    drag(&mut r, &[q, q + egui::vec2(0., 42.)], Modifiers::SHIFT);
    let stack = mcfx::effect::stroke::palette::Score::read(&r.app.doc)?
        .lighting
        .unwrap();
    assert_eq!(stack.layers[0].keys.len(), 2);
    assert_eq!(stack.layers[0].keys[1].tick, 130);
    let restored = motion41_session(&r.app.snapshot)?;
    assert_eq!(restored.app.snapshot, r.app.snapshot);
    Ok(())
}
#[test]
fn lamp81_independent_tracks_and_solo_undo() -> Result<()> {
    let mut r = color_session("link80")?;
    r.click("色彩光色");
    r.click("新建光区");
    let h = (field(&r, "书写时间轴").height() - 22.) / 3.;
    for (i, path) in [
        "/color_score/lighting/layers/0/keys",
        "/color_score/lighting/layers/0/grade/keys",
        "/color_score/lighting/attention/keys",
    ]
    .into_iter()
    .enumerate()
    {
        let y = 21. + (i as f32 + 0.5) * h;
        let t = 26 + 46 * i as u32;
        let (p, q) = (motion78_at(&r, t, y), motion78_at(&r, t + 23, y));
        double_click(&mut r, p);
        let get = |s: &Session| s.app.doc.pointer(path).and_then(|v| v[0]["tick"].as_u64());
        assert_eq!(get(&r), Some(t as u64), "{path} {}", r.app.message);
        let created = r.app.snapshot.clone();
        motion41_drag(&mut r, p, q, true);
        assert_eq!(r.app.snapshot, created);
        motion41_drag(&mut r, p, q, false);
        assert_eq!(get(&r), Some(u64::from(t + 23)));
        let moved = r.app.snapshot.clone();
        key(&mut r, Key::Delete, Modifiers::default());
        assert_eq!(get(&r), None);
        key(&mut r, Key::Z, Modifiers::COMMAND);
        assert_eq!(r.app.snapshot, moved);
    }
    r.click("光色叠层");
    let before = r.app.snapshot.clone();
    r.click("复制光区");
    r.click("光区独奏");
    assert_eq!(
        r.app.doc["color_score"]["lighting"]["layers"][1]["solo"],
        true
    );
    key(&mut r, Key::Z, Modifiers::COMMAND);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, before);
    Ok(())
}

#[test]
fn ferry82_point_sources_pick_drag_and_reopen_without_strokes() -> Result<()> {
    let point = |id: &str, x: f64, rgb: [f64; 3]| {
        json!({
            "id":id, "source":{"type":"points","points":[{"position":[x,2.,0.]}]},
            "schedule":{"type":"repeating","start_tick":0,"end_tick":23,"interval_ticks":1},
            "output":{"particle":"minecraft:dust","config":{"color":{"const":rgb},"scale":{"const":0.6}}}
        })
    };
    let doc = json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8",
        "id":"link_ui", "timeline":{"duration_ticks":24,"loop":false},
        "emitters":[point("water",-0.4,[0.05,0.24,0.48]),point("spark",0.4,[1.,0.35,0.02])]
    });
    let mut r = motion41_session(&serde_json::to_vec(&doc)?)?;
    let start = r.app.snapshot.clone();
    r.click("形状");
    r.click("统一光色");
    r.draw(vec![]);
    assert!(r.app.pen_open());
    assert_eq!(r.app.snapshot, start);
    r.click("新建光区");
    r.click("只照选中层");
    let fixed = r.app.snapshot.clone();
    r.click("视口拾取");
    key(&mut r, Key::Escape, Modifiers::default());
    assert_eq!(r.app.snapshot, fixed);
    r.click("视口拾取");
    r.draw(vec![]);
    let a = r
        .app
        .camera
        .project(r.app.editor.rect.unwrap(), [0.4, 2., 0.])
        .0;
    r.time += 0.65;
    drag(&mut r, &[a], Modifiers::default());
    let l = &r.app.doc["color_score"]["lighting"]["layers"][0];
    assert_eq!(l["link"]["source"], "spark", "{}", r.app.message);
    assert_eq!(l["link"]["part"], "material");
    assert_eq!(l["layers"], json!(["water"]));
    assert_eq!(r.app.doc["emitters"], doc["emitters"]);
    let d = mcfx::effect::Effect::parse(&start)?.sampling_delta(&r.app.effect)?;
    assert!(d.identical && d.output_resized == 0 && d.output_recolored > 0);
    let linked = r.app.snapshot.clone();
    let b = a + egui::vec2(32., -16.);
    r.time += 0.65;
    motion41_drag(&mut r, a, b, true);
    assert_eq!(r.app.snapshot, linked);
    motion41_drag(&mut r, a, b, false);
    let moved = r.app.snapshot.clone();
    assert_ne!(moved, linked);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, linked);
    key(&mut r, Key::Y, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, moved);
    r.click("取消联动");
    assert!(r.app.doc["color_score"]["lighting"]["layers"][0]["link"].is_null());
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, moved);
    let mut reopened = motion41_session(&moved)?;
    assert!(reopened.app.pen_open());
    reopened.app.start_render(&reopened.ctx);
    reopened.app.running = false;
    reopened.click("背景与调色");
    reopened.click("只对照动态光色");
    assert!(reopened.app.render.as_ref().unwrap().grade_state().0);
    reopened.click("差异热图");
    key(&mut reopened, Key::Escape, Modifiers::default());
    assert!(reopened.app.render.is_none());
    assert_eq!(reopened.app.snapshot, moved);
    Ok(())
}

#[test]
fn ferry82_unification_is_explicit_and_undoable_for_old_projects() -> Result<()> {
    let mut r = color_session("lamp81")?;
    let start = r.app.snapshot.clone();
    r.click("色彩光色");
    r.click("光色联动");
    assert_eq!(r.app.snapshot, start);
    r.click("启用统一光色");
    assert_eq!(r.app.doc["color_score"]["lighting"]["unified"], true);
    let enabled = r.app.snapshot.clone();
    r.click("跟随选中层");
    let id = &r.app.doc["emitters"][r.app.selected]["id"];
    let l = r.app.doc["color_score"]["lighting"]["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| &l["link"]["source"] == id)
        .expect("source linked to selected stroke");
    assert!(l["follow"].is_null());
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, enabled);
    key(&mut r, Key::Z, Modifiers::COMMAND);
    assert_eq!(r.app.snapshot, start);
    Ok(())
}

#[test]
fn ferry82_mixed_layers_keep_narrow_watches_and_unrelated_drivers() -> Result<()> {
    let mut doc: Value = serde_json::from_slice(flow::builtin_bytes("glow82")?)?;
    doc["color_score"]["lighting"]["watches"] = json!([{
        "layer":"start", "arc":[0.49,0.49005], "start":0, "pin":2, "end":8, "tolerance":0.01
    }]);
    let mut r = motion41_session(&serde_json::to_vec(&doc)?)?;
    r.click("光色保护区");
    r.draw(vec![]);
    assert_eq!(r.app.doc, doc);
    assert!(!r.app.dirty());
    // Pruning must retain a live non-stroke driver. Once either endpoint
    // disappears, a targeted light must not become a global adjustment.
    crate::studio::focus::prune_layers(&mut r.app.doc);
    assert_eq!(r.app.doc, doc);
    for removed in [0, 1] {
        let mut d = doc.clone();
        d["emitters"].as_array_mut().unwrap().remove(removed);
        crate::studio::focus::prune_layers(&mut d);
        assert!(
            d["color_score"]["lighting"]["layers"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
    Ok(())
}
