use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "wing92",
        "墨境 · 燕阵",
        &["燕阵剪翼", "五燕错拍", "双路合阵"],
    ),
    (
        "split92",
        "墨境 · 分飞",
        &["分飞剪翼", "两翼并飞", "左右分飞"],
    ),
    ("arc92", "列弧", &["一笔起线", "列弧"]),
    ("fork92", "分流", &["一笔起线", "分流"]),
    ("join92", "合阵", &["一笔起线", "合阵"]),
    ("sy92_a", "双燕 · 原作", &[]),
    ("sy92_b", "双燕 · 分路", &["双燕分路"]),
    ("sy92_c", "双燕 · 相随", &["双燕相随"]),
];

#[test]
fn gui_only_from_blank_wing92() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("sy92_") {
            recipe.extend(["双燕弯翼", "剪尾朱喉", "掠水振翅", "燕影追逐", "燕影相随"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

#[test]
fn wing92_home_and_compact_menu_recall_the_expected_frame() -> Result<()> {
    home(LESSONS, "分飞", "群体分合与转场", "双燕对照")
}

pub(super) fn home(
    lessons: &[(&str, &str, &[&str])],
    short: &str,
    gallery: &str,
    comparison: &str,
) -> Result<()> {
    for (idx, &(id, title, _)) in lessons.iter().enumerate() {
        let ctx = Context::default();
        let mut app = Studio::start(&ctx)?;
        app.workflow(None)?;
        let mut s = Session {
            app,
            ctx,
            time: 0.,
            log: vec![],
        };
        if idx >= 3 {
            s.ctx
                .data_mut(|d| d.insert_temp(egui::Id::new("creation.viewport"), vec2(1190., 750.)));
            s.open_older_example("更多习作…");
            s.click(if idx >= 5 { comparison } else { gallery });
        }
        s.click(if idx == 1 { short } else { title });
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

// Start with a hand-drawn wing. Verify a real frame before and after a
// guide edit, not just the state of the formation panel.
#[test]
fn gui_only_from_blank_free_wing92() -> Result<()> {
    use super::free_ride::{save_and_reopen, shortcut};
    let (mut s, ink, copies) = draw_triplet("free92", "三羽")?;
    let before = s.app.snapshot.clone();
    let clips = &s.app.doc["components"][0]["formation"]["clips"];
    let doc = clips[3].clone();
    ensure!(
        doc["members"].as_array().is_some_and(|v| v.len() == 3),
        "{}",
        s.app.message
    );
    let start = doc["start"].as_u64().unwrap() as u32;
    let end = doc["end"].as_u64().unwrap() as u32;
    ensure!(s.app.tick == end);
    let prior = (start..=end)
        .map(|t| {
            Ok(s.app
                .effect
                .frame(t)?
                .into_iter()
                .map(|p| p.position)
                .collect::<Vec<_>>())
        })
        .collect::<Result<Vec<_>>>()?;
    s.click("队形引导线");
    s.draw(vec![]);
    let revised = s.app.snapshot.clone();
    ensure!(before != revised, "{}", s.app.message);
    let edited = &s.app.doc["components"][0]["formation"]["clips"][3];
    ensure!(edited["keys"][1]["form"] == "guide");
    assert_eq!(s.app.doc["emitters"], ink);
    assert_eq!(s.app.doc["components"][0]["instances"], copies);
    let mut changed = None;
    for (t, old) in (start..=end).zip(prior) {
        let current = s.app.effect.frame(t)?;
        assert_eq!(old.len(), current.len());
        if old.into_iter().ne(current.iter().map(|p| p.position)) {
            changed = Some((t, serde_json::to_vec(&current)?));
        }
    }
    let (tick, visible) = changed.context("引导线未改变任何可见帧")?;
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == before);
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == revised);
    s.log.push("Ctrl+Z → Ctrl+Y → 空格播放 → 空格暂停".into());
    let reopened = save_and_reopen(s, "free92")?;
    assert_eq!(serde_json::to_vec(&reopened.effect.frame(tick)?)?, visible);
    Ok(())
}

pub(super) fn draw_triplet(id: &str, label: &str) -> Result<(Session, Value, Value)> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.root = test_directory(id)?;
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
    for title in ["命名", "形状", "书写笔", "笔触面XY"] {
        s.click(title);
    }
    s.draw(vec![]);
    let center = s.app.editor.rect.context("找不到画布")?.center();
    let wing = [
        vec2(-95., 22.),
        vec2(-76., 1.),
        vec2(-58., -6.),
        vec2(-42., 6.),
        vec2(-25., -7.),
        vec2(-9., -1.),
        vec2(10., 21.),
    ]
    .map(|p| center + p);
    s.draw(vec![Event::PointerMoved(wing[0])]);
    s.draw(vec![down(wing[0], true)]);
    for &p in &wing[1..] {
        s.draw(vec![Event::PointerMoved(p)]);
    }
    s.draw(vec![down(wing[6], false)]);
    s.draw(vec![]);
    ensure!(
        s.app.doc["emitters"][0]["source"]["kind"] == "ink_stroke",
        "{}",
        s.app.message
    );
    s.log.push("手绘七点折翼".into());
    let ink = s.app.doc["emitters"].clone();
    for name in [
        "运动",
        "共享轨迹",
        "组件",
        "从本层创建",
        "关联复制",
        "单独染色",
        "关联复制",
        "分合与转场",
    ] {
        s.click(name);
    }
    s.draw(vec![]);
    let copies = s.app.doc["components"][0]["instances"].clone();
    ensure!(copies.as_array().is_some_and(|v| v.len() == 2));
    s.click("新建片段");
    // Split the tinted wing off at the midpoint. Select both groups
    // before merging them again halfway through their parallel flight.
    let tint = copies[0]["id"].as_str().unwrap();
    for name in [
        "段中",
        "分组",
        &format!("分组选取 {tint}"),
        "此处分队",
        "段中",
        "分组",
        "全选",
        "此处合队",
        "末帧",
    ] {
        s.click(name);
    }
    s.draw(vec![]);
    let clips = &s.app.doc["components"][0]["formation"]["clips"];
    ensure!(
        clips.as_array().is_some_and(|c| c.len() == 4),
        "{}",
        s.app.message
    );
    ensure!(clips[1]["members"].as_array().is_some_and(|m| m.len() == 2));
    ensure!(clips[2]["members"][0] == tint);
    Ok((s, ink, copies))
}
