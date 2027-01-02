use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "swal91",
        "墨境 · 双燕",
        &["双燕弯翼", "剪尾朱喉", "掠水振翅", "燕影追逐", "燕影相随"],
    ),
    (
        "pass91",
        "墨境 · 擦肩",
        &["擦肩弯翼", "剪尾朱喉", "掠水振翅", "两燕相向", "隔空擦肩"],
    ),
    ("yield91", "让行", &["一笔起线", "让行"]),
    ("ring91", "环绕", &["一笔起线", "环绕"]),
    ("meet91", "交会", &["一笔起线", "交会"]),
    ("gy91_a", "归雁 · 原作", &[]),
    ("gy91_b", "归雁 · 错羽", &["三雁错羽"]),
    ("gy91_c", "归雁 · 远航", &["三雁远航"]),
];

#[test]
fn gui_only_from_blank_swallow91() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("gy91_") {
            recipe.extend(["归雁双翼", "雁颈点朱", "展翅滑翔", "雁阵归途"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

#[test]
fn swallow91_home_and_compact_menu_recall_the_expected_frame() -> Result<()> {
    for &(id, title, _) in LESSONS {
        let ctx = Context::default();
        let mut app = Studio::start(&ctx)?;
        app.workflow(None)?;
        let mut s = Session {
            app,
            ctx,
            time: 0.,
            log: vec![],
        };
        if !matches!(id, "swal91" | "pass91" | "yield91") {
            s.ctx
                .data_mut(|d| d.insert_temp(egui::Id::new("creation.viewport"), vec2(1190., 750.)));
            s.open_older_example("更多习作…");
            s.click(if id.starts_with("gy91_") {
                "归雁对照"
            } else {
                "交会与避让"
            });
        }
        s.click(if id == "pass91" { "擦肩" } else { title });
        s.draw(vec![]);
        assert_eq!(s.app.doc["id"], id);
        assert_eq!(s.app.tick, pen_preview(id).unwrap());
        assert!(s.app.ride_open() && !s.app.dirty());
        assert!(
            !s.app.effect.frame(s.app.tick)?.is_empty(),
            "{id} 预览时刻不可见"
        );
        assert_eq!(
            s.app.doc,
            serde_json::from_slice::<Value>(flow::builtin_bytes(id)?)?
        );
    }
    Ok(())
}

// Draw an ordinary brush stroke. Apply an orbit without any example files
// or recipes, inspect the preview, undo, redo and export the result.
#[test]
fn gui_only_from_blank_free_swallow91() -> Result<()> {
    use super::free_ride::{save_and_reopen, shortcut};
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.root = test_directory("free91")?;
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
    s.type_text("作品 ID", "free91");
    s.type_text("作品名称", "回旋");
    for title in ["命名", "形状", "书写笔", "笔触面XY"] {
        s.click(title);
    }
    s.draw(vec![]);
    let center = s.app.editor.rect.context("找不到画布")?.center();
    let stroke = [
        vec2(-34., 26.),
        vec2(-51., 18.),
        vec2(-57., -3.),
        vec2(-47., -18.),
        vec2(-27., -20.),
        vec2(-18., -8.),
        vec2(-26., 2.),
    ]
    .map(|p| center + p);
    s.draw(vec![Event::PointerMoved(stroke[0])]);
    s.draw(vec![down(stroke[0], true)]);
    for &p in &stroke[1..] {
        s.draw(vec![Event::PointerMoved(p)]);
    }
    s.draw(vec![down(stroke[6], false)]);
    s.draw(vec![]);
    ensure!(
        s.app.doc["emitters"][0]["source"]["kind"] == "ink_stroke",
        "{}",
        s.app.message
    );
    s.log.push("手绘七点回旋线".into());
    let ink = s.app.doc["emitters"].clone();
    for title in [
        "运动",
        "共享轨迹",
        "组件",
        "从本层创建",
        "关联复制",
        "单独染色",
        "交会与避让",
    ] {
        s.click(title);
    }
    s.draw(vec![]);
    let manual = s.app.snapshot.clone();
    let manual_keys = s.app.doc["components"][0]["instances"].clone();
    s.click("添加环绕");
    s.click("试算避让");
    let apply = egui::Id::new(("assembly", "采用修正"));
    for _ in 0..750 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        s.draw(vec![]);
        if s.ctx.data(|d| d.get_temp::<Rect>(apply).is_some()) {
            break;
        }
    }
    ensure!(s.app.snapshot == manual);
    let preview = s.app.encounter_effect().context("未显示试算结果")?;
    let duration = s.app.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
    let mut difference = None;
    for t in 0..duration {
        let next = preview.frame(t)?;
        if next != s.app.effect.frame(t)? {
            difference = Some((t, serde_json::to_vec(&next)?));
            break;
        }
    }
    let (changed, visible) = difference.context("试算没有改变任何一帧")?;
    s.click("采用修正");
    s.draw(vec![]);
    let revised = s.app.snapshot.clone();
    ensure!(revised != manual && visible == serde_json::to_vec(&s.app.effect.frame(changed)?)?);
    ensure!(s.app.doc["components"][0]["encounter"]["settings"]["rules"][0]["kind"] == "orbit");
    assert_eq!(s.app.doc["components"][0]["instances"], manual_keys);
    assert_eq!(s.app.doc["emitters"], ink);
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == manual);
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == revised);
    s.log.push("Ctrl+Z → Ctrl+Y → 空格播放 → 空格暂停".into());
    let reopened = save_and_reopen(s, "free91")?;
    assert_eq!(
        serde_json::to_vec(&reopened.effect.frame(changed)?)?,
        visible
    );
    Ok(())
}
