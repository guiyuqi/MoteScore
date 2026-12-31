use super::*;
const STUDIES: &[(&str, &str, &[&str])] = &[
    (
        "skiff83",
        "墨境 · 蜓戏",
        &["蜓戏立蒲", "池上浮萍", "赤蜓同轨", "蜻蜓点水"],
    ),
    (
        "dip83",
        "墨境 · 轻点",
        &["轻点立蒲", "赤蜓同轨", "蜻蜓点水"],
    ),
    ("join83", "同飞", &["一笔起线", "同飞"]),
    ("flap83", "振翅", &["一笔起线", "振翅"]),
    ("pond83", "触水", &["一笔起线", "触水"]),
    ("fly83_a", "渡萤 · 原作", &[]),
    ("fly83_b", "渡萤 · 同轨", &["合并航线"]),
    ("fly83_c", "渡萤 · 随波", &["合并航线", "触水随波"]),
];
#[test]
fn gui_only_from_blank_skiff83() -> Result<()> {
    for &(id, title, steps) in STUDIES {
        let mut clicks = vec!["形状", "书写笔"];
        if id.starts_with("fly83_") {
            clicks.extend(["渡萤起枝", "绕灯振翅", "落水成环", "灯萤相映"]);
        }
        clicks.extend_from_slice(steps);
        exercise(id, title, &clicks)?;
    }
    Ok(())
}

#[test]
fn skiff83_home_opens_a_flight_without_editing() -> Result<()> {
    for (label, id) in [
        ("墨境 · 蜓戏", "skiff83"),
        ("轻点", "dip83"),
        ("同飞", "join83"),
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
        r.click(label);
        r.draw(vec![]);
        assert_eq!(r.app.doc["id"], id);
        assert!(r.app.ride_open());
        assert_eq!(r.app.tick, pen_preview(id).unwrap());
        assert!(!r.app.dirty());
        assert_eq!(
            r.app.doc,
            serde_json::from_slice::<Value>(flow::builtin_bytes(id)?)?
        );
    }
    Ok(())
}
