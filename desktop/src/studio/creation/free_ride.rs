//! Blank-canvas gestures shared by the free event and modulation studies.
use super::*;

pub(super) fn shortcut(s: &mut Session, key: egui::Key, command: bool) {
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

pub(super) fn draw_pair(id: &str, label: &str, offsets: [[f32; 2]; 2]) -> Result<Session> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    let dir = test_directory(id)?;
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
    s.type_text("作品 ID", id);
    s.type_text("作品名称", label);
    for title in ["命名", "运动", "共享轨迹", "新轨迹"] {
        s.click(title);
    }

    for (index, [dx, dy]) in offsets.into_iter().enumerate() {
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

    for title in ["事件", "片段", "环形层", "图层", "球面层"] {
        s.click(title);
    }
    s.draw(vec![]);
    Ok(s)
}

pub(super) fn save_and_reopen(mut s: Session, id: &str) -> Result<Studio> {
    let revised = s.app.snapshot.clone();
    let dir = s.app.root.clone();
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

    ensure!(dir.join(format!("packs/fx{id}/pack.mcmeta")).is_file());
    ensure!(flow::builtin_bytes(id).is_err());
    let saved = dir.join(format!("projects/{id}-001.mcfx.json"));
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
    if let Some(out) = std::env::var_os("MCFX_GUI_CAPTURE") {
        let target = PathBuf::from(out);
        fs::create_dir_all(&target)?;

        fs::copy(saved, target.join(format!("{id}.mcfx.json")))?;
        fs::write(target.join(format!("{id}.txt")), s.log.join(" → "))?;
    }
    fs::remove_dir_all(dir)?;
    Ok(reopened)
}
