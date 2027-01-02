use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "flock90",
        "墨境 · 归雁",
        &["归雁双翼", "雁颈点朱", "展翅滑翔", "雁阵归途"],
    ),
    (
        "solo90",
        "墨境 · 孤鸿",
        &["孤鸿双翼", "雁颈点朱", "展翅滑翔", "独过汀洲"],
    ),
    ("boat90", "行舟", &["一笔起线", "行舟"]),
    ("line90", "列阵", &["一笔起线", "列阵"]),
    ("gust90", "风过", &["一笔起线", "风过"]),
    ("hc90_a", "花潮 · 原作", &[]),
    ("hc90_b", "花潮 · 联动", &["联动花期"]),
    ("hc90_c", "花潮 · 迎风", &["联动花期", "迎风轻摆"]),
];

#[test]
fn gui_only_from_blank_flock90() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("hc90_") {
            recipe.extend(["花潮新芽", "五瓣合蕾", "风托花瓣", "三花逐浪"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

#[test]
fn flock90_home_and_compact_menu_recall_saved_motion() -> Result<()> {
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
        if !matches!(id, "flock90" | "solo90" | "boat90") {
            s.ctx
                .data_mut(|d| d.insert_temp(egui::Id::new("creation.viewport"), vec2(1190., 750.)));
            s.open_older_example("更多习作…");
            s.click(if id.starts_with("hc90_") {
                "花潮对照"
            } else {
                "群体飞行与阵列"
            });
        }
        s.click(if id == "solo90" { "孤鸿" } else { title });
        s.draw(vec![]);
        assert_eq!(s.app.doc["id"], id);
        assert_eq!(s.app.tick, pen_preview(id).unwrap());
        assert!(s.app.ride_open() && !s.app.dirty());
        assert!(
            !s.app.effect.frame(s.app.tick)?.is_empty(),
            "{id} 首帧不可见"
        );
        assert_eq!(
            s.app.doc,
            serde_json::from_slice::<Value>(flow::builtin_bytes(id)?)?
        );
    }
    Ok(())
}

// Draw a curved leaf by hand. No guided steps or sample content, including
// the component, copies, motion path and undo / redo round trip.
#[test]
fn gui_only_from_blank_free_flock90() -> Result<()> {
    use super::free_ride::{save_and_reopen, shortcut};
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.root = test_directory("free90")?;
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
    s.type_text("作品 ID", "free90");
    s.type_text("作品名称", "流叶");
    for name in ["命名", "形状", "书写笔", "笔触面XY"] {
        s.click(name);
    }
    s.draw(vec![]);
    let center = s.app.editor.rect.context("缺少画布")?.center();
    let leaf = [
        vec2(-139., 34.),
        vec2(-116., -6.),
        vec2(-79., -22.),
        vec2(-31., -29.),
        vec2(-59., 4.),
        vec2(-92., 24.),
        vec2(-139., 34.),
    ]
    .map(|p| center + p);
    s.draw(vec![Event::PointerMoved(leaf[0])]);
    s.draw(vec![down(leaf[0], true)]);
    for &p in &leaf[1..] {
        s.draw(vec![Event::PointerMoved(p)]);
    }
    s.draw(vec![down(leaf[6], false)]);
    s.draw(vec![]);
    s.log.push("手绘七点叶片".into());
    ensure!(
        s.app.doc["emitters"][0]["source"]["kind"] == "ink_stroke",
        "{}",
        s.app.message
    );
    let brush = s.app.doc["emitters"].clone();
    for name in [
        "运动",
        "共享轨迹",
        "组件",
        "从本层创建",
        "关联复制",
        "单独染色",
        "关联复制",
    ] {
        s.click(name);
    }
    s.draw(vec![]);
    ensure!(
        s.app.doc["components"][0]["instances"]
            .as_array()
            .is_some_and(|v| v.len() == 2)
    );
    let mid = (s.app.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1) / 2;
    let points = |app: &Studio, tick| -> Result<Vec<_>> {
        Ok(app
            .effect
            .frame(tick)?
            .into_iter()
            .map(|p| (p.position, p.dust.color))
            .collect())
    };
    let original = s.app.snapshot.clone();
    let still = points(&s.app, mid)?;
    ensure!(!still.is_empty());
    s.click("沿线飞行");
    s.draw(vec![]);
    let after = s.app.snapshot.clone();
    ensure!(s.app.doc["emitters"] == brush);
    ensure!(
        s.app.doc["components"][0]["motion"]["keys"][1]["tick"] == mid,
        "{}",
        s.app.message
    );
    let moving = points(&s.app, mid)?;
    ensure!(still.len() == moving.len() && still != moving);
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == original && points(&s.app, mid)? == still);
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == after && points(&s.app, mid)? == moving);
    s.log.push("Ctrl+Z → Ctrl+Y".into());
    let c = mcfx::effect::component::definitions(&s.app.doc)?.remove(0);
    let offset = c.motion.context("没有航线")?.keys[1].offset;
    let at = std::array::from_fn(|i| (c.pivot[i] + offset[i]) as f32);
    let rect = s.app.editor.rect.context("没有组件视口")?;
    let p = s.app.physics_camera().project(rect, at).0;
    let q = p + vec2(35., -17.);
    ensure!(rect.contains(p) && rect.contains(q));
    for cancel in [true, false] {
        s.draw(vec![Event::PointerMoved(p)]);
        s.draw(vec![down(p, true)]);
        s.draw(vec![Event::PointerMoved(q)]);
        ensure!(s.app.snapshot == after);
        if cancel {
            shortcut(&mut s, egui::Key::Escape, false);
        }
        s.draw(vec![down(q, false)]);
        s.draw(vec![]);
        if cancel {
            ensure!(s.app.snapshot == after);
        }
    }
    let steered = points(&s.app, mid)?;
    ensure!(
        steered != moving && s.app.doc["emitters"] == brush,
        "{}",
        s.app.message
    );
    let actual = mcfx::effect::component::definitions(&s.app.doc)?.remove(0);
    ensure!(actual.motion.context("缺少飞行片段")?.keys[1].offset != offset);
    s.log
        .push("拖动中间航点 → Esc → 再次拖动中间航点 → 空格播放 → 空格暂停".into());
    let reopened = save_and_reopen(s, "free90")?;
    ensure!(points(&reopened, mid)? == steered);
    Ok(())
}
