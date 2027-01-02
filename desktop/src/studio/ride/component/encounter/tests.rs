use super::*;
use egui::{Context, Event, Key, Modifiers, PointerButton, RawInput};
use std::time::{Duration, Instant};

pub(in crate::studio::ride::component) fn draw(
    ctx: &Context,
    app: &mut Studio,
    events: Vec<Event>,
) {
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 640.))),
            events,
            ..Default::default()
        },
        |ctx| app.draw(ctx),
    );
}
pub(in crate::studio::ride::component) fn setup(ctx: &Context) -> Result<Studio> {
    let mut app = Studio::start(ctx)?;
    let d = json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":"encounter_test",
        "timeline":{"duration_ticks":48,"loop":false},
        "emitters":[{"id":"wing","source":{"type":"generator","kind":"ring","settings":{"count":{"const":6},"radius":{"const":0.31}}},
        "schedule":{"type":"repeating","start_tick":1,"end_tick":45,"interval_ticks":3},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1.,0.6,0.2]},"scale":{"const":0.5}}}}],
        "components":[{"id":"pair","layers":["wing"],"instances":[{"id":"east","offset":[1.1,0.,0.]}]}]});
    app.load(&serde_json::to_vec(&d)?)?;
    app.focus_component();
    app.jump(24);
    app.camera = Camera::default();
    for _ in 0..3 {
        draw(ctx, &mut app, vec![])
    }
    Ok(app)
}
pub(in crate::studio::ride::component) fn point(ctx: &Context, label: &str) -> Pos2 {
    let rect = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", label))))
        .unwrap_or_else(|| panic!("找不到 {label}"));
    assert!(
        ctx.content_rect().contains(rect.center()),
        "{label} {rect:?}"
    );
    rect.center()
}
pub(in crate::studio::ride::component) fn pointer(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}
pub(in crate::studio::ride::component) fn click(ctx: &Context, app: &mut Studio, label: &str) {
    draw(ctx, app, vec![]);
    draw(ctx, app, vec![]);
    let at = point(ctx, label);
    draw(ctx, app, vec![Event::PointerMoved(at)]);
    draw(ctx, app, vec![pointer(at, true)]);
    draw(ctx, app, vec![pointer(at, false)]);
    draw(ctx, app, vec![]);
}
fn state(app: &Studio) -> &Session {
    app.ride
        .component
        .encounter
        .current(app)
        .expect("交会页未激活")
}
fn wait(ctx: &Context, app: &mut Studio) {
    let start = Instant::now();
    while app.ride.component.encounter.job.is_some() {
        assert!(start.elapsed() < Duration::from_secs(45));
        std::thread::sleep(Duration::from_millis(10));
        draw(ctx, app, vec![]);
    }
    assert!(state(app).comparison.is_some(), "{}", state(app).message);
}

