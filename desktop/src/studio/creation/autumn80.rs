use super::*;
const STUDIES: &[(&str, &str, &[&str])] = &[
    (
        "maple80",
        "墨境 · 染秋",
        &["染秋起枝", "勾勒枫叶", "循枝染秋"],
    ),
    (
        "red80",
        "墨境 · 初红",
        &["初红起枝", "勾勒枫叶", "循枝染秋"],
    ),
    ("link80", "一色多笔", &["一笔起线", "一色多笔"]),
    ("vein80", "点染一叶", &["一笔起线", "点染一叶"]),
    ("relay80", "逐枝入秋", &["一笔起线", "逐枝入秋"]),
    ("ju80_a", "霜菊 · 原版", &[]),
    ("ju80_b", "霜菊 · 共享外观", &["合并霜色"]),
    ("ju80_c", "霜菊 · 循光", &["合并霜色", "花间循光"]),
];
#[test]
fn gui_only_from_blank_autumn80() -> Result<()> {
    for &(id, title, steps) in STUDIES {
        let mut clicks = vec!["形状", "书写笔"];
        if id.starts_with("ju80_") {
            clicks.extend(["霜菊立茎", "依次舒瓣", "凝霜点光"]);
        }
        clicks.extend_from_slice(steps);
        exercise(id, title, &clicks)?;
    }
    Ok(())
}

#[test]
fn autumn80_f6_compare_grey_and_background_leave_source_unchanged() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("vein80")?)?;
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
    r.click("调色前后同帧对照");
    assert_eq!(state(&r), (true, 2, Some(mcfx::color::Backdrop::Paper)));
    assert_eq!(r.app.tick, 147);
    r.click("结束调色对照");
    assert!(!state(&r).0);
    assert_eq!(r.app.snapshot, original);
    Ok(())
}
