use super::*;
use egui::{Context, Event};

fn draw(ctx: &Context, app: &mut Studio, events: Vec<Event>) {
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
            events,
            ..Default::default()
        },
        |ctx| app.draw(ctx),
    );
}
fn gesture(tab: &str, a: Pos2, b: Pos2) -> Result<Flow> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.demo_frame(tab, 84)?;
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    for _ in 0..3 {
        draw(&ctx, &mut app, vec![])
    }
    draw(
        &ctx,
        &mut app,
        vec![Event::PointerMoved(a), button(a, true)],
    );
    draw(&ctx, &mut app, vec![Event::PointerMoved(a.lerp(b, 0.5))]);
    draw(&ctx, &mut app, vec![Event::PointerMoved(b)]);
    draw(&ctx, &mut app, vec![button(b, false)]);
    let mut flow = app.workflow.unwrap();
    assert!(flow.error.is_none(), "{:?}", flow.error);
    flow.doc.validate(&flow.lib)?;
    assert_eq!(flow.undo.len(), 1, "{tab} must commit a single undo step");
    flow.history(true);
    assert_eq!(
        flow.doc,
        Scene::parse(if tab.starts_with("twin") {
            TWINS[0]
        } else {
            SKY
        })?
    );
    flow.history(false);
    Ok(flow)
}

#[test]
fn timeline_move_trim_and_drop() -> Result<()> {
    let f = gesture("time", pos2(350., 602.), pos2(384., 602.))?;
    let c = &f.doc.clips[1];
    assert_eq!((c.start, c.window), (22, None));
    let f = gesture("time", pos2(219., 602.), pos2(253., 602.))?;
    let c = &f.doc.clips[1];
    assert_eq!((c.start, c.first, c.length), (22, 10, 90));
    let f = gesture("library", pos2(1080., 210.), pos2(313., 602.))?;
    assert_eq!(f.doc.clips.len(), 7);
    let c = &f.doc.clips[6];
    assert_eq!((c.effect.as_str(), c.start), ("bloom", 40));
    Ok(())
}
#[test]
fn axis_handle_and_stagger_apply() -> Result<()> {
    let f = gesture("place", pos2(485., 217.), pos2(485., 180.))?;
    let c = &f.doc.clips[1];
    assert_eq!([c.offset[0], c.offset[2]], [0., -0.6]);
    assert!(c.offset[1] > 2.8);
    let p = pos2(1008., 460.);
    let f = gesture("review", p, p)?;
    assert_eq!(
        f.doc.clips.iter().map(|c| c.start).collect::<Vec<_>>(),
        [0, 17, 34, 42, 147, 170]
    );
    Ok(())
}

