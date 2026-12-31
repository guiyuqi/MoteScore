use super::*;
const STUDIES: &[(&str, &str, &[&str])] = &[
    (
        "rain85",
        "墨境 · 听雨",
        &["听雨荷叶", "斜雨入池", "映光溅玉"],
    ),
    (
        "drop85",
        "墨境 · 一响",
        &["一响勾叶", "斜雨入池", "映光溅玉"],
    ),
    ("chime85", "一触多响", &["一笔起线", "一触多响"]),
    ("trio85", "一式三用", &["一笔起线", "一式三用"]),
    ("pace85", "错落有致", &["一笔起线", "错落有致"]),
    ("dew85_a", "跳珠 · 原作", &[]),
    ("dew85_b", "跳珠 · 合轨", &["合轨点水"]),
    ("dew85_c", "跳珠 · 余韵", &["合轨点水", "余韵收笔"]),
];
#[test]
fn gui_only_from_blank_rain85() -> Result<()> {
    for &(id, title, steps) in STUDIES {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("dew85_") {
            recipe.extend(["跳珠展叶", "叶尖凝珠", "三次入水", "珠沫散金"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

// The ninth run is intentionally absent from both the built-in shelf and the
// ribbon recipes. Only standard track, shape, clip and export tools are used.
#[test]
fn gui_only_from_blank_free_clip85() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    let dir = test_directory("free85")?;
    app.root = dir.clone();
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
    s.type_text("作品 ID", "free85");
    s.type_text("作品名称", "星潮");
    for action in ["命名", "运动", "共享轨迹", "新轨迹"] {
        s.click(action);
    }
    s.draw(vec![]);
    let before = s.app.snapshot.clone();
    for (index, dy) in [(0, -72.), (1, 72.)] {
        let track = &s.app.doc["rides"][0]["keys"][index]["value"];
        let world: [f32; 3] = serde_json::from_value(track.clone())?;
        let rect = s.app.editor.rect.context("没有视口")?;
        let p = s.app.physics_camera().project(rect, world).0;
        let q = p + vec2(0., dy);
        ensure!(rect.contains(p) && rect.contains(q));
        s.draw(vec![Event::PointerMoved(p)]);
        s.draw(vec![down(p, true)]);
        s.draw(vec![Event::PointerMoved(q)]);
        s.draw(vec![down(q, false)]);
        ensure!(s.app.snapshot != before, "没有移动轨迹端点");
    }
    ensure!(
        s.app.doc["rides"][0]["keys"][0]["value"][1]
            .as_f64()
            .unwrap()
            > 0.
    );
    ensure!(
        s.app.doc["rides"][0]["keys"][1]["value"][1]
            .as_f64()
            .unwrap()
            < 0.
    );
    for action in ["事件", "片段", "环形层", "图层", "星形层"] {
        s.click(action);
    }
    s.draw(vec![]);
    ensure!(
        s.app.doc["response_clips"][0]["events"]
            .as_array()
            .is_some_and(|a| a.len() == 2),
        "{:?} {}",
        s.log,
        s.app.message
    );
    let trigger = s.app.effect.ride_plan.instances[0].contact.tick;
    ensure!(s.app.effect.frame(trigger)?.len() == 36);
    s.click("本次");
    let initial = s.app.snapshot.clone();
    let rect = s.app.editor.rect.unwrap();
    let now = s.app.effect.ride_plan.instances[0].contact.position;
    let point = s
        .app
        .physics_camera()
        .project(rect, now.map(|p| p as f32))
        .0;
    let q = point + vec2(16., -9.);
    s.draw(vec![Event::PointerMoved(point), down(point, true)]);
    s.draw(vec![Event::PointerMoved(q)]);
    s.draw(vec![down(q, false)]);
    ensure!(initial != s.app.snapshot);
    let hits = &s.app.effect.ride_plan.instances;
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].offset, hits[1].offset);
    assert_ne!(hits[1].offset, [0.; 3]);
    let moved = s.app.snapshot.clone();
    for (key, expected) in [(egui::Key::Z, &initial), (egui::Key::Y, &moved)] {
        let mods = egui::Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        for pressed in [true, false] {
            s.modified(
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
        assert_eq!(&s.app.snapshot, expected);
    }
    // The simulation clock advances in real time independently of egui's test clock.
    let space = |s: &mut Session| {
        for pressed in [true, false] {
            s.draw(vec![Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            }]);
        }
    };
    ensure!(!s.app.running);
    let at = s.app.tick;
    space(&mut s);
    ensure!(s.app.running);
    std::thread::sleep(std::time::Duration::from_millis(75));
    s.draw(vec![]);
    ensure!(s.app.tick != at);
    space(&mut s);
    ensure!(!s.app.running && s.app.snapshot == moved);
    s.click("工程");
    s.click("保存副本");
    let saved = fs::read(dir.join("projects/free85-001.mcfx.json"))?;
    ensure!(serde_json::from_slice::<Value>(&saved)? == s.app.doc);
    s.click("独立导出");
    for _ in 0..3000 {
        if s.app.exporting.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
        s.draw(vec![]);
    }
    ensure!(
        s.app.message.starts_with("已导出"),
        "{} {:?}",
        s.app.message,
        s.log
    );
    ensure!(dir.join("packs/fxfree85/pack.mcmeta").is_file());
    ensure!(flow::builtin_bytes("free85").is_err());
    if let Some(dest) = std::env::var_os("MCFX_GUI_CAPTURE") {
        let target = PathBuf::from(dest);
        fs::create_dir_all(&target)?;
        fs::write(target.join("free85.mcfx.json"), &saved)?;
    }
    let ctx = Context::default();
    let mut reopened = Studio::start(&ctx)?;
    reopened.root = dir.clone();
    reopened.workflow(None)?;
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1540., 970.))),
            dropped_files: vec![egui::DroppedFile {
                path: Some(dir.join("projects/free85-001.mcfx.json")),
                ..Default::default()
            }],
            ..Default::default()
        },
        |ctx| reopened.draw(ctx),
    );
    ensure!(reopened.snapshot == s.app.snapshot);
    ensure!(reopened.ride_open() && reopened.ride.page == ride::Page::Clips);
    ensure!(reopened.effect.frame(trigger)?.len() == 36);
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn rain85_home_opens_clip_without_editing_source() -> Result<()> {
    for (name, id) in [
        ("墨境 · 听雨", "rain85"),
        ("一响", "drop85"),
        ("一触多响", "chime85"),
    ] {
        let ctx = Context::default();
        let mut app = Studio::start(&ctx)?;
        app.workflow(None)?;
        let mut r = Session {
            app,
            ctx,
            time: 0.,
            log: vec![],
        };
        r.click(name);
        r.draw(vec![]);
        assert_eq!(r.app.doc["id"], id);
        assert!(r.app.ride_open() && r.app.ride.events);
        assert!(r.app.ride.page == ride::Page::Clips);
        assert_eq!(r.app.tick, pen_preview(id).unwrap());
        assert!(!r.app.dirty());
        assert_eq!(
            r.app.doc,
            serde_json::from_slice::<Value>(flow::builtin_bytes(id)?)?
        );
    }
    Ok(())
}
