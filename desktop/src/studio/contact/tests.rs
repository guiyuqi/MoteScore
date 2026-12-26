//! End-to-end interactions with the contact inspector, viewport and event lane.
use super::*;
use mcfx::effect::PROTECTED_INDEX;

fn open() -> Result<Session> {
    let mut r = motion41_session(flow::builtin_bytes("xy_b")?)?;
    r.click("视图");
    r.click("空间交互");
    r.draw(vec![]);
    assert!(r.app.contact_open() && !r.app.focus_open());
    assert_eq!(r.app.contact.page, 0);
    Ok(r)
}

fn frame(r: &mut Session, dropped_files: Vec<egui::DroppedFile>) -> egui::FullOutput {
    r.time += 0.035;
    r.ctx.run(
        egui::RawInput {
            time: Some(r.time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1540., 970.))),
            dropped_files,
            ..Default::default()
        },
        |ctx| r.app.draw(ctx),
    )
}

fn tap(r: &mut Session, p: Pos2) {
    r.draw(vec![Event::PointerMoved(p)]);
    r.draw(vec![down(p, true)]);
    r.draw(vec![down(p, false)]);
    r.draw(vec![]);
}

fn undo(r: &mut Session) {
    let modifiers = egui::Modifiers::COMMAND;
    for pressed in [true, false] {
        r.modified(
            vec![Event::Key {
                key: egui::Key::Z,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }],
            modifiers,
        );
    }
    r.draw(vec![]);
}

#[test]
fn analysis_and_marker_locate_both_wing_hits_without_edits() -> Result<()> {
    let mut r = open()?;
    let before = r.app.snapshot.clone();
    let report = r.app.effect.contact_report().unwrap();
    assert_eq!(report.hits.len(), 2);
    assert!(report.hits.iter().all(|h| h.tick == 130 && h.accepted));
    assert!(r.app.tick > 130);
    r.click("分析");
    r.click("上一次");
    assert_eq!(r.app.tick, 130);

    // Find the one shared event marker on the rendered lane, independent of zoom.
    r.click("交互面");
    let bottom = r.app.editor.rect.unwrap().bottom();
    let marker = frame(&mut r, vec![])
        .shapes
        .into_iter()
        .find_map(|s| match s.shape {
            egui::Shape::Circle(c)
                if c.center.y > bottom && c.fill == egui::Color32::GOLD && c.radius == 3. =>
            {
                Some(c.center)
            }
            _ => None,
        })
        .context("接触时间轴没有画出命中标记")?;
    tap(&mut r, marker - vec2(100., 0.));
    assert!(r.app.tick < 130);
    assert_eq!(r.app.contact.page, 0);
    tap(&mut r, marker + vec2(3., 0.));
    assert_eq!((r.app.tick, r.app.contact.page), (130, 2));
    tap(&mut r, marker - vec2(100., 0.));
    r.click("下一次");
    assert_eq!(r.app.tick, 130);
    assert!(r.app.snapshot == before && !r.app.dirty());
    Ok(())
}

#[test]
fn water_and_normal_grips_cancel_and_commit_as_single_edits() -> Result<()> {
    let mut r = open()?;
    let before = r.app.snapshot.clone();
    let n = r.app.undo.len();
    let rect = r.app.editor.rect.unwrap();
    let (_, center) = r.app.effect.contact_surface(0, r.app.tick).unwrap();
    let p = r.app.camera.project(rect, center.map(|x| x as f32)).0;
    let up = p - vec2(0., 19.);
    assert!(rect.contains(p) && rect.contains(up));
    motion41_drag(&mut r, p, up, true);
    assert!(r.app.snapshot == before && r.app.undo.len() == n);
    motion41_drag(&mut r, p, up, false);
    assert_eq!(r.app.undo.len(), n + 1);
    assert!(r.app.effect.contact_surface(0, r.app.tick).unwrap().1[1] > center[1]);
    assert!(r.app.effect.contact_report().unwrap().hits[0].tick < 130);
    undo(&mut r);
    assert!(r.app.snapshot == before && r.app.undo.len() == n);
    assert_eq!(r.app.effect.contact_report().unwrap().hits[0].tick, 130);

    let mut tip = center;
    tip[1] += 1.5;
    let p = r.app.camera.project(rect, tip.map(|x| x as f32)).0;
    motion41_drag(&mut r, p, p + vec2(23., 0.), false);
    let (s, c) = r.app.effect.contact_surface(0, r.app.tick).unwrap();
    assert_eq!(c, center);
    assert_ne!(s.normal, [0., 1., 0.]);
    assert_eq!(r.app.undo.len(), n + 1);
    undo(&mut r);
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn picking_a_visible_point_retargets_only_the_selected_rule() -> Result<()> {
    let mut r = open()?;
    let before = r.app.snapshot.clone();
    r.click("分析");
    r.click("首次");
    let rect = r.app.editor.rect.unwrap();
    let (point, p) = r
        .app
        .effect
        .frame(r.app.tick)?
        .iter()
        .filter(|s| s.emitter == "swallow" && s.index & !PROTECTED_INDEX != 5)
        .map(|s| {
            (
                s.index & !PROTECTED_INDEX,
                r.app.camera.project(rect, s.position.map(|x| x as f32)).0,
            )
        })
        .find(|(_, p)| rect.contains(*p))
        .context("没有可拾取的燕子轮廓")?;
    tap(&mut r, p);
    assert_eq!(r.app.contact.page, 1);
    assert!(r.app.snapshot == before);
    r.click("使用拾取点");
    let rules = &r.app.doc["contacts"]["rules"];
    assert_eq!(rules[0]["source"], "swallow");
    assert_eq!(rules[0]["point"], point);
    assert_eq!(rules[1]["point"], 5);
    undo(&mut r);
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn dropped_terrain_keeps_observer_profiles_and_undo_restores_the_water() -> Result<()> {
    let mut r = open()?;
    let before = r.app.snapshot.clone();
    let n = r.app.undo.len();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../examples/slip/gate.terrain.json");
    let terrain = mcfx::observer::Terrain::parse(&fs::read(&path)?)?;
    frame(
        &mut r,
        vec![egui::DroppedFile {
            path: Some(path),
            ..Default::default()
        }],
    );
    r.draw(vec![]);
    assert!(r.app.contact_open());
    let (s, _) = r
        .app
        .effect
        .contact_surface(1, r.app.tick)
        .context("场地未导入")?;
    assert_eq!(s.shape, mcfx::effect::contact::Shape::Terrain);
    assert_eq!(s.boxes, terrain.boxes);
    assert_eq!(r.app.undo.len(), n + 1);
    assert_eq!(r.app.effect.contact_report().unwrap().hits[0].tick, 130);
    undo(&mut r);
    assert!(r.app.snapshot == before && !r.app.dirty());
    assert!(r.app.effect.contact_surface(1, r.app.tick).is_none());
    Ok(())
}

#[path = "tests61.rs"]
mod independent61;

#[path = "tests62.rs"]
mod surface62;

#[path = "tests63.rs"]
mod event63;
