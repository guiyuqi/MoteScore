//! Real control gestures on the previous version's work. No group keys or
//! projection results are supplied by the test fixture.
use super::*;

fn flowers() -> Result<Session> {
    let mut r = motion41_session(flow::builtin_bytes("bin65")?)?;
    r.app.choose_tab(Tab::View);
    r.app.jump(211);
    r.app.spatial_preview();
    r.draw(vec![]);
    r.draw(vec![]);
    Ok(r)
}

fn blooms(r: &Session) -> &Value {
    &emitter(r)["events"][2]["score"]["groups"][0]
}
fn key_screen(r: &Session, n: u32) -> Pos2 {
    r.ctx
        .data(|d| d.get_temp::<Pos2>(egui::Id::new(("space_key", n))))
        .expect("造型键不在主轨上")
}
fn cursor(r: &Session) -> Pos2 {
    r.ctx
        .data(|d| d.get_temp::<Pos2>(egui::Id::new("space_center")))
        .expect("未绘制空间手柄")
}
fn keyed(r: &mut Session) {
    r.click("簇起点");
    shortcut(r, Key::K, Modifiers::NONE);
    r.draw(vec![]);
    assert_eq!(blooms(r)["keys"][0]["tick"], 0);
}

#[test]
fn write_and_retime_use_the_group_clock_and_never_rewrite_the_impacts() -> Result<()> {
    let mut r = flowers()?;
    let old = r.app.snapshot.clone();
    let events = contacts(&r);
    r.click("机位");
    r.click("空间");
    assert_eq!(r.app.snapshot, old);
    keyed(&mut r);
    let start = r.app.tick;
    assert_eq!(start, 199);
    r.app.jump(start + 14);
    shortcut(&mut r, Key::K, Modifiers::NONE);
    r.draw(vec![]);
    let keys = |r: &Session| {
        blooms(r)["keys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k["tick"].as_u64().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(&r), [0, 14]);
    let before = r.app.snapshot.clone();
    let a = key_screen(&r, 0);
    let b = key_screen(&r, 14);
    let c = a.lerp(b, 0.5);
    motion41_drag(&mut r, b, a, false);
    assert_eq!(r.app.snapshot, before);
    motion41_drag(&mut r, b, c, true);
    assert_eq!(r.app.snapshot, before);
    motion41_drag(&mut r, b, c, false);
    assert_eq!(keys(&r), [0, 7]);
    assert_eq!(r.app.tick, start + 7);
    undo(&mut r);
    assert_eq!(r.app.snapshot, before);
    r.click("首键");
    assert_eq!(r.app.tick, start);
    shortcut(&mut r, Key::Delete, Modifiers::NONE);
    assert_eq!(keys(&r), [14]);
    r.click("首键");
    shortcut(&mut r, Key::Delete, Modifiers::NONE);
    assert_eq!(r.app.snapshot, old);
    assert_eq!(contacts(&r), events);
    Ok(())
}

#[test]
fn drag_path_and_group_grips_commit_once_cancel_and_roundtrip() -> Result<()> {
    let mut r = flowers()?;
    let events = contacts(&r);
    let initial = r.app.snapshot.clone();
    r.click("空间造型");
    r.click("三维路径");
    r.draw(vec![]);
    assert_eq!(blooms(&r)["keys"][0]["shape"], "path");
    let p = r
        .ctx
        .data(|d| d.get_temp::<Pos2>(egui::Id::new(("space_point", 0usize))))
        .unwrap();
    let c = cursor(&r);
    let keys = |r: &Session| blooms(r)["keys"][0].clone();
    let before = keys(&r);
    let source = r.app.snapshot.clone();
    for (field, from, to) in [
        ("points", p, p + vec2(19., -8.)),
        ("center", c, c + vec2(21., 16.)),
        ("turn", c + vec2(0., 52.), c + vec2(52., 0.)),
        ("radius", c + vec2(52., -52.), c + vec2(69., -69.)),
    ] {
        let count = r.app.undo.len();
        motion41_drag(&mut r, from, to, true);
        assert!(r.app.snapshot == source, "{field}");
        motion41_drag(&mut r, from, to, false);
        assert_ne!(keys(&r)[field], before[field], "{field}");
        assert_eq!(r.app.undo.len(), count + 1);
        assert_eq!(contacts(&r), events);
        let reopened = motion41_session(&r.app.snapshot)?;
        assert_eq!(keys(&r), keys(&reopened));
        undo(&mut r);
        assert!(r.app.snapshot == source);
    }
    r.click("删造型键");
    assert!(r.app.snapshot == initial, "删除路径后应保留原有源片段");
    Ok(())
}

#[test]
fn lens_preview_is_read_only_until_apply_and_restores_previous_motion() -> Result<()> {
    let mut r = flowers()?;
    let old = r.app.snapshot.clone();
    let at = contacts(&r);
    r.click("机位");
    r.click("空间机位1");
    r.click("尝试改善构图");
    r.click("原构图");
    r.click("备选构图0");
    assert_eq!(old, r.app.snapshot);
    let proposal = r.app.effect.spatial_suggestions(0, 2, 0, 211).remove(0);
    r.click("应用此构图");
    assert_eq!(blooms(&r)["keys"], json!(proposal.keys));
    assert_eq!(contacts(&r), at);
    undo(&mut r);
    assert_eq!(old, r.app.snapshot);
    r.click("联合预算");
    r.click("连续轮廓保护");
    assert_eq!(blooms(&r)["stable"], true);
    assert_eq!(contacts(&r), at);
    undo(&mut r);
    assert_eq!(old, r.app.snapshot);
    Ok(())
}
