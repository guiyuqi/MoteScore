use super::super::encounter::tests::{click, draw, pointer, setup};
use super::*;
use egui::{Context, Event};

fn water(ctx: &Context) -> Result<Studio> {
    let mut app = setup(ctx)?;
    app.doc["components"][0]["formation"] = json!({"clips":[{
        "id":"dive","members":["pair","east"],"start":0,"end":47,"matching":"fixed",
        "keys":[{"tick":0,"form":"line","offset":[0.,1.,0.]},{"tick":47,"form":"line","offset":[0.,-1.,0.]}]
    }]});
    app.finish_edit();
    app.jump(10);
    click(ctx, &mut app, "运动事件");
    click(ctx, &mut app, "触水");
    assert!(app.wake_open());
    assert_eq!(app.doc["components"][0]["wakes"][0]["kind"], "plane");
    Ok(app)
}
fn drag(ctx: &Context, app: &mut Studio, p: Pos2, delta: egui::Vec2) {
    let prior = app.snapshot.clone();
    draw(ctx, app, vec![Event::PointerMoved(p), pointer(p, true)]);
    draw(ctx, app, vec![Event::PointerMoved(p + delta)]);
    assert!(
        app.ride.component.wake.dragging(),
        "未拖动 {p:?} → {delta:?} / {:?}，当前时刻 {}，{}，{}",
        app.editor.rect,
        app.tick,
        app.wake_open(),
        app.message
    );
    assert_eq!(prior, app.snapshot);
    draw(ctx, app, vec![pointer(p + delta, false)]);
    draw(ctx, app, vec![]);
    assert_ne!(prior, app.snapshot);
}

#[test]
fn narrow_water_feedback_budget_and_history() -> Result<()> {
    let ctx = Context::default();
    let mut app = water(&ctx)?;
    let original = app.snapshot.clone();
    let peak = app.effect.counts.peak;
    let report = &app.ride.component.wake.report;
    assert_eq!(report["hits"].as_array().unwrap().len(), 2);
    assert!(tick(&report["emitted"]) > 0);
    click(&ctx, &mut app, "定位首响");
    assert_eq!(app.tick, 24);
    click(&ctx, &mut app, "运动事件反馈");
    click(&ctx, &mut app, "反馈星芒");
    assert_eq!(app.doc["components"][0]["wakes"][0]["pattern"], "star");
    click(&ctx, &mut app, "运动事件预算");
    assert_eq!(app.effect.counts.peak, peak);
    app.history(true);
    assert_eq!(app.snapshot, original);
    Ok(())
}
#[test]
fn water_socket_and_delay_drags_commit_only_once() -> Result<()> {
    let ctx = Context::default();
    let mut app = water(&ctx)?;
    let original = app.snapshot.clone();
    let rect = app.editor.rect.unwrap();
    let socket = project(
        app.physics_camera(),
        rect,
        plus(app.ride.component.wake.sockets[0].1, root(&app, app.tick)),
    )
    .0;
    drag(&ctx, &mut app, socket, vec2(16., 0.));
    assert_ne!(
        app.doc["components"][0]["wakes"][0]["socket"],
        json!([0., 0., 0.])
    );
    app.history(true);
    assert_eq!(app.snapshot, original);
    draw(&ctx, &mut app, vec![]);
    let at = point(&app.doc["components"][0]["wakes"][0]["center"]);
    let center = project(app.physics_camera(), rect, plus(at, root(&app, app.tick))).0;
    drag(&ctx, &mut app, center + vec2(-23., 8.), vec2(0., 9.));
    assert!(
        app.doc["components"][0]["wakes"][0]["center"][1]
            .as_f64()
            .unwrap()
            < 0.
    );
    app.history(true);
    assert_eq!(app.snapshot, original);
    draw(&ctx, &mut app, vec![]);
    let lane = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "运动事件时间条"))))
        .unwrap();
    let p = lane.left_top()
        + vec2(
            76. + (lane.width() - 84.) * 24. / 47.,
            18. + (lane.height() - 18.) * 2.5 / 3.,
        );
    drag(&ctx, &mut app, p, vec2(52., 0.));
    assert!(tick(&app.doc["components"][0]["wakes"][0]["delay"]) > 0);
    app.history(true);
    assert_eq!(app.snapshot, original);
    Ok(())
}
