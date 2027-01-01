use super::*;
use crate::studio::test_directory;
use egui::{Event, PointerButton, Pos2, RawInput, Rect, vec2};
use std::fs;

fn setup() -> Result<Studio> {
    let mut app = Studio::fresh()?;
    app.load(include_bytes!("../../../../../examples/pearl84.mcfx.json"))?;
    let clip = Clip {
        id: "pool".into(),
        events: vec!["splash".into(), "foam".into()],
        ..Default::default()
    };
    ensure!(app.ride_apply(vec![Edit::Clip { clip }]));
    app.ride.events = true;
    app.ride.page = Page::Clips;
    app.ride.cue = 0;
    app.ride.instance = "k183".into();
    app.jump(183);
    Ok(app)
}

#[test]
fn clip85_source_binding_and_cue_keep_layers_together() -> Result<()> {
    let mut app = setup()?;
    let orig = app.snapshot.clone();
    let mut cue: Response = serde_json::from_value(app.doc["responses"][0].clone())?;
    cue.socket.as_mut().unwrap().offset[1] = 0.2;
    cue.level = 1.03;
    cue.delay = 6;
    cue.repeat.as_mut().unwrap().every = 2;
    ensure!(app.ride_apply(vec![Edit::Link {
        response: Box::new(cue)
    }]));
    for key in ["socket", "level"] {
        assert_eq!(app.doc["responses"][0][key], app.doc["responses"][1][key]);
    }
    assert_eq!(app.doc["responses"][1]["repeat"]["every"], 2);
    assert_eq!(app.doc["responses"][1]["delay"], 2);
    assert_eq!(app.doc["responses"][0]["delay"], 6);
    assert!(app.effect.ride_plan.instances.is_empty());
    app.history(true);
    assert_eq!(app.snapshot, orig);
    Ok(())
}
fn button(p: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}
#[test]
fn clip85_group_and_child_bars_respect_contact_time_and_undo() -> Result<()> {
    let mut app = setup()?;
    let orig = app.snapshot.clone();
    let ctx = egui::Context::default();
    let frame = |app: &mut Studio, events: Vec<Event>| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 390.))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.ride_lane(ui, 190., 320));
            },
        );
    };
    app.ride.rack.expanded = true;
    frame(&mut app, vec![]);
    frame(&mut app, vec![]);
    let rect = app.ride.lane_rect.unwrap();
    let slip = |app: &mut Studio, row: u32, from: u32, to: u32| {
        let x = |t| {
            Pos2::new(
                app.tools.view.x(t, rect.left() + 71., rect.width() - 87.),
                rect.top() + rect.height() * (row as f32 + 0.5) / 5.,
            )
        };
        let (p, q) = (x(from), x(to));
        let before = app.snapshot.clone();
        frame(app, vec![Event::PointerMoved(p), button(p, true)]);
        frame(app, vec![Event::PointerMoved(q)]);
        assert_eq!(app.snapshot, before);
        frame(app, vec![button(q, false)]);
    };
    let times = |app: &Studio| {
        app.effect
            .ride_plan
            .instances
            .iter()
            .filter(|h| h.key == "k183")
            .map(|h| (h.contact.tick, h.start))
            .collect::<Vec<_>>()
    };
    // The last visible tick of the second group is 183 + 72. The handle
    // stretches only this occurrence; neither contact nor layer delay moves.
    slip(&mut app, 1, 255, 263);
    assert_eq!(times(&app), vec![(183, 183), (183, 185)]);
    let c = app.current_clip().unwrap();
    assert_eq!(c.time_overrides.len(), 1);
    assert!((c.time_overrides["k183"] - 80. / 72.).abs() < 1e-6);
    app.history(true);
    assert_eq!(app.snapshot, orig);
    slip(&mut app, 1, 194, 200);
    assert_eq!(times(&app), vec![(183, 189), (183, 191)]);
    slip(&mut app, 2, 194, 200);
    assert_eq!(times(&app), vec![(183, 195), (183, 191)]);
    app.history(true);
    app.history(true);
    assert_eq!(app.snapshot, orig);
    Ok(())
}
#[test]
fn clip85_open_all_panels_keeps_doc_unchanged() -> Result<()> {
    let mut app = setup()?;
    let original = app.doc.clone();
    let ctx = egui::Context::default();
    for (page, scope) in [
        (Page::Clips, Scope::Group),
        (Page::Clips, Scope::Source),
        (Page::Clips, Scope::Layers),
        (Page::Clips, Scope::Shelf),
        (Page::Rhythm, Scope::Group),
    ] {
        app.ride.page = page;
        app.ride.rack.scope = scope;
        for _ in 0..2 {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(284., 860.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        app.ride_header(ui);
                        app.ride_inspector(ui, 320);
                    });
                },
            );
        }
        assert_eq!(app.doc, original);
    }
    Ok(())
}
#[test]
fn clip85_project_preview_and_drop_are_undoable() -> Result<()> {
    let mut app = setup()?;
    let root = test_directory("clip85-drop")?;
    fs::create_dir_all(root.join("src/demo"))?;
    fs::write(
        root.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        root.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    app.workspace.project = Some(mcfx::project::Project::open(&root)?);
    shelf::exercise_asset(&mut app, &root)?;
    fs::remove_dir_all(root)?;
    Ok(())
}
