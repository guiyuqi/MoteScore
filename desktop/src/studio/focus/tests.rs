use super::*;
use crate::studio::focus::{self, read};
use mcfx::effect::focus::{Role, track};

fn open(src: &[u8]) -> Result<Session> {
    let mut r = motion41_session(src)?;
    r.click("视图");
    r.click("视觉焦点");
    r.draw(vec![]);
    assert!(r.app.focus_open());
    Ok(r)
}
#[test]
fn role_and_clearance_drags_are_atomic_and_can_be_cancelled() -> Result<()> {
    let mut r = open(&new_project())?;
    let start = r.app.snapshot.clone();
    assert!(read(&r.app.doc).is_none());
    r.click("添加角色");
    assert_eq!(read(&r.app.doc).unwrap().cues[0].end, 60);
    r.click("关键轮廓");
    assert_eq!(read(&r.app.doc).unwrap().cues[0].role, Role::Contour);
    r.click("留白");
    r.draw(vec![]);
    let before = r.app.snapshot.clone();
    let n = r.app.undo.len();
    let p = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "净空"))))
        .unwrap()
        .center();
    motion41_drag(&mut r, p, p + vec2(17., 0.), true);
    assert!(r.app.snapshot == before && r.app.undo.len() == n);
    motion41_drag(&mut r, p, p + vec2(28., 0.), false);
    assert!(r.app.snapshot != before && r.app.undo.len() == n + 1);
    r.app.history(true);
    assert!(r.app.snapshot == before);
    r.app.history(true);
    r.app.history(true);
    assert!(r.app.snapshot == start);
    r.app.history(false);
    r.click("机位");
    r.click("记录当前角度");
    assert_eq!(read(&r.app.doc).unwrap().views.len(), 5);
    r.app.history(true);
    r.draw(vec![]);
    assert_eq!(read(&r.app.doc).unwrap().views.len(), 4);
    Ok(())
}

#[test]
fn pick_a_mounted_stream_from_the_viewport() -> Result<()> {
    let mut r = open(ORBS)?;
    r.app.jump(141);
    r.draw(vec![]);
    let rect = r.app.editor.rect.unwrap();
    let p = r
        .app
        .effect
        .frame(141)?
        .iter()
        .filter(|s| track(s.index) == Some(0))
        .map(|s| r.app.camera.project(rect, s.position.map(|x| x as f32)).0)
        .find(|p| rect.contains(*p))
        .unwrap();
    let before = r.app.snapshot.clone();
    r.draw(vec![Event::PointerMoved(p)]);
    r.draw(vec![down(p, true)]);
    r.draw(vec![down(p, false)]);
    assert!(r.app.snapshot == before);
    r.click("添加角色");
    let c = read(&r.app.doc).unwrap().cues.remove(0);
    assert_eq!(c.track, Some(0));
    assert_eq!(c.emitter, "skeleton_1");
    r.app.history(true);
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn review_each_lens_and_jump_to_peak_without_editing() -> Result<()> {
    let mut r = open(include_bytes!("../../../../examples/mingzhu.mcfx.json"))?;
    let before = r.app.snapshot.clone();
    r.click("留白");
    r.click("机位");
    let tick = r.app.tick;
    r.click("构图检查 · F6");
    assert!(r.app.render.is_some());
    for label in [
        "机位 0",
        "主体分离",
        "机位 1",
        "遮挡热图",
        "余辉预测",
        "视觉角色",
        "同帧对照",
        "机位 2",
        "机位 3",
        "机位 1",
        "材质",
    ] {
        r.click(label);
    }
    r.click("最大遮挡");
    let row = &r.app.effect.focus_report().unwrap().views[1];
    assert!(row.iter().all(|s| s.risk <= row[r.app.tick as usize].risk));
    r.draw(vec![Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }]);
    assert!(r.app.render.is_none());
    assert_eq!(r.app.tick, tick);
    assert!(r.app.snapshot == before);
    Ok(())
}
#[test]
fn deleting_tracks_and_layers_updates_only_their_own_references() {
    let mut v = json!({"emitters":[{"id":"one"},{"id":"two"}],"focus":{"cues":[
        {"emitter":"one","track":0},{"emitter":"two","track":0},{"emitter":"one","track":1},{"emitter":"one","body":true}
    ]}});
    focus::remove_track(&mut v, "one", 0);
    assert_eq!(
        v["focus"]["cues"],
        json!([{"emitter":"two","track":0},{"emitter":"one","track":0},{"emitter":"one","body":true}])
    );
    v["emitters"].as_array_mut().unwrap().remove(0);
    focus::prune_layers(&mut v);
    assert_eq!(v["focus"]["cues"], json!([{"emitter":"two","track":0}]));
}