#[test]
fn narrow_inspect_preview_apply_revert_and_undo() -> Result<()> {
    let ctx = Context::default();
    let mut app = setup(&ctx)?;
    let source = app.snapshot.clone();
    click(&ctx, &mut app, "交会与避让");
    click(&ctx, &mut app, "主机位侧面");
    assert_eq!(state(&app).draft.view, "side");
    click(&ctx, &mut app, "诊断轮廓");
    wait(&ctx, &mut app);
    assert_eq!(
        state(&app).shown_report().unwrap()["views"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(app.snapshot, source);
    // New input invalidates the old review and restores the compact controls.
    assert_eq!(state(&app).draft.preference, "balanced");
    click(&ctx, &mut app, "收起诊断");
    click(&ctx, &mut app, "添加环绕");
    assert!(state(&app).comparison.is_none());
    assert_eq!(state(&app).draft.rules.len(), 1);
    click(&ctx, &mut app, "试算避让");
    wait(&ctx, &mut app);
    assert_eq!(app.snapshot, source);
    assert!(app.encounter_effect().is_some());
    click(&ctx, &mut app, "工程稿");
    assert!(app.encounter_effect().is_none());
    click(&ctx, &mut app, "试算稿");
    assert!(app.encounter_effect().is_some());
    click(&ctx, &mut app, "采用修正");
    let baked = app.snapshot.clone();
    assert_ne!(baked, source);
    assert_eq!(
        app.doc["components"][0]["encounter"]["settings"]["rules"][0]["kind"],
        "orbit"
    );
    assert!(app.encounter_effect().is_none());
    app.history(true);
    assert_eq!(app.snapshot, source);
    app.history(false);
    assert_eq!(app.snapshot, baked);
    click(&ctx, &mut app, "对照手动");
    wait(&ctx, &mut app);
    assert!(app.encounter_effect().is_some());
    assert_eq!(app.snapshot, baked);
    click(&ctx, &mut app, "恢复手动");
    assert_eq!(app.snapshot, source);
    Ok(())
}

#[test]
fn stale_result_cannot_replace_source_or_draft() -> Result<()> {
    let ctx = Context::default();
    let mut app = setup(&ctx)?;
    let c = &fx::definitions(&app.doc)?[0];
    let mut state = Session::from_app(&app, c)?;
    let options = state.draft.clone();
    let result = calculate(app.doc.clone(), &c.id, &options, Action::Inspect)?;
    let job = Job {
        id: c.id.clone(),
        snapshot: app.snapshot.clone(),
        options,
        rx: mpsc::channel().1,
    };
    state.draft.view = "side".into();
    state.receive(job, Ok(result));
    assert!(state.comparison.is_none());
    assert!(state.message.contains("丢弃"));
    // Even an already visible comparison must not overwrite pending edits.
    state.comparison = Some(calculate(
        app.doc.clone(),
        &c.id,
        &state.draft,
        Action::Manual,
    )?);
    state.preview = true;
    app.doc["label"] = "新名称".into();
    assert!(state.apply(&mut app).is_err());
    assert_eq!(app.doc["label"], "新名称");
    app.snapshot = serde_json::to_vec(&app.doc)?;
    assert!(state.apply(&mut app).is_err());
    assert_eq!(app.doc["label"], "新名称");
    Ok(())
}

#[test]
fn target_and_clearance_drag_only_edit_draft_and_escape_restores() -> Result<()> {
    let ctx = Context::default();
    let mut app = setup(&ctx)?;
    let original = app.snapshot.clone();
    click(&ctx, &mut app, "交会与避让");
    click(&ctx, &mut app, "添加交会");
    let start = state(&app).draft.clone();
    for (index, cancel) in [(1, true), (1, false), (0, false)] {
        let point = scene::test_handles(&app)[index];
        assert!(app.editor.rect.unwrap().contains(point));
        let end = point + vec2(if index == 0 { -21. } else { 20. }, 7.);
        draw(
            &ctx,
            &mut app,
            vec![Event::PointerMoved(point), pointer(point, true)],
        );
        assert!(app.ride.component.dragging());
        draw(&ctx, &mut app, vec![Event::PointerMoved(end)]);
        if cancel {
            draw(
                &ctx,
                &mut app,
                vec![Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    repeat: false,
                    physical_key: None,
                    modifiers: Modifiers::NONE,
                }],
            );
            draw(
                &ctx,
                &mut app,
                vec![Event::Key {
                    key: Key::Escape,
                    pressed: false,
                    repeat: false,
                    physical_key: None,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        draw(&ctx, &mut app, vec![pointer(end, false)]);
        assert_eq!(app.snapshot, original);
        if cancel {
            assert_eq!(state(&app).draft, start);
        } else if index == 1 {
            assert_ne!(state(&app).draft.rules[0].offset, [0.; 3]);
        } else {
            assert!(state(&app).draft.gap > start.gap);
        }
    }
    Ok(())
}

#[test]
fn allow_only_supports_an_empty_track_then_inserting_and_removing_its_last_key() -> Result<()> {
    let ctx = Context::default();
    let mut app = setup(&ctx)?;
    click(&ctx, &mut app, "交会与避让");
    click(&ctx, &mut app, "允许交叠");
    // Front is clear but these two rings overlap throughout the side view.
    // A local exception must not exempt the rest of the timeline.
    let request = state(&app).draft.clone();
    let (partial, _) = solver::plan(&app.doc, "pair", &request)?;
    assert_eq!(partial["before"]["views"][0]["mean"], 0.);
    assert!(partial["before"]["views"][1]["mean"].as_f64().unwrap() > 0.);
    assert!(partial["after"]["score"].as_f64() < partial["before"]["score"].as_f64());
    let rule = &mut app
        .ride
        .component
        .encounter
        .state
        .as_mut()
        .unwrap()
        .draft
        .rules[0];
    rule.start = 0;
    rule.end = 47;
    click(&ctx, &mut app, "试算避让");
    wait(&ctx, &mut app);
    let trial = state(&app).visible().expect("放行规则应能单独采用");
    assert_eq!(trial.doc["components"][0]["encounter"]["tracks"], json!({}));
    click(&ctx, &mut app, "采用修正");
    let before = app.snapshot.clone();
    click(&ctx, &mut app, "修正轨道");
    assert!(state(&app).edit_frames);
    click(&ctx, &mut app, "交会时间条");
    let tick = app.tick;
    assert_ne!(tick, 24);
    click(&ctx, &mut app, "记录修正帧");
    assert_eq!(
        app.doc["components"][0]["encounter"]["tracks"]["east"][0]["tick"],
        tick
    );
    let keyed = app.snapshot.clone();
    click(&ctx, &mut app, "删除修正帧");
    assert_eq!(app.snapshot, before);
    app.history(true);
    assert_eq!(app.snapshot, keyed);
    Ok(())
}
