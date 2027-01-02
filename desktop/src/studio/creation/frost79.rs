use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "frost79",
        "墨境 · 霜菊",
        &["霜菊立茎", "依次舒瓣", "凝霜点光"],
    ),
    (
        "petal79",
        "墨境 · 一瓣",
        &["一瓣起笔", "依次舒瓣", "凝霜点光"],
    ),
    ("pin79", "锁点调锋", &["一笔起线", "锁点调锋"]),
    ("touch79", "淡墨点霜", &["一笔起线", "淡墨点霜"]),
    ("tint79", "渐变收锋", &["一笔起线", "渐变收锋"]),
    ("lu79_a", "芦雪 · 原版", &[]),
    ("lu79_b", "芦雪 · 细毫重采", &["细毫重采"]),
    ("lu79_c", "芦雪 · 锁点精修", &["锁点精修"]),
];
#[test]
fn gui_only_from_blank_frost79() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("lu79_") {
            recipe.extend(["芦雪立苇", "扫叶点穗", "西风飞絮"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

#[test]
fn frost79_welcome_reopens_the_appearance_page() -> Result<()> {
    for (label, id) in [
        ("墨境 · 霜菊", "frost79"),
        ("一瓣", "petal79"),
        ("锁点调锋", "pin79"),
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
        r.open_older_example(label);
        r.draw(vec![]);
        assert_eq!(r.app.doc["id"], id);
        assert!(r.app.pen.appearance_tracks());
        assert_eq!(r.app.tick, pen_preview(id).unwrap());
        assert!(!r.app.dirty());
    }
    Ok(())
}
