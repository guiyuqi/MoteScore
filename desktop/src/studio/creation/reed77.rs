use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "reed77",
        "墨境 · 风竹",
        &["风竹立竿", "竹节分枝", "落笔成叶", "柔枝迎风"],
    ),
    (
        "sprig77",
        "墨境 · 一枝",
        &["一枝起笔", "落笔成叶", "柔枝迎风"],
    ),
    ("bend77", "定根弯梢", &["一笔起线", "定根弯梢"]),
    ("trio77", "一枝三叶", &["一笔起线", "一枝三叶"]),
    ("drift77", "风过叶落", &["一笔起线", "风过叶落"]),
    ("liu77_a", "风柳 · 原版", &[]),
    ("liu77_b", "风柳 · 柔枝", &["柳丝柔弯"]),
    ("liu77_c", "风柳 · 随枝", &["柳丝柔弯", "金叶随枝"]),
];

#[test]
fn gui_only_from_blank_reed77() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("liu77_") {
            recipe.extend(["风柳起枝", "写垂丝", "点金叶", "风起叶落"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

#[test]
fn reed77_welcome_and_reopen_preserve_editable_strokes() -> Result<()> {
    for (label, id) in [
        ("墨境 · 风竹", "reed77"),
        ("一枝", "sprig77"),
        ("定根弯梢", "bend77"),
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
        r.open_older_example(label);
        r.draw(vec![]);
        assert_eq!(r.app.doc["id"], id);
        assert_eq!(r.app.tick, pen_preview(id).unwrap());
        assert!(r.app.pen_open() && !r.app.dirty());
    }
    for &(id, _, _) in LESSONS {
        let source = flow::builtin_bytes(id)?;
        let r = motion41_session(source)?;
        assert_eq!(r.app.tick, pen_preview(id).unwrap());
        assert_eq!(r.app.doc, serde_json::from_slice::<Value>(source)?);
        assert!(r.app.pen_open() && !r.app.dirty());
        assert!(!r.app.effect.frame(r.app.tick)?.is_empty(), "{id}");
    }
    Ok(())
}
