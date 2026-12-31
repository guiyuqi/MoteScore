use super::*;
const STUDIES: &[(&str, &str, &[&str])] = &[
    ("lamp81", "墨境 · 枫灯", &["悬灯结穗", "入暮移光"]),
    ("wick81", "墨境 · 一盏", &["一盏垂灯", "入暮移光"]),
    ("pool81", "灯下", &["灯下"]),
    ("hues81", "冷暖", &["冷暖"]),
    ("gaze81", "移目", &["移目"]),
    ("qiu81_a", "染秋 · 原色", &[]),
    ("qiu81_b", "染秋 · 整枝提亮", &["整枝提亮"]),
    ("qiu81_c", "染秋 · 随枝映光", &["随枝映光"]),
];
#[test]
fn gui_only_from_blank_lamp81() -> Result<()> {
    for &(id, title, steps) in STUDIES {
        let mut clicks = vec!["形状", "书写笔"];
        if matches!(id, "pool81" | "hues81" | "gaze81") {
            clicks.push("一笔起线");
        } else {
            clicks.extend([
                if id == "wick81" {
                    "初红起枝"
                } else {
                    "染秋起枝"
                },
                "勾勒枫叶",
                "循枝染秋",
            ]);
        }
        clicks.extend_from_slice(steps);
        exercise(id, title, &clicks)?;
    }
    Ok(())
}
#[test]
fn lamp81_home_opens_the_light_workspace_without_dirtying_any_source() -> Result<()> {
    for (label, id) in [
        ("墨境 · 枫灯", "lamp81"),
        ("一盏", "wick81"),
        ("灯下", "pool81"),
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
        r.click("光色焦点");
        r.click("光色光区");
        assert!(!r.app.dirty());
        assert_eq!(
            r.app.doc,
            serde_json::from_slice::<Value>(flow::builtin_bytes(id)?)?
        );
    }
    Ok(())
}

#[test]
fn lamp81_f6_compare_grey_and_background_leave_source_unchanged() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("lamp81")?)?;
    let original = r.app.snapshot.clone();
    r.app.jump(147);
    r.app.start_render(&r.ctx);
    r.app.running = false;
    let state = |r: &Session| r.app.render.as_ref().unwrap().grade_state();
    r.click("背景与调色");
    r.click("浅色");
    r.click("灰度");
    assert_eq!(state(&r), (false, 1, Some(mcfx::color::Backdrop::Paper)));
    r.click("弱对比提示");
    r.click("只对照动态光色");
    assert_eq!(state(&r), (true, 2, Some(mcfx::color::Backdrop::Paper)));
    assert_eq!(r.app.tick, 147);
    r.click("差异热图");
    r.draw(vec![]);
    r.click("结束调色对照");
    assert!(!state(&r).0);
    assert_eq!(r.app.snapshot, original);
    Ok(())
}

#[test]
fn lamp81_watch_ui_marks_removes_and_undoes_material_without_resampling() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("lamp81")?)?;
    r.app.jump(134);
    r.app.open_pen();
    r.app.pen.lights(&r.app.doc);
    let prior = r.app.snapshot.clone();
    r.click("光色保护区");
    r.click("保护笔触中段");
    r.draw(vec![]);
    assert_eq!(r.app.effect.light_watches()[0].pin, 134);
    let after = r.app.snapshot.clone();
    let delta = mcfx::effect::Effect::parse(&prior)?.sampling_delta(&r.app.effect)?;
    assert!(delta.identical && delta.output_recolored == 0);
    r.click("移除保护区");
    assert!(r.app.effect.light_watches().is_empty());
    r.app.history(true);
    assert_eq!(r.app.snapshot, after);
    Ok(())
}
