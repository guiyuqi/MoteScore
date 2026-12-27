//! Start with Studio's new document and operate the actual editor. The exercise
//! does not run any gallery recipe or mutate a particle definition directly.
use super::*;
use mcfx::effect::contact::independent::{Action, Event as BodyEvent};

fn new_rain() -> Result<Session> {
    let mut r = motion41_session(&new_project())?;
    for name in ["视图", "粒子物理", "添加发射器"] {
        r.click(name);
    }
    r.draw(vec![]);
    assert!(r.app.independent_open());
    let report = r.app.effect.simulation_report().context("物理发射未启用")?;
    assert!(report.tracks.len() > 1 && report.collisions == 0);
    Ok(r)
}
fn with_water() -> Result<Session> {
    let mut r = new_rain()?;
    for name in ["物理环境", "添加交互面", "材质", "水面"] {
        r.click(name);
    }
    r.draw(vec![]);
    assert_eq!(r.app.doc["contacts"]["surfaces"][0]["material"], "water");
    assert!(r.app.effect.simulation_report().unwrap().collisions > 0);
    Ok(r)
}
fn hit_trace(app: &Studio) -> Vec<(usize, u32, f64, [f64; 3])> {
    app.effect
        .simulation_report()
        .unwrap()
        .tracks
        .iter()
        .flat_map(|t| {
            t.events
                .iter()
                .filter(|e| e.event == BodyEvent::Contact)
                .map(move |e| (t.id, e.tick, e.fraction, e.position))
        })
        .collect()
}
#[test]
fn emitter_handles_cancel_commit_and_undo() -> Result<()> {
    let mut r = new_rain()?;
    let before = r.app.snapshot.clone();
    let n = r.app.undo.len();
    let rect = r.app.editor.rect.unwrap();
    let c = r.app.effect.simulation_origin(0, r.app.tick).unwrap();
    let point = |q: [f64; 3]| std::array::from_fn(|i| (c[i] + q[i]) as f32);
    for (v, field) in [
        ([0.; 3], "center"),
        ([0., -0.8, 0.], "velocity"),
        ([0.9, 0., 0.45], "half"),
    ] {
        let p = r.app.camera.project(rect, point(v)).0;
        let target = p + vec2(19., -8.);
        assert!(
            rect.contains(p) && rect.contains(target),
            "{p:?} / {rect:?}"
        );
        let old = r.app.doc["contacts"]["simulation"]["emitters"][0][field].clone();
        motion41_drag(&mut r, p, target, true);
        assert_eq!(r.app.undo.len(), n);
        assert!(r.app.snapshot == before);
        motion41_drag(&mut r, p, target, false);
        assert_eq!(r.app.undo.len(), n + 1);
        assert_ne!(
            old,
            r.app.doc["contacts"]["simulation"]["emitters"][0][field]
        );
        undo(&mut r);
        assert!(r.app.snapshot == before && r.app.undo.len() == n);
    }
    Ok(())
}
#[test]
fn material_override_is_local_and_visual_budget_does_not_shift_hits() -> Result<()> {
    let mut r = with_water()?;
    let before = r.app.snapshot.clone();
    let expected = hit_trace(&r.app);
    for name in ["覆盖材质", "运动", "反弹"] {
        r.click(name);
    }
    r.draw(vec![]);
    let first = r.app.effect.simulation_report().unwrap().tracks[0]
        .events
        .iter()
        .find(|e| e.event == BodyEvent::Contact)
        .unwrap();
    assert_eq!(first.action, Some(Action::Bounce));
    r.click("覆盖材质");
    r.draw(vec![]);
    assert!(r.app.snapshot == before);
    r.click("物理预算");
    let peak = r.app.effect.simulation_report().unwrap().peak_test_tick;
    assert!(peak > 0);
    r.click("定位峰值");
    r.draw(vec![]);
    assert_eq!(r.app.tick as usize, peak);
    assert!(r.app.snapshot == before);
    r.click("隔刻绘制");
    r.draw(vec![]);
    assert_eq!(r.app.doc["contacts"]["simulation"]["visual_interval"], 2);
    assert_eq!(expected, hit_trace(&r.app));
    assert!(
        r.app
            .effect
            .simulation_report()
            .unwrap()
            .tracks
            .iter()
            .flat_map(|t| &t.samples)
            .any(|s| !s.visible)
    );
    undo(&mut r);
    assert!(r.app.snapshot == before);
    Ok(())
}
#[test]
fn viewport_particle_timeline_solo_and_navigation_do_not_modify_source() -> Result<()> {
    let mut r = with_water()?;
    let before = r.app.snapshot.clone();
    let first = hit_trace(&r.app)[0];
    r.click("物理调试");
    let bottom = r.app.editor.rect.unwrap().bottom();
    let marker = frame(&mut r, vec![])
        .shapes
        .into_iter()
        .filter_map(|s| match s.shape {
            egui::Shape::Circle(c)
                if c.center.y > bottom
                    && (c.fill == Color32::GOLD || c.fill == MINT)
                    && c.radius == 3. =>
            {
                Some(c.center)
            }
            _ => None,
        })
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .context("碰撞时间轴未绘制标记")?;
    tap(&mut r, marker);
    assert_eq!(r.app.tick, first.1);
    r.click("出生");
    let rect = r.app.editor.rect.unwrap();
    let sample = r.app.effect.simulation_report().unwrap().tracks[first.0]
        .at(r.app.tick)
        .unwrap();
    let pos = r
        .app
        .camera
        .project(rect, sample.position.map(|x| x as f32))
        .0;
    r.click("物理预算");
    tap(&mut r, pos);
    assert_eq!(r.app.contact.page, 5);
    let previous = r.app.camera.target;
    r.click("独奏粒子");
    r.click("跟随粒子");
    assert_eq!(r.app.physics_solo(), Some(first.0));
    assert_ne!(r.app.physics_camera().target, previous);
    r.click("下次碰撞");
    assert_eq!(r.app.tick, first.1);
    r.click("定位交互面");
    assert_eq!(r.app.contact.page, 4);
    assert_eq!(r.app.physics_camera().target, previous);
    assert!(r.app.physics_solo().is_none() && r.app.snapshot == before);
    Ok(())
}