#[test]
fn lesson_to_portable_scene() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    let dir = super::super::test_directory("lesson")?;
    app.root = dir.clone();
    app.begin_lesson()?;
    app.carry_to_scene()?;
    let f = app.workflow.as_mut().unwrap();
    assert!(f.dirty());
    assert_eq!(f.doc.clips[0].effect, "halo");
    f.save()?;
    assert!(!f.dirty());
    let first = dir.join("scenes/halo_scene-001/halo_scene.scene.json");
    let saved = f.doc.clone();
    f.add("glyph")?;
    f.save()?;
    f.open(&first)?;
    assert_eq!(f.doc, saved);
    f.doc.validate(&f.lib)?;
    assert!(dir.join("scenes/halo_scene-002/glyph.mcfx.json").is_file());
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn project_lesson_save_guard_reopen_and_disconnect() -> Result<()> {
    let dir = super::super::test_directory("scene-project")?;
    fs::create_dir_all(dir.join("src/demo"))?;
    fs::write(
        dir.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        dir.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.root = dir.join("MCFX");
    app.connect(&dir)?;
    app.begin_lesson()?;
    app.carry_to_scene()?;
    let f = app.workflow.as_mut().unwrap();
    f.action(Action::Home);
    assert!(matches!(f.pending, Some(Action::Home)));
    f.pending = None;
    f.export(true)?;
    let msg = f.job.take().unwrap().recv()??;
    assert!(msg.contains("demo:mcfx/scenes/halo_scene/spawn"));
    let scene = dir.join("content/mcfx-scenes/halo_scene.scene.json");
    f.open(&scene)?;
    assert_eq!(f.doc.clips.len(), 1);
    let effect = dir.join("content/mcfx/halo.mcfx.json");
    fs::write(&effect, [&fs::read(&effect)?[..], b"\n"].concat())?;
    assert!(f.save().is_err());
    f.action(Action::Home);
    f.project = None;
    f.action(Action::Editor);
    draw(&ctx, &mut app, vec![]);
    assert!(app.workspace.project.is_none());
    assert!(app.workspace.opened.is_none());
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn skyfall_render_has_room_for_the_impact_and_rewind() -> Result<()> {
    let doc = Scene::parse(SKY)?;
    let lib = doc.load(builtin)?;
    let mut sim = Simulation::default();
    let mut counts = vec![];
    for t in 0..doc.duration_ticks {
        sim.scene(&doc, &lib, t, 8.)?;
        assert!(!sim.limited, "preview truncated at tick {t}");
        counts.push(sim.count());
    }
    for t in [170, 80, 147, 219, 84] {
        sim.scene(&doc, &lib, t, 8.)?;
        assert_eq!(sim.count(), counts[t as usize]);
        assert!(!sim.limited, "direct seek truncated at tick {t}");
    }
    Ok(())
}

#[test]
fn budget_and_observer_are_one_step_edits() -> Result<()> {
    let p = pos2(1090., 460.);
    let f = gesture("twinreview", p, p)?;
    assert_eq!(f.doc.clips, Scene::parse(TWINS[2])?.clips);
    assert!(f.lab.plan.is_none());
    let view = gesture("twinviews", pos2(449., 409.), pos2(495., 390.))?;
    assert_eq!(view.lab.selected_view, 1);
    assert_ne!(
        view.doc.budget.observers[0],
        Scene::parse(TWINS[0])?.budget.observers[0]
    );
    assert!(view.lab.plan.is_none());
    Ok(())
}

#[test]
fn triplet_is_saved_as_three_independent_sources() -> Result<()> {
    let dir = std::env::temp_dir().join(format!(
        "mcfx-triplet-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&dir)?;
    let mut f = Flow::start(dir.clone(), None)?;
    f.twins(0)?;
    f.set_plan(lab::Proposal::new(&f.doc, &f.lib)?);
    f.save_triplet()?;
    assert_eq!(f.doc, Scene::parse(TWINS[0])?);
    for (i, suffix) in ["raw", "shift", "smart"].iter().enumerate() {
        let id = format!("twins_{suffix}");
        let root = dir.join("scenes").join(format!("{id}-001"));
        let doc = Scene::parse(&fs::read(root.join(format!("{id}.scene.json")))?)?;
        assert_eq!(doc.clips, Scene::parse(TWINS[i])?.clips);
        doc.load(|id| Source::read(&root, id))?;
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn split_and_chain_keep_source_time_and_mix_overlaps() -> Result<()> {
    let mut f = Flow::start(std::env::temp_dir(), None)?;
    f.reset(Scene::empty("main"), Library::new(), Step::Time);
    f.add("fall")?;
    let original = f.doc.clone();
    f.stop(9);
    f.splice(None, true)?;
    for t in 0..24 {
        assert_eq!(
            original.frame(&f.lib, t, Some(0.))?,
            f.doc.frame(&f.lib, t, Some(0.))?
        );
    }
    f.splice(None, false)?;
    f.splice(Some("burst"), false)?;
    assert_eq!(f.doc.clips[2].first, 9);
    assert_eq!(f.doc.clips[3].start, 39);
    assert_eq!(patterns::lanes(&f.doc), vec![vec![0, 1, 2, 3]]);
    f.doc.clips[2].start = 9;
    assert_eq!(patterns::lanes(&f.doc), vec![vec![0, 1, 3], vec![2]]);
    assert_eq!(
        f.doc.frame(&f.lib, 11, Some(0.))?.len(),
        2 * original.frame(&f.lib, 11, Some(0.))?.len()
    );
    f.doc.validate(&f.lib)?;
    Ok(())
}

fn click_at(ctx: &Context, app: &mut Studio, pos: Pos2, button: egui::PointerButton) {
    for pressed in [true, false] {
        draw(
            ctx,
            app,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
}
fn press(ctx: &Context, app: &mut Studio, key: egui::Key, modifiers: egui::Modifiers) {
    for pressed in [true, false] {
        draw(
            ctx,
            app,
            vec![Event::Key {
                key,
                pressed,
                repeat: false,
                modifiers,
                physical_key: None,
            }],
        );
    }
}
#[test]
fn arrangement_shelf_drops_on_exact_track_and_header() -> Result<()> {
    let a = pos2(1100., 195.);
    let f = gesture("time", a, pos2(645., 602.))?;
    assert_eq!(f.doc.clips[6].effect, "bloom");
    assert_eq!(f.doc.clips[6].start, 137);
    assert_ne!(f.doc.clips[6].lane, 0);
    assert_eq!(f.doc.clips[1].lane, f.doc.clips[6].lane);
    assert_eq!(patterns::lanes(&f.doc)[1], vec![1, 6]);
    let f = gesture("time", a, pos2(95., 602.))?;
    assert_eq!(f.doc.clips[6].start, 112);
    assert_eq!(f.doc.clips[1].lane, f.doc.clips[6].lane);
    let f = gesture("time", pos2(350., 602.), pos2(350., 632.))?;
    assert_ne!(f.doc.clips[1].lane, 0);
    assert_eq!(f.doc.clips[1].lane, f.doc.clips[2].lane);
    Ok(())
}
#[test]
fn real_lamp_clicks_mute_whole_lane_solo_and_restore() -> Result<()> {
    use egui::PointerButton::{Primary, Secondary};
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.demo_frame("patterns", 85)?;
    for _ in 0..3 {
        draw(&ctx, &mut app, vec![]);
    }
    let original = app.workflow.as_ref().unwrap().doc.clone();
    let state = |a: &Studio| {
        let f = a.workflow.as_ref().unwrap();
        f.listen
            .preview
            .as_ref()
            .unwrap_or(&f.doc)
            .clips
            .iter()
            .map(|c| c.enabled)
            .collect::<Vec<_>>()
    };
    let first = pos2(26., 573.);
    let second = pos2(26., 602.);
    click_at(&ctx, &mut app, first, Primary);
    assert_eq!(state(&app), [false, false, true, true, true, true]);
    click_at(&ctx, &mut app, second, Secondary);
    assert_eq!(state(&app), [false, false, true, true, false, false]);
    click_at(&ctx, &mut app, first, Secondary);
    assert_eq!(state(&app), [true, true, false, false, false, false]);
    press(&ctx, &mut app, egui::Key::F6, Default::default());
    assert!(app.workflow.as_ref().unwrap().render);
    press(&ctx, &mut app, egui::Key::Escape, Default::default());
    assert!(!app.workflow.as_ref().unwrap().render);
    assert_eq!(state(&app), [true, true, false, false, false, false]);
    click_at(&ctx, &mut app, first, Secondary);
    assert_eq!(state(&app), [false, false, true, true, true, true]);
    press(&ctx, &mut app, egui::Key::Escape, Default::default());
    assert_eq!(state(&app), vec![true; 6]);
    let f = app.workflow.unwrap();
    assert_eq!(original, f.doc);
    assert!(f.undo.is_empty());
    Ok(())
}
#[test]
fn scoped_wheel_and_keyboard_do_not_damage_text_edits() -> Result<()> {
    use egui::{Key, Modifiers, PointerButton::Primary};
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.demo_frame("time", 85)?;
    for _ in 0..3 {
        draw(&ctx, &mut app, vec![]);
    }
    let wheel = |a: &mut Studio, pos| {
        draw(
            &ctx,
            a,
            vec![
                Event::PointerMoved(pos),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: vec2(0., 1.),
                    modifiers: Modifiers::CTRL,
                },
            ],
        )
    };
    wheel(&mut app, pos2(400., 218.));
    assert_eq!(app.workflow.as_ref().unwrap().zoom, 1.);
    wheel(&mut app, pos2(552., 602.));
    let f = app.workflow.as_ref().unwrap();
    assert!(
        f.zoom > 1. && (f.pan + 110. / f.zoom - 110.).abs() < 0.01,
        "zoom={} pan={}",
        f.zoom,
        f.pan
    );
    click_at(&ctx, &mut app, pos2(1010., 160.), Primary);
    press(&ctx, &mut app, Key::Delete, Modifiers::NONE);
    assert_eq!(app.workflow.as_ref().unwrap().doc.clips.len(), 6);
    click_at(&ctx, &mut app, pos2(350., 625.), Primary);
    let id = app.workflow.as_ref().unwrap().selected;
    let before = app.workflow.as_ref().unwrap().doc.clone();
    press(&ctx, &mut app, Key::Delete, Modifiers::NONE);
    let f = app.workflow.as_mut().unwrap();
    assert_eq!(f.doc.clips.len(), 5);
    assert_ne!(f.doc.clips[id].effect, before.clips[id].effect);
    f.history(true);
    assert_eq!(f.doc, before);
    press(&ctx, &mut app, Key::D, Modifiers::CTRL);
    assert_eq!(app.workflow.as_ref().unwrap().doc.clips.len(), 7);
    Ok(())
}
#[test]
fn saved_pattern_versions_remain_distinct_and_portable() -> Result<()> {
    let root = test_directory("shelf")?;
    let mut doc: Value = serde_json::from_slice(BLOOM)?;
    for name in ["Morning", "Dusk"] {
        doc["label"] = json!(name);
        save_copy(&root.join("projects"), &doc, &Policy::default())?;
    }
    let mut f = Flow::start(root.clone(), None)?;
    f.reset(Scene::empty("local"), Library::new(), Step::Time);
    assert_eq!(f.copies.len(), 2);
    for copy in f.copies.clone() {
        f.add(&copy.id)?;
    }
    f.add("bloom")?;
    assert_eq!(f.lib.len(), 3);
    assert_ne!(f.doc.clips[0].effect, f.doc.clips[1].effect);
    f.save()?;
    let original = f.doc.clone();
    f.open(&root.join("scenes/local-001/local.scene.json"))?;
    assert_eq!(f.doc, original);
    f.doc.validate(&f.lib)?;
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn overlapping_clips_share_a_lamp_across_split_and_deletion() -> Result<()> {
    use egui::{Key, Modifiers, PointerButton::Primary};
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.demo_frame("time", 85)?;
    for _ in 0..3 {
        draw(&ctx, &mut app, vec![]);
    }
    click_at(&ctx, &mut app, pos2(26., 602.), Primary);
    let f = app.workflow.as_mut().unwrap();
    let before = f.doc.clone();
    f.insert_pattern("bloom", 50, Some(1))?;
    f.record(before, false);
    let lane = f.doc.clips[1].lane;
    assert_ne!(lane, 0);
    assert_eq!(f.doc.clips[6].lane, lane);
    assert_eq!(patterns::lanes(&f.doc).len(), 7);
    f.stop(60);
    press(&ctx, &mut app, Key::B, Modifiers::CTRL);
    let f = app.workflow.as_ref().unwrap();
    assert_eq!(f.doc.clips.len(), 8);
    let muted_count = |f: &Flow| {
        let preview = f.listen.preview.as_ref().unwrap();
        preview
            .clips
            .iter()
            .filter(|c| !c.enabled && c.lane == lane)
            .count()
    };
    assert_eq!(muted_count(f), 3);
    press(&ctx, &mut app, Key::Delete, Modifiers::NONE);
    let f = app.workflow.as_mut().unwrap();
    assert_eq!(muted_count(f), 2);
    assert!(f.doc.clips.iter().all(|c| c.enabled));
    f.move_to(Step::Review);
    assert!(f.listen.preview.is_none());
    assert!(!f.listen.active());
    Ok(())
}
