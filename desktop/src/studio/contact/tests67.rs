//! Start with either a blank effect or the unmodified 0.66 lanterns. Route
//! grips are the actual projected positions drawn by the editor.
use super::*;

fn river() -> Result<Session> {
    let mut r = motion41_session(flow::builtin_bytes("deng66")?)?;
    r.app.choose_tab(Tab::View);
    r.app.jump(191);
    r.app.guidance_preview();
    r.draw(vec![]);
    r.draw(vec![]);
    Ok(r)
}
fn group(r: &Session) -> &Value {
    &emitter(r)["events"][2]["score"]["groups"][0]
}
fn node(r: &Session, i: usize) -> Pos2 {
    r.ctx
        .data(|d| d.get_temp::<Pos2>(egui::Id::new(("guide_node", i))))
        .expect("引导点没有显示")
}
fn apply_route(r: &mut Session) {
    r.click("预览路线");
    r.click("应用引导方案");
    r.draw(vec![]);
    assert!(
        group(r)["guide"]["points"]
            .as_array()
            .is_some_and(|p| p.len() >= 2)
    );
}

#[test]
fn blank_project_can_plan_a_route_and_keep_its_contact_records() -> Result<()> {
    let mut r = individual()?;
    let impacts = contacts(&r);
    cluster_pair(&mut r);
    let original = r.app.snapshot.clone();
    for name in ["引导", "预览路线", "试算侧移", "当前轨迹", "试算轨迹"] {
        r.click(name);
        assert!(r.app.snapshot == original, "{name} 不应改动源工程");
    }
    r.click("应用引导方案");
    let g = &item(&r)["score"]["groups"][0]["guide"];
    assert_eq!(g["avoid"], "side");
    assert!(g["points"].as_array().unwrap().len() >= 2);
    assert_eq!(contacts(&r), impacts);
    let reopened = motion41_session(&r.app.snapshot)?;
    assert_eq!(item(&r), item(&reopened));
    assert_eq!(
        reopened.app.effect.guidance_report(0, 0, 0),
        r.app.effect.guidance_report(0, 0, 0)
    );
    undo(&mut r);
    assert!(r.app.snapshot == original);
    Ok(())
}

#[test]
fn preview_compares_without_writes_and_jumps_to_the_continuous_minimum() -> Result<()> {
    let mut r = river()?;
    let saved = r.app.snapshot.clone();
    let impacts = contacts(&r);
    let keys = group(&r)["keys"].clone();
    r.app.guidance_review_preview();
    r.draw(vec![]);
    r.click("试算抬升");
    r.click("当前轨迹");
    r.click("试算轨迹");
    r.click("避让后最紧");
    let mut q = r.app.effect.guide_from_group(0, 2, 0).unwrap();
    q.avoid = mcfx::effect::contact::independent::Avoidance::Lift;
    let predicted = r.app.effect.preview_guidance(0, 2, 0, &q).unwrap();
    let closest = predicted
        .after
        .iter()
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .unwrap();
    assert_eq!(r.app.tick, closest.tick);
    assert!(r.app.snapshot == saved);
    r.click("应用引导方案");
    assert_eq!(group(&r)["guide"], json!(q));
    assert_eq!(group(&r)["keys"], keys);
    assert_eq!(r.app.effect.guidance_report(0, 2, 0).unwrap(), predicted);
    r.click("移除引导");
    assert!(r.app.snapshot == saved, "旧版源工程中不应增加默认字段");
    assert_eq!(contacts(&r), impacts);
    Ok(())
}

#[test]
fn drag_insert_and_delete_a_route_handle_as_single_undo_operations() -> Result<()> {
    let mut r = river()?;
    let impacts = contacts(&r);
    apply_route(&mut r);
    let old = r.app.snapshot.clone();
    let points = group(&r)["guide"]["points"].as_array().unwrap().clone();
    let p = node(&r, 2);
    let end = p + vec2(23., -11.);
    let n = r.app.undo.len();
    motion41_drag(&mut r, p, end, true);
    assert!(r.app.snapshot == old);
    motion41_drag(&mut r, p, end, false);
    let changed = group(&r)["guide"]["points"].as_array().unwrap();
    assert_ne!(changed[2], points[2]);
    assert_eq!(&changed[0..2], &points[0..2]);
    assert_eq!(&changed[3..], &points[3..]);
    assert_eq!(r.app.undo.len(), n + 1);
    undo(&mut r);
    assert!(r.app.snapshot == old);
    r.click("插入引导点");
    assert_eq!(
        group(&r)["guide"]["points"].as_array().unwrap().len(),
        points.len() + 1
    );
    shortcut(&mut r, Key::Delete, Modifiers::NONE);
    assert!(r.app.snapshot == old);
    assert_eq!(contacts(&r), impacts);
    Ok(())
}

#[test]
fn detour_handles_use_birth_keys_and_crossing_locks_use_group_time() -> Result<()> {
    let mut r = river()?;
    let impacts = contacts(&r);
    r.click("仅加避让");
    let saved = r.app.snapshot.clone();
    let a = r.app.effect.guidance_report(0, 2, 0).unwrap();
    let t = r.app.tick - a.start;
    r.click("锁定交会");
    assert_eq!(group(&r)["guide"]["locks"], json!([[t - 1, t + 1]]));
    r.click("解锁交会0");
    assert!(r.app.snapshot == saved);
    r.click("偏移");
    r.draw(vec![]);
    let target = a
        .tracks
        .iter()
        .find(|tr| tr.start <= r.app.tick && (r.app.tick - tr.start) < tr.centers.len() as u32)
        .unwrap();
    let p = r
        .ctx
        .data(|d| d.get_temp::<Pos2>(egui::Id::new(("guide_member", target.id))))
        .expect("没有成员手柄");
    let end = p + vec2(-13., 9.);
    motion41_drag(&mut r, p, end, true);
    assert!(r.app.snapshot == saved);
    motion41_drag(&mut r, p, end, false);
    let d = &group(&r)["guide"]["detours"][0];
    assert_eq!(d["key"], target.key);
    assert_eq!(d["start"], t - 4);
    assert_eq!(d["end"], t + 4);
    assert_ne!(d["offset"], json!([0., 0., 0.]));
    let paths = r.app.effect.guidance_report(0, 2, 0).unwrap();
    let edited = paths.tracks.iter().find(|tr| tr.id == target.id).unwrap();
    let index = (r.app.tick - target.start) as usize;
    assert_ne!(target.planned[index], edited.planned[index]);
    assert_eq!(target.original, edited.original);
    assert_eq!(contacts(&r), impacts);
    undo(&mut r);
    assert!(r.app.snapshot == saved);
    Ok(())
}
