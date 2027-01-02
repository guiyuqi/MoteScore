use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "bloom89",
        "墨境 · 花潮",
        &["花潮新芽", "五瓣合蕾", "风托花瓣", "三花逐浪"],
    ),
    (
        "bud89",
        "墨境 · 初蕾",
        &["初蕾新芽", "五瓣合蕾", "一瓣落英"],
    ),
    ("light89", "逐灯", &["一笔起线", "逐灯"]),
    ("open89", "花开", &["一笔起线", "花开"]),
    ("wave89", "风浪", &["一笔起线", "风浪"]),
    ("pf89_a", "蒲风 · 原作", &[]),
    ("pf89_b", "蒲风 · 次第", &["三株次第"]),
    ("pf89_c", "蒲风 · 随风", &["按风起演"]),
];

#[test]
fn gui_only_from_blank_bloom89() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("pf89_") {
            recipe.extend(["蒲风立茎", "绒球结籽", "三株迎风"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

#[test]
fn bloom89_home_and_compact_menu_recall_the_expected_frame() -> Result<()> {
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
        match id {
            "bloom89" | "bud89" | "light89" => {}
            _ => {
                s.ctx.data_mut(|d| {
                    d.insert_temp(egui::Id::new("creation.viewport"), vec2(1190., 750.))
                });
                s.open_older_example("更多习作…");
                s.click(if id.starts_with("pf89_") {
                    "蒲风对照"
                } else {
                    "群体动画"
                });
            }
        }
        s.click(if id == "bud89" { "初蕾" } else { title });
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

// A hand drawn wing. Only ordinary editor tools are available after creating
// the session. The third copy must remain visible to the last emitted tick.
#[test]
fn gui_only_from_blank_free_bloom89() -> Result<()> {
    use super::free_ride::{save_and_reopen, shortcut};
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.root = test_directory("free89")?;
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
    s.type_text("作品 ID", "free89");
    s.type_text("作品名称", "雁行");
    for name in ["命名", "形状", "书写笔", "笔触面XY"] {
        s.click(name);
    }
    s.draw(vec![]);
    let center = s.app.editor.rect.context("未打开视口")?.center();
    let stroke = [
        vec2(-160., -12.),
        vec2(-141., -29.),
        vec2(-119., -27.),
        vec2(-105., -8.),
        vec2(-92., -27.),
        vec2(-74., -29.),
        vec2(-54., -12.),
    ]
    .map(|d| center + d);
    s.draw(vec![Event::PointerMoved(stroke[0])]);
    s.draw(vec![down(stroke[0], true)]);
    for p in &stroke[1..] {
        s.draw(vec![Event::PointerMoved(*p)]);
    }
    s.draw(vec![down(*stroke.last().unwrap(), false)]);
    s.draw(vec![]);
    s.log.push("手绘七点雁翼".into());
    ensure!(
        s.app.doc["emitters"][0]["source"]["kind"] == "ink_stroke",
        "{}",
        s.app.message
    );
    let doc = s.app.doc["emitters"].clone();
    let duration = s.app.doc["timeline"]["duration_ticks"].as_u64().unwrap();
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
    let frame = |app: &Studio, t| -> Result<Vec<_>> {
        Ok(app
            .effect
            .frame(t)?
            .into_iter()
            .map(|p| (p.position, p.dust.color))
            .collect())
    };
    let simultaneous = frame(&s.app, 3)?;
    let before = s.app.snapshot.clone();
    ensure!(!simultaneous.is_empty());
    s.click("依次起演");
    s.draw(vec![]);
    ensure!(s.app.doc["emitters"] == doc, "起演不应改写源笔触");
    let length = s.app.doc["timeline"]["duration_ticks"].as_u64().unwrap();
    ensure!(length >= duration + 12, "{}  {length}", s.app.message);
    let copies = &s.app.doc["components"][0]["instances"];
    ensure!(copies[0]["timing"]["start"] == 6 && copies[1]["timing"]["start"] == 12);
    ensure!(frame(&s.app, 3)?.len() * 3 == simultaneous.len());
    for (t, expected) in [(3, 1), (9, 2), (15, 3)] {
        let active = s
            .app
            .effect
            .frame(t)?
            .iter()
            .map(|site| site.emitter)
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        ensure!(active == expected, "第 {t} 刻出现了 {active} 只雁");
    }
    let end = duration as u32 + 11;
    let tail = frame(&s.app, end)?;
    ensure!(!tail.is_empty());
    let after = s.app.snapshot.clone();
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == before && frame(&s.app, 3)? == simultaneous);
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == after && frame(&s.app, end)? == tail);
    s.log.push("Ctrl+Z → Ctrl+Y → 空格播放 → 空格暂停".into());
    let restored = save_and_reopen(s, "free89")?;
    ensure!(frame(&restored, end)? == tail);
    Ok(())
}

#[test]
fn bloom89_drag_middle_start_cancel_undo_and_pin() -> Result<()> {
    use super::free_ride::shortcut;

    let ctx = Context::default();
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("creation.viewport"), vec2(1580., 1160.)));
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut s = Session {
        app,
        ctx,
        time: 0.,
        log: vec![],
    };
    s.click("逐灯");
    s.draw(vec![]);
    if !s.app.ride_open() {
        s.click("运动");
        s.click("共享轨迹");
    }
    s.click("组件");
    s.draw(vec![]);
    ensure!(s.app.doc["id"] == "light89" && !s.app.dirty());
    let drag = |s: &mut Session, cancel: bool| -> Result<()> {
        let lane = s
            .ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "组件时间条"))))
            .context("组件时间轴不可见")?;
        ensure!(lane.height() >= 93.);
        let row = ((lane.height() - 21.) / 3.).clamp(13., 34.);
        let p = Pos2::new(lane.center().x, lane.top() + 21. + 1.5 * row);
        let q = p + vec2(24., 0.);
        let before = s.app.snapshot.clone();
        s.draw(vec![Event::PointerMoved(p)]);
        s.draw(vec![down(p, true)]);
        s.draw(vec![Event::PointerMoved(q)]);
        ensure!(s.app.snapshot == before);
        if cancel {
            shortcut(s, egui::Key::Escape, false);
        }
        s.draw(vec![down(q, false)]);
        s.draw(vec![]);
        Ok(())
    };
    let old = s.app.snapshot.clone();
    let mut expected = s.app.doc.clone();
    drag(&mut s, true)?;
    ensure!(s.app.snapshot == old && !s.app.dirty());
    drag(&mut s, false)?;
    let revised = s.app.snapshot.clone();
    let start = s.app.doc["components"][0]["instances"][0]["timing"]["start"]
        .as_u64()
        .context("缺少中灯起点")?;
    ensure!(start > 36, "{} {}", start, s.app.message);
    expected["components"][0]["instances"][0]["timing"]["start"] = start.into();
    assert_eq!(s.app.doc, expected);
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == old);
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == revised);
    s.click("锁定组件");
    s.draw(vec![]);
    let locked = s.app.snapshot.clone();
    ensure!(s.app.doc["components"][0]["instances"][0]["locked"] == true);
    drag(&mut s, false)?;
    ensure!(s.app.snapshot == locked);
    s.click("依次起演");
    s.draw(vec![]);
    let copies = &s.app.doc["components"][0]["instances"];
    ensure!(copies[0]["timing"]["start"] == start && copies[1]["timing"]["start"] == 12);
    Ok(())
}
