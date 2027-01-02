use super::*;

const STUDIES: &[(&str, &str, &[&str])] = &[
    (
        "puff88",
        "墨境 · 蒲风",
        &["蒲风立茎", "绒球结籽", "三株迎风"],
    ),
    (
        "tuft88",
        "墨境 · 一絮",
        &["一絮立茎", "绒球结籽", "单絮离茎"],
    ),
    ("ink88", "一源三色", &["一笔起线", "一源三色"]),
    ("lamp88", "沿线悬灯", &["一笔起线", "沿线悬灯"]),
    ("bend88", "风过草尖", &["一笔起线", "风过草尖"]),
    ("hl88_a", "风过长廊 · 原作", &[]),
    ("hl88_b", "风过长廊 · 同源", &["三铃同源"]),
    ("hl88_c", "风过长廊 · 逐风", &["东铃逐风"]),
];

#[test]
fn gui_only_from_blank_puff88() -> Result<()> {
    for &(id, title, steps) in STUDIES {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("hl88_") {
            recipe.extend(["勾檐悬铃", "系笺引风", "风至铃响"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

// Hand-draw a ninth, independent work. No guided step and no sample file.
#[test]
fn gui_only_from_blank_free_puff88() -> Result<()> {
    use super::free_ride::{save_and_reopen, shortcut};

    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.root = test_directory("free88")?;
    app.workflow(None)?;
    let mut s = Session {
        app,
        ctx,
        time: 0.,
        log: vec![],
    };
    s.click("空白造型");
    s.draw(vec![]);
    ensure!(s.app.effect.frame(0)?.is_empty());
    s.type_text("作品 ID", "free88");
    s.type_text("作品名称", "双弧");
    for title in ["命名", "形状", "书写笔", "笔触面XY"] {
        s.click(title);
    }
    s.draw(vec![]);
    let center = s.app.editor.rect.context("未打开视口")?.center();
    let path = [
        vec2(-90., 56.),
        vec2(-54., -6.),
        vec2(3., -42.),
        vec2(75., -59.),
    ]
    .map(|p| center + p);
    s.draw(vec![Event::PointerMoved(path[0])]);
    s.draw(vec![down(path[0], true)]);
    for &p in &path[1..] {
        s.draw(vec![Event::PointerMoved(p)]);
    }
    s.draw(vec![down(path[3], false)]);
    s.draw(vec![]);
    s.log.push("手绘四点弧线".into());
    ensure!(
        s.app.doc["emitters"][0]["source"]["kind"] == "ink_stroke",
        "{}",
        s.app.message
    );
    let source = s.app.doc["emitters"].clone();
    let frame = |app: &Studio| -> Result<Vec<_>> {
        Ok(app
            .effect
            .frame(24)?
            .into_iter()
            .map(|p| (p.position, p.dust.color))
            .collect())
    };
    let original = frame(&s.app)?;
    ensure!(!original.is_empty());
    for title in ["运动", "共享轨迹", "组件", "从本层创建", "关联复制"] {
        s.click(title);
    }
    s.draw(vec![]);
    ensure!(
        s.app.doc["components"][0]["instances"]
            .as_array()
            .is_some_and(|v| v.len() == 1)
    );
    let double = frame(&s.app)?;
    ensure!(double.len() == 2 * original.len());
    let before = s.app.snapshot.clone();
    s.click("单独染色");
    s.draw(vec![]);
    let after = s.app.snapshot.clone();
    let colored = frame(&s.app)?;
    ensure!(s.app.doc["emitters"] == source && colored.len() == double.len());
    ensure!(double.iter().zip(&colored).all(|(a, b)| a.0 == b.0));
    ensure!(double.iter().zip(&colored).any(|(a, b)| a.1 != b.1));
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == before && frame(&s.app)? == double);
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == after && frame(&s.app)? == colored);
    let restored = save_and_reopen(s, "free88")?;
    ensure!(frame(&restored)? == colored);
    Ok(())
}

#[test]
fn puff88_home_and_compact_menu_are_lossless() -> Result<()> {
    for (name, id, category) in [
        ("墨境 · 蒲风", "puff88", ""),
        ("一絮", "tuft88", ""),
        ("一源三色", "ink88", ""),
        ("沿线悬灯", "lamp88", "组件与阵列"),
        ("风过草尖", "bend88", "组件与阵列"),
        ("风过长廊 · 原作", "hl88_a", "长廊对照"),
        ("风过长廊 · 同源", "hl88_b", "长廊对照"),
        ("风过长廊 · 逐风", "hl88_c", "长廊对照"),
    ] {
        let ctx = Context::default();
        let mut app = Studio::start(&ctx)?;
        app.workflow(None)?;
        let mut s = Session {
            app,
            ctx,
            time: 0.,
            log: vec![],
        };
        if !category.is_empty() {
            s.ctx
                .data_mut(|d| d.insert_temp(egui::Id::new("creation.viewport"), vec2(1190., 750.)));
            s.open_older_example("更多习作…");
            s.click(category);
        }
        s.click(name);
        s.draw(vec![]);
        assert_eq!(s.app.doc["id"], id);
        assert_eq!(s.app.tick, pen_preview(id).unwrap());
        assert!(!s.app.dirty());
        assert_eq!(
            s.app.doc,
            serde_json::from_slice::<Value>(flow::builtin_bytes(id)?)?
        );
    }
    Ok(())
}

#[test]
fn puff88_viewport_cancel_then_drag_one_linked_flower() -> Result<()> {
    use super::free_ride::shortcut;
    use mcfx::effect::component::definitions;
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut s = Session {
        app,
        ctx,
        time: 0.,
        log: vec![],
    };
    s.click("墨境 · 蒲风");
    s.draw(vec![]);
    if !s.app.ride_open() {
        s.click("运动");
        s.click("共享轨迹");
    }
    s.click("组件");
    s.draw(vec![]);
    ensure!(!s.app.dirty());
    let old = s.app.snapshot.clone();
    let mut group = definitions(&s.app.doc)?.remove(0);
    let offset = group.instances[0].offset;
    let at = std::array::from_fn(|i| (group.pivot[i] + offset[i]) as f32);
    let rect = s.app.editor.rect.context("未打开组件视口")?;
    let p = s.app.physics_camera().project(rect, at).0;
    let q = p + vec2(26., -12.);
    ensure!(rect.contains(p) && rect.contains(q));
    for cancel in [true, false] {
        s.draw(vec![Event::PointerMoved(p)]);
        s.draw(vec![down(p, true)]);
        s.draw(vec![Event::PointerMoved(q)]);
        ensure!(s.app.snapshot == old);
        if cancel {
            shortcut(&mut s, egui::Key::Escape, false);
        }
        s.draw(vec![down(q, false)]);
        s.draw(vec![]);
        if cancel {
            ensure!(s.app.snapshot == old && !s.app.dirty());
        }
    }
    let new = s.app.snapshot.clone();
    let moved = definitions(&s.app.doc)?.remove(0);
    let target = moved.instances[0].offset;
    ensure!(
        target != offset && target[1] == offset[1],
        "{}",
        s.app.message
    );
    group.instances[0].offset = target;
    assert_eq!(serde_json::to_value(group)?, serde_json::to_value(moved)?);
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == old);
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == new);
    Ok(())
}

#[test]
fn puff88_reuse_a_project_snapshot_undo_and_keep_source_intact() -> Result<()> {
    use super::free_ride::shortcut;
    let root = test_directory("puff88-library")?;
    fs::create_dir_all(root.join("src/demo"))?;
    fs::write(
        root.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        root.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut s = Session {
        app,
        ctx,
        time: 0.,
        log: vec![],
    };
    s.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("creation.viewport"), vec2(1580., 1220.)));
    s.click("一源三色");
    s.draw(vec![]);
    s.app.workspace.project = Some(mcfx::project::Project::open(&root)?);
    let old = s.app.snapshot.clone();
    s.click("工程组件库");
    for _ in 0..8 {
        s.draw(vec![]);
    }
    s.click("保存组件");
    s.draw(vec![]);
    let file = root.join("content/fx_components/motif.json");
    let saved = fs::read(&file)?;
    ensure!(s.app.snapshot == old);
    s.click("装入组件");
    s.draw(vec![]);
    let revised = s.app.snapshot.clone();
    ensure!(
        revised != old && s.app.doc["components"][1]["id"] == "part1",
        "{}",
        s.app.message
    );
    ensure!(s.app.effect.frame(135)?.len() == 16);
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == old && s.app.effect.frame(135)?.len() == 12);
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == revised && fs::read(file)? == saved);
    fs::remove_dir_all(root)?;
    Ok(())
}

