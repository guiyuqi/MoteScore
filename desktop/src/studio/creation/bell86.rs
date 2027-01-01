use super::*;

const STUDIES: &[(&str, &str, &[&str])] = &[
    (
        "bell86",
        "墨境 · 风铃",
        &["风铃悬竹", "悬舌系笺", "金声回荡"],
    ),
    (
        "tone86",
        "墨境 · 一声",
        &["一声勾铃", "悬舌系笺", "金声回荡"],
    ),
    ("drive86", "一参多用", &["一笔起线", "一参多用"]),
    ("tempo86", "轻重缓急", &["一笔起线", "轻重缓急"]),
    ("share86", "同源异形", &["一笔起线", "同源异形"]),
    ("shw86_a", "听雨 · 原作", &[]),
    ("shw86_b", "听雨 · 应势", &["应势赋色"]),
    ("shw86_c", "听雨 · 缓急", &["应势赋色", "缓急分声"]),
];

#[test]
fn gui_only_from_blank_bell86() -> Result<()> {
    for &(id, title, steps) in STUDIES {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("shw86_") {
            recipe.extend(["听雨荷叶", "斜雨入池", "映光溅玉"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

fn shortcut(s: &mut Session, key: egui::Key, command: bool) {
    let modifiers = egui::Modifiers {
        ctrl: command,
        command,
        ..Default::default()
    };
    for pressed in [true, false] {
        s.modified(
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
}
fn verify_pair(app: &Studio, value: f64) -> Result<()> {
    let hits = &app.effect.ride_plan.instances;
    ensure!(hits.len() == 2 && hits[0].key == hits[1].key);
    for h in hits {
        let v = h.motion.values.get("impact").context("缺少力度参数")?;
        ensure!((v - value).abs() < 1e-6, "力度 {v} 期望 {value}");
        ensure!(h.active && !h.clipped);
    }
    ensure!(hits[0].motion.scale == hits[1].motion.scale);
    ensure!((hits[0].motion.scale - (0.5 + value * 0.5)).abs() < 1e-6);
    Ok(())
}

// No ribbon study, example source or imported clip. The two curves, driver,
// per-impact override and round trip all originate in public Studio gestures.
#[test]
fn gui_only_from_blank_free_bell86() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    let dir = test_directory("free86")?;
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
    s.type_text("作品 ID", "free86");
    s.type_text("作品名称", "双璧");
    for title in ["命名", "运动", "共享轨迹", "新轨迹"] {
        s.click(title);
    }
    for (index, dx, dy) in [(0, 12., -72.), (1, 5., 65.)] {
        s.draw(vec![]);
        let before = s.app.snapshot.clone();
        let rect = s.app.editor.rect.context("请打开运动视口")?;
        let world = serde_json::from_value(s.app.doc["rides"][0]["keys"][index]["value"].clone())?;
        let p = s.app.physics_camera().project(rect, world).0;
        let q = p + vec2(dx, dy);
        ensure!(rect.contains(p) && rect.contains(q));
        s.draw(vec![Event::PointerMoved(p)]);
        s.draw(vec![down(p, true)]);
        s.draw(vec![Event::PointerMoved(q)]);
        s.draw(vec![down(q, false)]);
        ensure!(before != s.app.snapshot, "轨迹端点 {index} 未移动");
    }
    for title in [
        "事件",
        "片段",
        "环形层",
        "图层",
        "球面层",
        "参数",
        "新建力度",
    ] {
        s.click(title);
    }
    s.draw(vec![]);
    verify_pair(&s.app, 1.)?;
    let source = s.app.snapshot.clone();
    let t = s.app.effect.ride_plan.instances[0].contact.tick;
    let old = s
        .app
        .effect
        .frame(t + 9)?
        .into_iter()
        .map(|p| p.position)
        .collect::<Vec<_>>();
    ensure!(old.len() == 36);
    s.click("本次加重");
    s.draw(vec![]);
    verify_pair(&s.app, 1.2)?;
    let revised = s.app.snapshot.clone();
    let now = s
        .app
        .effect
        .frame(t + 9)?
        .into_iter()
        .map(|p| p.position)
        .collect::<Vec<_>>();
    ensure!(old != now && now.len() == old.len());
    s.click("恢复联动");
    s.draw(vec![]);
    verify_pair(&s.app, 1.)?;
    s.click("本次加重");
    s.draw(vec![]);
    ensure!(s.app.snapshot == revised);
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == source);
    verify_pair(&s.app, 1.)?;
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == revised);
    verify_pair(&s.app, 1.2)?;
    let tick = s.app.tick;
    shortcut(&mut s, egui::Key::Space, false);
    ensure!(s.app.running);
    std::thread::sleep(std::time::Duration::from_millis(75));
    s.draw(vec![]);
    ensure!(s.app.tick != tick);
    shortcut(&mut s, egui::Key::Space, false);
    ensure!(!s.app.running && s.app.snapshot == revised);
    for title in ["工程", "保存副本", "独立导出"] {
        s.click(title);
    }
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
    ensure!(dir.join("packs/fxfree86/pack.mcmeta").is_file());
    ensure!(flow::builtin_bytes("free86").is_err());
    let saved = dir.join("projects/free86-001.mcfx.json");
    let ctx = Context::default();
    let mut reopened = Studio::start(&ctx)?;
    reopened.root = dir.clone();
    reopened.workflow(None)?;
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1540., 970.))),
            dropped_files: vec![egui::DroppedFile {
                path: Some(saved.clone()),
                ..Default::default()
            }],
            ..Default::default()
        },
        |ctx| reopened.draw(ctx),
    );
    ensure!(reopened.snapshot == revised && reopened.ride_open() && !reopened.dirty());
    verify_pair(&reopened, 1.2)?;
    ensure!(
        reopened
            .effect
            .frame(t + 9)?
            .iter()
            .map(|p| p.position)
            .eq(now)
    );
    if let Some(out) = std::env::var_os("MCFX_GUI_CAPTURE") {
        let target = PathBuf::from(out);
        fs::create_dir_all(&target)?;
        fs::copy(saved, target.join("free86.mcfx.json"))?;
        fs::write(target.join("free86.txt"), s.log.join(" → "))?;
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn bell86_home_opens_clip_without_editing_source() -> Result<()> {
    for (name, id) in [
        ("墨境 · 风铃", "bell86"),
        ("一声", "tone86"),
        ("一参多用", "drive86"),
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

// In the compact ribbon, an older start step is only available from
// the overflow menu. Repeat the same controls a laptop user can reach.
#[test]
fn bell86_rain_controls_on_compact_ribbon() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("creation.viewport"), vec2(1240., 800.)));
    let mut s = Session {
        app,
        ctx,
        time: 0.,
        log: vec![],
    };
    s.click("空白造型");
    s.draw(vec![]);
    s.type_text("作品 ID", "shw86_c");
    s.type_text("作品名称", "听雨 · 缓急");
    for label in [
        "命名",
        "形状",
        "书写笔",
        "听雨荷叶",
        "斜雨入池",
        "映光溅玉",
        "应势赋色",
        "缓急分声",
    ] {
        s.click(label);
    }
    ensure!(
        s.log
            .iter()
            .any(|label| matches!(label.as_str(), "更多作品" | "选择作品")),
        "{:?}",
        s.log
    );
    ensure!(
        s.app.doc == serde_json::from_slice::<Value>(flow::builtin_bytes("shw86_c")?)?,
        "{} / {:?}",
        s.app.message,
        s.log
    );
    Ok(())
}