#[test]
fn finite_panel_corner_and_surface_switch_preserve_rules() -> Result<()> {
    let mut r = with_water()?;
    r.click("形状");
    r.click("有限平面");
    r.draw(vec![]);
    let (s, c) = r.app.effect.contact_surface(0, r.app.tick).unwrap();
    assert_eq!(s.shape, mcfx::effect::contact::Shape::Panel);
    let center = s.center;
    let normal = s.normal;
    let half = s.half;
    let before = r.app.snapshot.clone();
    let rect = r.app.editor.rect.unwrap();
    let corner = [c[0] + half[0], c[1], c[2] + half[2]];
    let at = r.app.camera.project(rect, corner.map(|x| x as f32)).0;
    motion41_drag(&mut r, at, at + vec2(16., 9.), false);
    let (s, _) = r.app.effect.contact_surface(0, r.app.tick).unwrap();
    assert_eq!((center, normal), (s.center, s.normal));
    assert_ne!(half, s.half);
    undo(&mut r);
    assert!(r.app.snapshot == before);
    for title in ["空间交互", "粒子物理", "物理环境"] {
        r.click(title);
    }
    assert!(r.app.independent_open() && r.app.contact.page == 4 && r.app.snapshot == before);
    Ok(())
}

#[test]
fn shift_picks_source_geometry_for_a_new_point_emitter() -> Result<()> {
    let mut r = new_rain()?;
    let before = r.app.snapshot.clone();
    let rect = r.app.editor.rect.unwrap();
    let id = r.app.doc["contacts"]["simulation"]["emitters"][0]["source"]
        .as_str()
        .unwrap()
        .to_owned();
    // A new ring emits at 0, 3, ... . The elapsed wall time before pausing
    // the viewport must not determine whether the pick has a valid target.
    let modifiers = egui::Modifiers::SHIFT;
    let tap = |r: &mut Session, screen| {
        r.modified(vec![Event::PointerMoved(screen)], modifiers);
        for pressed in [true, false] {
            r.modified(
                vec![Event::PointerButton {
                    pos: screen,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers,
                }],
                modifiers,
            );
        }
        r.draw(vec![]);
    };
    r.app.jump(1);
    r.draw(vec![]);
    tap(&mut r, rect.center());
    assert!(r.app.message.contains("此刻没有可拾取"));
    assert_eq!(r.app.snapshot, before);
    r.app.jump(0);
    r.draw(vec![]);
    let (index, position, screen) = r
        .app
        .effect
        .frame(r.app.tick)?
        .iter()
        .filter(|s| s.emitter == id)
        .filter_map(|site| {
            let index = (site.index & !PROTECTED_INDEX) as usize;
            let position = r.app.effect.probe_position(&id, index, r.app.tick)?;
            let screen = r.app.camera.project(rect, position.map(|x| x as f32)).0;
            (index != 0 && rect.contains(screen)).then_some((index, position, screen))
        })
        .next()
        .context("无可用的造型点")?;
    tap(&mut r, screen);
    assert_eq!(
        r.app.doc["contacts"]["simulation"]["emitters"][0]["point"],
        index
    );
    assert_eq!(
        r.app.effect.simulation_origin(0, r.app.tick),
        Some(position)
    );
    undo(&mut r);
    assert!(r.app.snapshot == before);
    Ok(())
}
