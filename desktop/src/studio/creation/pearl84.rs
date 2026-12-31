use super::*;
const STUDIES: &[(&str, &str, &[&str])] = &[
    (
        "pearl84",
        "墨境 · 跳珠",
        &["跳珠展叶", "叶尖凝珠", "三次入水", "珠沫散金"],
    ),
    (
        "skip84",
        "墨境 · 三涟",
        &["三涟勾叶", "叶尖凝珠", "三次入水"],
    ),
    ("tip84", "尾尖", &["一笔起线", "尾尖"]),
    ("three84", "三触", &["一笔起线", "三触"]),
    ("heft84", "轻重", &["一笔起线", "轻重"]),
    ("win84_a", "蜓戏 · 手排", &["手排三圈"]),
    ("win84_b", "蜓戏 · 连点", &["尾尖连点"]),
    ("win84_c", "蜓戏 · 叠波", &["尾尖连点", "轻重叠波"]),
];
#[test]
fn gui_only_from_blank_pearl84() -> Result<()> {
    for &(id, title, steps) in STUDIES {
        let mut clicks = vec!["形状", "书写笔"];
        if id.starts_with("win84_") {
            clicks.extend(["蜓戏立蒲", "池上浮萍", "赤蜓三落"]);
        }
        clicks.extend_from_slice(steps);
        exercise(id, title, &clicks)?;
    }
    Ok(())
}
#[test]
fn pearl84_home_opens_the_contact_and_preserves_the_source() -> Result<()> {
    for (name, id) in [
        ("墨境 · 跳珠", "pearl84"),
        ("三涟", "skip84"),
        ("尾尖", "tip84"),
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
        assert!(
            r.app.ride.page
                == if id == "tip84" {
                    ride::Page::Socket
                } else {
                    ride::Page::Score
                }
        );
        assert_eq!(r.app.tick, pen_preview(id).unwrap());
        assert!(!r.app.dirty());
        assert_eq!(
            r.app.doc,
            serde_json::from_slice::<Value>(flow::builtin_bytes(id)?)?
        );
    }
    Ok(())
}
