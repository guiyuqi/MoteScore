use super::super::encounter::tests::{click, draw, pointer, setup};
use super::*;
use egui::{Context, Event};
use std::time::{Duration, Instant};

fn wait(ctx: &Context, app: &mut Studio) {
    let start = Instant::now();
    while app.ride.component.trail.job.is_some() {
        assert!(start.elapsed() < Duration::from_secs(45));
        std::thread::sleep(Duration::from_millis(5));
        draw(ctx, app, vec![]);
    }
    let d = &app.ride.component.trail;
    assert!(d.report().is_some(), "{}", d.status);
}

#[test]
fn narrow_trail_inspect_manual_apply_then_undo() -> Result<()> {
    let ctx = Context::default();
    let mut app = setup(&ctx)?;
    let original = app.snapshot.clone();
    for title in ["余辉检查", "互换", "分析此刻"] {
        click(&ctx, &mut app, title);
    }
    wait(&ctx, &mut app);
    assert_eq!(
        app.ride.component.trail.report().unwrap()["focus"]["member"],
        "pair"
    );
    assert_eq!(app.snapshot, original);
    click(&ctx, &mut app, "局部手调");
    click(&ctx, &mut app, "预览手调");
    wait(&ctx, &mut app);
    assert!(app.trail_effect().is_some());
    click(&ctx, &mut app, "余辉工程稿");
    assert!(app.trail_effect().is_none());
    click(&ctx, &mut app, "余辉修正稿");
    assert_eq!(app.snapshot, original);
    click(&ctx, &mut app, "采用局部修正");
    assert_eq!(app.doc["components"][0]["nudges"][0]["member"], "pair");
    app.history(true);
    assert_eq!(app.snapshot, original);
    Ok(())
}

#[test]
fn moving_history_window_discards_the_preview_not_the_document() -> Result<()> {
    let ctx = Context::default();
    let mut app = setup(&ctx)?;
    let original = app.snapshot.clone();
    for title in ["余辉检查", "分析此刻"] {
        click(&ctx, &mut app, title);
    }
    wait(&ctx, &mut app);
    let rect = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "余辉时间条"))))
        .unwrap();
    let p = rect.left_top() + vec2(76. + (rect.width() - 84.) * 12. / 47., 27.);
    let q = p - vec2(55., 0.);
    draw(
        &ctx,
        &mut app,
        vec![Event::PointerMoved(p), pointer(p, true)],
    );
    draw(&ctx, &mut app, vec![Event::PointerMoved(q)]);
    draw(&ctx, &mut app, vec![pointer(q, false)]);
    let d = &app.ride.component.trail;
    assert!(d.q.start < 12);
    assert!(d.review.is_none());
    assert_eq!(original, app.snapshot);
    Ok(())
}
