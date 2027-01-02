use super::super::encounter::tests::{click, draw, pointer, setup};
use super::*;
use egui::{Context, Event, Modifiers};

fn drag(ctx: &Context, app: &mut Studio, p: Pos2, q: Pos2, cancel: bool) {
    let source = app.snapshot.clone();
    draw(ctx, app, vec![Event::PointerMoved(p), pointer(p, true)]);
    draw(ctx, app, vec![Event::PointerMoved(q)]);
    assert!(app.ride.component.dragging());
    assert_eq!(source, app.snapshot);
    if cancel {
        for pressed in [true, false] {
            draw(
                ctx,
                app,
                vec![Event::Key {
                    key: egui::Key::Escape,
                    pressed,
                    repeat: false,
                    physical_key: None,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
    }
    draw(ctx, app, vec![pointer(q, false)]);
    draw(ctx, app, vec![]);
    if cancel {
        assert_eq!(source, app.snapshot)
    }
}

#[test]
fn narrow_swarm_desk_split_merge_solo_history_and_loop() -> Result<()> {
    let ctx = Context::default();
    let mut app = setup(&ctx)?;
    let original = app.snapshot.clone();
    click(&ctx, &mut app, "分合与转场");
    assert!(app.swarm_open());
    assert_eq!(app.snapshot, original);
    click(&ctx, &mut app, "新建片段");
    let initial = app.snapshot.clone();
    assert_ne!(initial, original);
    click(&ctx, &mut app, "段中");
    assert_eq!(app.tick, 35);
    click(&ctx, &mut app, "分组");
    click(&ctx, &mut app, "分组选取 east");
    assert_eq!(app.ride.component.formation.selected.len(), 1);
    click(&ctx, &mut app, "群体独奏");
    assert!(
        app.swarm_layers()
            .is_some_and(|v| v.len() == 1 && v.contains("wing"))
    );
    click(&ctx, &mut app, "群体独奏");
    assert_eq!(app.snapshot, initial);
    click(&ctx, &mut app, "此处分队");
    let split = app.snapshot.clone();
    assert_ne!(split, initial);
    let clips = |app: &Studio| {
        app.doc["components"][0]["formation"]["clips"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(clips(&app), 3);
    click(&ctx, &mut app, "段中");
    click(&ctx, &mut app, "分组");
    click(&ctx, &mut app, "全选");
    click(&ctx, &mut app, "此处合队");
    assert_eq!(clips(&app), 4);
    let joined = app.snapshot.clone();
    app.ride.component.formation.looping = true;
    assert_eq!(app.swarm_loop(), Some((41, 47)));
    app.jump(47);
    app.advance(1, 48, false);
    assert_eq!(app.tick, 41);
    app.history(true);
    assert_eq!(app.snapshot, split);
    app.history(false);
    assert_eq!(app.snapshot, joined);
    Ok(())
}

#[test]
fn guide_drag_and_time_bar_commit_only_after_release() -> Result<()> {
    let ctx = Context::default();
    let mut app = setup(&ctx)?;
    for label in ["分合与转场", "新建片段", "末帧", "队形引导线"] {
        click(&ctx, &mut app, label);
    }
    assert_eq!(app.tick, 47);
    let key = || {
        fx::definitions(&app.doc).unwrap()[0]
            .formation
            .as_ref()
            .unwrap()
            .clips[0]
            .keys[1]
            .clone()
    };
    let k = key();
    assert_eq!(k.form, "guide");
    let old = app.snapshot.clone();
    let camera = app.physics_camera();
    let r = app.editor.rect.unwrap();
    let at = project(camera, r, plus(k.offset, k.points[0])).0;
    assert!(r.contains(at));
    for cancel in [true, false] {
        drag(&ctx, &mut app, at, at + vec2(19., -4.), cancel);
    }
    let moved = app.snapshot.clone();
    assert_ne!(old, moved);
    let rect = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "群体时间条"))))
        .unwrap();
    let right = pos2(rect.right() - 8., rect.top() + 28.);
    drag(&ctx, &mut app, right, right - vec2(56., 0.), false);
    assert_ne!(app.snapshot, moved);
    app.history(true);
    assert_eq!(app.snapshot, moved);
    app.history(true);
    assert_eq!(app.snapshot, old);
    Ok(())
}

#[test]
fn no_collision_or_time_rounding_aliases() -> Result<()> {
    let ctx = Context::default();
    let app = setup(&ctx)?;
    let mut c = fx::definitions(&app.doc)?.remove(0);
    c.formation = Some(splice(&c, 48, 0, &enabled(&c), 0, Action::Create)?);
    assert!(splice(&c, 48, 4, &enabled(&c), 0, Action::Create).is_err());
    let mut a = c.formation.unwrap().clips.remove(0);
    a.keys.insert(
        1,
        Key {
            tick: 2,
            ..Key::default()
        },
    );
    a.keys.insert(
        2,
        Key {
            tick: 3,
            ..Key::default()
        },
    );
    a.blend = 15;
    stretch(&mut a, 30, 33);
    assert_eq!(
        a.keys.iter().map(|k| k.tick).collect::<Vec<_>>(),
        [0, 1, 2, 3]
    );
    assert!(a.blend <= 1);
    Ok(())
}

#[test]
fn marquee_is_transient_and_loading_another_work_clears_solo() -> Result<()> {
    let ctx = Context::default();
    let mut app = setup(&ctx)?;
    let original = app.snapshot.clone();
    click(&ctx, &mut app, "分合与转场");
    let r = app.editor.rect.unwrap();
    let center = project(
        app.physics_camera(),
        r,
        app.ride.component.formation.frame(24).unwrap()[0],
    )
    .0;
    drag(
        &ctx,
        &mut app,
        center - vec2(6., 6.),
        center + vec2(6., 6.),
        false,
    );
    assert_eq!(
        app.ride.component.formation.selected,
        BTreeSet::from(["pair".into()])
    );
    assert_eq!(app.snapshot, original);
    click(&ctx, &mut app, "新建片段");
    click(&ctx, &mut app, "群体独奏");
    app.ride.component.formation.looping = true;
    assert!(app.swarm_layers().is_some());
    app.load(&original)?;
    assert!(!app.swarm_open());
    assert_eq!(app.swarm_layers(), None);
    assert_eq!(app.swarm_loop(), None);
    Ok(())
}

#[test]
fn handoff_keeps_pose_and_locked_members_block_a_whole_splice() -> Result<()> {
    let ctx = Context::default();
    let app = setup(&ctx)?;
    let mut c = fx::definitions(&app.doc)?.remove(0);
    let all = enabled(&c);
    let one = BTreeSet::from(["east".into()]);
    c.formation = Some(splice(&c, 48, 0, &all, 0, Action::Create)?);
    let at = |c: &Definition, t| -> Result<Vec<Point>> {
        Ok(fx::motion::positions(c, 48, &[t])?.remove(0))
    };
    for (op, t, selection) in [(Action::Split, 15, &one), (Action::Merge, 34, &all)] {
        let before = at(&c, t)?;
        c.formation = Some(splice(&c, 48, t, selection, 0, op)?);
        let after = at(&c, t)?;
        for (p, q) in before.iter().flatten().zip(after.iter().flatten()) {
            assert!((p - q).abs() < 1e-9);
        }
    }
    let a = &c.formation.as_ref().unwrap().clips[3];
    for (locked, enabled) in [(true, true), (false, false)] {
        c.instances[0].locked = locked;
        c.instances[0].enabled = enabled;
        assert!(protected(&c, a));
        assert!(splice(&c, 48, 39, &one, 3, Action::Split).is_err());
    }
    Ok(())
}
