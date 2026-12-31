use super::*;
const STUDIES: &[(&str, &str, &[&str])] = &[
    (
        "ferry82",
        "墨境 · 渡萤",
        &["渡萤起枝", "绕灯振翅", "落水成环", "灯萤相映"],
    ),
    ("mote82", "墨境 · 一萤", &["一萤起枝", "引一萤", "灯萤相映"]),
    ("glow82", "借光", &["一笔起线", "借光"]),
    ("warm82", "余温", &["一笔起线", "余温"]),
    ("touch82", "点水", &["一笔起线", "点水"]),
    ("den82_a", "枫灯 · 原作", &[]),
    ("den82_b", "枫灯 · 同染", &["满树同染"]),
    ("den82_c", "枫灯 · 映夜", &["灯芯映夜"]),
];
#[test]
fn gui_only_from_blank_ferry82() -> Result<()> {
    for &(id, title, steps) in STUDIES {
        let mut clicks = vec!["形状", "书写笔"];
        if id.starts_with("den82_") {
            clicks.extend(["染秋起枝", "勾勒枫叶", "循枝染秋", "悬灯结穗", "入暮移光"]);
        }
        clicks.extend_from_slice(steps);
        exercise(id, title, &clicks)?;
    }
    Ok(())
}

#[test]
fn ferry82_home_can_open_a_full_work_and_a_first_lesson() -> Result<()> {
    for (label, id) in [
        ("墨境 · 渡萤", "ferry82"),
        ("一萤", "mote82"),
        ("借光", "glow82"),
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
        assert!(r.app.pen.appearance_tracks());
        assert_eq!(r.app.tick, pen_preview(id).unwrap());
        assert!(!r.app.dirty());
        assert_eq!(
            r.app.doc,
            serde_json::from_slice::<Value>(flow::builtin_bytes(id)?)?
        );
    }
    Ok(())
}
