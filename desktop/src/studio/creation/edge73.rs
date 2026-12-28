//! Replay only GUI input through the normal blank project and pack exporter.
use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "hui73",
        "墨境 · 回锋",
        &["回锋起笔", "分墨成带", "折锋点金"],
    ),
    (
        "hua73",
        "墨境 · 一划",
        &["一划起笔", "提按飞白", "折锋回旋"],
    ),
    ("thin73", "疏而不断", &["一笔起线", "疏而不断"]),
    ("tip73", "急转留锋", &["一笔起线", "急转留锋"]),
    ("loan73", "借墨还形", &["一笔起线", "借墨还形"]),
    ("edge_a", "点睛 · 随势基线", &[]),
    ("edge_b", "点睛 · 四点保底", &["四点保底"]),
    ("edge_c", "点睛 · 衡锋", &["鱼尾衡锋"]),
];

#[test]
fn gui_only_from_blank_edge73() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec![];
        if id.starts_with("edge_") {
            recipe.push("骨架");
            recipe.extend_from_slice(BRUSH_STEPS[0].2);
        }
        recipe.extend(["形状", "书写笔"]);
        if id.starts_with("edge_") {
            recipe.extend_from_slice(PEN_LESSONS[4].2);
            recipe.extend(["运动补偿", "鱼尾随势"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

#[test]
fn edge73_welcome_shortcuts_open_editable_strokes_at_the_lesson_tick() -> Result<()> {
    for (label, id, tick) in [
        ("墨境 · 回锋", "hui73", 232),
        ("一划", "hua73", 232),
        ("疏而不断", "thin73", 96),
    ] {
        let ctx = Context::default();
        let mut app = Studio::start(&ctx)?;
        app.workflow(None)?;
        let mut r = Session {
            ctx,
            app,
            time: 0.,
            log: vec![],
        };
        r.click(label);
        r.draw(vec![]);
        assert_eq!(r.app.doc["id"], id);
        assert_eq!(r.app.tick, tick);
        assert!(r.app.pen_open() && !r.app.dirty());
        assert!(
            !r.app.effect.frame(tick)?.is_empty(),
            "{label} 的开场刻空白"
        );
    }
    Ok(())
}

#[test]
fn edge73_fish_branches_only_edit_the_named_tail_setting() -> Result<()> {
    let previous: Value = serde_json::from_slice(flow::builtin_bytes("swift_c")?)?;
    for &(id, title, _) in &LESSONS[5..] {
        let mut expected = previous.clone();
        expected["id"] = json!(id);
        expected["label"] = json!(title);
        for i in 4..=5 {
            let layer = &mut expected["emitters"][i];
            assert!(matches!(
                layer["id"].as_str(),
                Some("tail_high" | "tail_low")
            ));
            match id {
                "edge_a" => (),
                "edge_b" => layer["cadence"]["minimum"] = json!(4),
                "edge_c" => layer["cadence"]["mode"] = json!("contour"),
                _ => unreachable!(),
            }
        }
        assert!(
            serde_json::to_vec_pretty(&expected)? == flow::builtin_bytes(id)?,
            "{id} 改动了鱼尾参数以外的内容"
        );
    }
    Ok(())
}