// Generated copies and pre-existing linked siblings both have runtime-only
// modulation coordinates. Editing a track may never serialize those values.
#[test]
fn puff88_modulation_roundtrip_uses_authored_links_and_anchors() -> Result<()> {
    use mcfx::effect::ride::modulation::Modulator;
    for (id, title) in [("puff88", "墨境 · 蒲风"), ("hl88_c", "风过长廊 · 逐风")] {
        let ctx = Context::default();
        let mut app = Studio::start(&ctx)?;
        app.workflow(None)?;
        let mut s = Session {
            app,
            ctx,
            time: 0.,
            log: vec![],
        };
        if id == "hl88_c" {
            s.open_older_example("更多习作…");
            s.click("长廊对照");
        }
        s.click(title);
        s.draw(vec![]);
        ensure!(s.app.doc["id"] == id);
        let mut source: Modulator = serde_json::from_value(s.app.doc["modulators"][0].clone())?;
        let runtime = s.app.effect.ride_plan.modulators[0].clone();
        ensure!(source != runtime);
        s.click("调制");
        for action in ["旁路本轨", "恢复本轨"] {
            s.click(action);
            s.draw(vec![]);
            source.enabled = !source.enabled;
            let saved: Modulator = serde_json::from_value(s.app.doc["modulators"][0].clone())?;
            assert_eq!(source, saved, "{id} {}", s.app.message);
        }
        assert_eq!(s.app.effect.ride_plan.modulators[0], runtime);
        if id == "hl88_c" {
            assert_eq!(
                s.app
                    .effect
                    .ride_plan
                    .instances
                    .iter()
                    .map(|i| i.contact.tick)
                    .max(),
                Some(231)
            );
        }
    }
    Ok(())
}

// A panel fixture, separate from the eight guided works and the free study.
// The original event-parameter lesson has a public manual knob.
#[test]
fn puff88_instance_override_and_reset_leave_the_source_parameter_untouched() -> Result<()> {
    use mcfx::effect::component;
    let mut doc: Value = serde_json::from_slice(flow::builtin_bytes("drive86")?)?;
    component::capture(&mut doc, "pool_group", &["water".into()], [0.; 3])?;
    component::edit(
        &mut doc,
        "pool_group",
        "ripple",
        Some(serde_json::json!({
            "offset":[2.,0.,0.],"parameters":{"pool.impact":0.25}
        })),
    )?;
    let mut s = motion41_session(&serde_json::to_vec(&doc)?)?;
    s.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("creation.viewport"), vec2(1580., 1220.)));
    s.click("恢复默认 pool.impact");
    s.draw(vec![]);
    ensure!(
        s.app.doc["components"][0]["instances"][0]
            .get("parameters")
            .is_none()
    );
    s.click("单独设置 pool.impact");
    s.draw(vec![]);
    let value = &s.app.doc["components"][0]["instances"][0]["parameters"]["pool.impact"];
    assert_eq!(*value, doc["response_clips"][0]["params"][0]["value"]);
    assert_eq!(s.app.doc["response_clips"], doc["response_clips"]);
    Ok(())
}
