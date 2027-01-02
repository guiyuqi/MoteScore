use super::*;
use anyhow::Context as _;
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

fn drag_with(ctx: &Context, app: &mut Studio, a: Pos2, b: Pos2, m: egui::Modifiers) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: m,
    };
    for events in [
        vec![Event::PointerMoved(a), button(a, true)],
        vec![Event::PointerMoved(a.lerp(b, 0.48))],
        vec![Event::PointerMoved(b)],
        vec![button(b, false)],
    ] {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                events,
                modifiers: m,
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
    }
}
fn master(ctx: &Context, tab: &str) -> Result<Studio> {
    let mut app = Studio::start(ctx)?;
    app.demo_frame(tab, 122)?;
    for _ in 0..3 {
        draw(ctx, &mut app, vec![]);
    }
    Ok(app)
}
#[test]
fn marquee_drag_duplicate_and_remove_as_one_action() -> Result<()> {
    use egui::{Key, Modifiers as M};
    let ctx = Context::default();
    let mut app = master(&ctx, "time")?;
    drag_with(&ctx, &mut app, pos2(635., 570.), pos2(312., 610.), M::NONE);
    let f = app.workflow.as_ref().unwrap();
    assert_eq!(f.selection().into_iter().collect::<Vec<_>>(), [0, 1]);
    assert!(f.undo.is_empty());
    let original = f.doc.clone();
    drag_with(&ctx, &mut app, pos2(350., 602.), pos2(384., 602.), M::NONE);
    let f = app.workflow.as_ref().unwrap();
    assert_eq!((f.doc.clips[0].start, f.doc.clips[1].start), (10, 22));
    assert_eq!(f.undo.len(), 1);
    press(&ctx, &mut app, Key::D, M::CTRL);
    let f = app.workflow.as_ref().unwrap();
    assert_eq!(f.doc.clips.len(), 8);
    assert_eq!((f.doc.clips[6].start, f.doc.clips[7].start), (122, 134));
    assert_eq!(f.selection().len(), 2);
    press(&ctx, &mut app, Key::Delete, M::NONE);
    let f = app.workflow.as_mut().unwrap();
    assert_eq!(f.doc.clips.len(), 6);
    assert_eq!(f.undo.len(), 3);
    for _ in 0..3 {
        f.history(true);
    }
    assert_eq!(f.doc, original);
    f.select(0, M::NONE);
    f.select(2, M::SHIFT);
    f.select(1, M::CTRL);
    assert_eq!(f.selection().into_iter().collect::<Vec<_>>(), [0, 2]);
    f.select(1, M::NONE);
    draw(&ctx, &mut app, vec![]);
    drag_with(&ctx, &mut app, pos2(350., 602.), pos2(384., 602.), M::ALT);
    let f = app.workflow.as_ref().unwrap();
    assert_eq!(f.doc.clips.len(), 7);
    assert_eq!((f.doc.clips[1].start, f.doc.clips[6].start), (12, 22));
    assert_eq!(f.undo.len(), 1);
    Ok(())
}
#[test]
fn loop_ruler_wraps_and_never_edits_the_document() -> Result<()> {
    let ctx = Context::default();
    let mut app = master(&ctx, "time")?;
    let original = app.workflow.as_ref().unwrap().doc.clone();
    drag_with(
        &ctx,
        &mut app,
        pos2(500., 543.),
        pos2(210., 543.),
        egui::Modifiers::SHIFT,
    );
    let f = app.workflow.as_mut().unwrap();
    let [a, b] = f.interval().context("ruler did not select interval")?;
    assert_eq!([a, b], [9, 95]);
    f.tick = b - 1;
    f.play();
    f.advance_scene(1);
    assert_eq!(f.tick, a);
    f.toggle_render();
    f.advance_scene(2 * (b - a) + 4);
    assert_eq!(f.tick, a + 4);
    f.toggle_render();
    f.move_to(Step::Review);
    assert!(f.interval().is_none());
    f.move_to(Step::Time);
    assert_eq!(f.interval(), Some([a, b]));
    press(&ctx, &mut app, egui::Key::L, Default::default());
    let f = app.workflow.as_ref().unwrap();
    assert!(f.interval().is_none());
    assert!(f.undo.is_empty());
    assert_eq!(f.doc, original);
    Ok(())
}
#[test]
fn sculpted_petal_returns_to_arrangement_and_can_be_undone() -> Result<()> {
    let ctx = Context::default();
    let mut app = master(&ctx, "time")?;
    let f = app.workflow.as_mut().unwrap();
    let source = builtin("petal_s")?;
    let len = source.duration();
    let old = source.digest.clone();
    let mut doc = Scene::empty("petal_s");
    doc.duration_ticks = len;
    doc.clips.push(Clip::new("petal_s", len));
    f.reset(
        doc,
        Library::from([("petal_s".into(), source.into())]),
        Step::Time,
    );
    f.stop(89);
    app.enter_pattern()?;
    assert!(app.sculpting());
    assert_eq!(app.tick, 89);
    app.surface_key(false);
    app.leave_pattern(true)?;
    let f = app.workflow.as_mut().unwrap();
    assert_eq!(f.tick, 89);
    assert_ne!(f.lib["petal_s"].digest, old);
    let edited = Effect::parse(&f.lib["petal_s"].bytes)?;
    assert_eq!(edited.surface("silk_0").unwrap().settings.keys[4].tick, 89);
    f.history(true);
    assert_eq!(f.lib["petal_s"].digest, old);
    Ok(())
}
#[test]
fn double_click_origin_edit_preserves_context_history_and_save() -> Result<()> {
    let ctx = Context::default();
    let root = test_directory("pattern-roundtrip")?;
    let mut app = master(&ctx, "astral")?;
    let f = app.workflow.as_mut().unwrap();
    f.root = root.clone();
    f.camera.yaw = 0.61;
    f.batch.range = Some([50, 148]);
    f.batch.looping = true;
    let old = f.lib["dial"].digest.clone();
    let doc = f.doc.clone();
    assert!(!f.dirty());
    let point = pos2(529., 596.);
    click_at(&ctx, &mut app, point, egui::PointerButton::Primary);
    let t = app.workflow.as_ref().unwrap().tick;
    click_at(&ctx, &mut app, point, egui::PointerButton::Primary);
    assert!(app.parent.is_some());
    assert_eq!(app.doc["id"], "dial");
    assert_eq!(app.tick, t);
    assert!(app.undo.is_empty());
    app.doc["emitters"][0]["source"]["settings"]["radius"]["const"] = json!(3.23);
    app.finish_edit();
    assert!(app.dirty());
    app.save_button(false);
    draw(&ctx, &mut app, vec![]);
    let f = app.workflow.as_mut().context("did not resume scene")?;
    assert_eq!(
        (f.tick, f.camera.yaw, f.interval(), f.lab.panel),
        (t, 0.61, Some([50, 148]), 3)
    );
    assert_eq!(f.doc, doc);
    assert!(f.dirty());
    assert_ne!(f.lib["dial"].digest, old);
    f.history(true);
    assert_eq!(f.lib["dial"].digest, old);
    assert!(!f.dirty());
    f.history(false);
    assert!(f.dirty());
    let new = f.lib["dial"].digest.clone();
    f.save()?;
    assert!(!f.dirty());
    f.open(&root.join("scenes/astral-001/astral.scene.json"))?;
    assert_eq!(f.lib["dial"].digest, new);
    app.enter_pattern()?;
    app.doc["parameters"]["radius"]["maximum"] = json!(1.5);
    app.finish_edit();
    assert!(app.leave_pattern(true).is_err());
    assert!(app.parent.is_some());
    app.leave_pattern(false)?;
    assert_eq!(app.workflow.unwrap().lib["dial"].digest, new);
    fs::remove_dir_all(root)?;
    Ok(())
}
#[test]
fn source_project_rechecks_other_scenes_and_external_revisions() -> Result<()> {
    let dir = test_directory("pattern-project")?;
    fs::create_dir_all(dir.join("src/demo"))?;
    fs::write(
        dir.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        dir.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut p = Project::open(&dir)?;
    let src = builtin("dial")?;
    p.save("dial", &src.bytes, None)?;
    let mut doc = Scene::empty("main");
    doc.clips.push(Clip::new("dial", 120));
    p.save_scene(&doc, None)?;
    doc.id = "other".into();
    doc.clips[0].automation = serde_json::from_value(json!({"radius":{"value":5}}))?;
    p.save_scene(&doc, None)?;
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(Some(dir.join("content/mcfx-scenes/main.scene.json")))?;
    app.enter_pattern()?;
    app.doc["parameters"]["radius"]["maximum"] = json!(3.);
    app.finish_edit();
    assert!(app.leave_pattern(true).is_err());
    assert_eq!(p.read("dial")?, src.bytes);
    app.doc["parameters"]["radius"]["maximum"] = json!(5.5);
    app.finish_edit();
    app.leave_pattern(true)?;
    let bytes = p.read("dial")?;
    assert_eq!(app.workflow.as_ref().unwrap().lib["dial"].bytes, bytes);
    app.enter_pattern()?;
    app.doc["label"] = json!("edit");
    app.finish_edit();
    let changed = [&bytes[..], b"\n"].concat();
    fs::write(dir.join("content/mcfx/dial.mcfx.json"), &changed)?;
    assert!(app.leave_pattern(true).is_err());
    assert_eq!(p.read("dial")?, changed);
    app.leave_pattern(false)?;
    fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn automation_graph_pointer_and_keyboard_share_one_track() -> Result<()> {
    use mcfx::automation::Control;
    let ctx = Context::default();
    let mut app = master(&ctx, "astral")?;
    let original = app.workflow.as_ref().unwrap().doc.clone();
    drag_with(
        &ctx,
        &mut app,
        pos2(274., 533.),
        pos2(292., 559.),
        Default::default(),
    );
    let f = app.workflow.as_mut().unwrap();
    assert_eq!(f.undo.len(), 1);
    let k = f.doc.clips[0].automation[&Control::Radius].keys[1];
    assert_eq!(k.tick, 40);
    assert!(k.value < 1.2);
    f.history(true);
    assert_eq!(f.doc, original);
    f.stop(118);
    press(&ctx, &mut app, egui::Key::K, Default::default());
    let f = app.workflow.as_mut().unwrap();
    assert!(
        f.doc.clips[0].automation[&Control::Radius]
            .keys
            .iter()
            .any(|k| k.tick == 118)
    );
    Ok(())
}

#[test]
fn live_controls_hold_jump_and_cleanup_are_preview_only() -> Result<()> {
    let ctx = Context::default();
    let mut app = master(&ctx, "verdict")?;
    let f = app.workflow.as_mut().unwrap();
    let original = f.doc.clone();
    f.launch(None, 0);
    f.advance_trial(520);
    assert_eq!(f.tick, 40);
    assert_eq!(f.stage.history.front().unwrap().elapsed, 520);
    f.play();
    assert!(!f.running);
    f.play();
    assert!(f.running);
    f.jump(240);
    f.advance_trial(64);
    assert!(f.stage.ended);
    assert_eq!(f.tick, 303);
    assert!(!f.running);
    f.launch(Some("long".into()), 0);
    f.advance_trial(310);
    let cursor = f.stage.history.front().unwrap();
    assert_eq!(
        (
            cursor.elapsed,
            cursor.pos,
            cursor.values[0],
            cursor.values[1]
        ),
        (310, 70, 3, 1)
    );
    f.advance_trial(230);
    assert!(f.stage.ended);
    assert_eq!(f.tick, 239);
    assert_eq!(f.doc, original);
    assert!(!f.dirty());
    f.stop(140);
    assert!(f.stage.history.is_empty());
    Ok(())
}
#[test]
fn drag_stage_boundary_without_retiming_clips() -> Result<()> {
    let ctx = Context::default();
    let mut app = master(&ctx, "verdict")?;
    let initial = app.workflow.as_ref().unwrap().doc.clone();
    drag_with(
        &ctx,
        &mut app,
        pos2(275., 571.),
        pos2(295., 571.),
        Default::default(),
    );
    let flow = app.workflow.as_mut().unwrap();
    assert!((47..=49).contains(&flow.doc.runtime.stages[1].start));
    assert_eq!(flow.doc.clips, initial.clips);
    assert_eq!(flow.doc.runtime.hooks, initial.runtime.hooks);
    flow.history(true);
    assert_eq!(flow.doc, initial);
    Ok(())
}

#[test]
fn motion41_pattern_roundtrip_compares_raw_files_and_resolved_behavior_revisions() -> Result<()> {
    let dir = test_directory("pattern-behavior")?;
    fs::create_dir_all(dir.join("src/demo"))?;
    fs::write(
        dir.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        dir.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut p = Project::open(&dir)?;
    let mut d: serde_json::Value = serde_json::from_slice(REED)?;
    let stream = &mut d["emitters"][0]["emission"];
    let mut shared = json!({"id":"current","format":"mcfx-behavior-v1","label":"长河","behaviors":stream["behaviors"]});
    let old = p.save_behavior(&shared, None)?;
    stream["behavior_link"] = json!({"id":"current","base":shared["behaviors"]});
    p.save("reed", &serde_json::to_vec_pretty(&d)?, None)?;
    let mut doc = Scene::empty("main");
    doc.duration_ticks = 184;
    doc.clips.push(Clip::new("reed", 184));
    p.save_scene(&doc, None)?;
    let mut app = Studio::start(&Context::default())?;
    app.workflow(Some(dir.join("content/mcfx-scenes/main.scene.json")))?;
    app.enter_pattern()?;
    assert!(app.workspace.project.is_some());
    app.doc["emitters"][0]["emission"]["behaviors"][3]["width"] = json!(0.71);
    app.finish_edit();
    app.leave_pattern(true)?;
    let a = p.raw_effect("reed")?;
    assert_eq!(
        app.workflow.as_ref().unwrap().lib["reed"].bytes,
        p.read("reed")?
    );
    app.enter_pattern()?;
    app.doc["label"] = json!("local edit");
    app.finish_edit();
    shared["behaviors"][3]["target"] = json!([0.1, 3., 1.]);
    p.save_behavior(&shared, Some(&old))?;
    assert!(app.leave_pattern(true).is_err());
    assert_eq!(p.raw_effect("reed")?, a);
    app.leave_pattern(false)?;
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn tempo42_shelf_entries_match_their_embedded_sources() {
    let mut ids = std::collections::HashSet::new();
    for &(id, title, bytes) in BUILTINS {
        assert!(ids.insert(id), "duplicate built-in {id}");
        if super::super::mirror_preview(id).is_some() {
            assert!(
                (1..=7).contains(&id.len())
                    && id
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'),
                "built-in {id} must fit the Studio name field and fx namespace"
            );
        }
        let doc: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        assert_eq!(doc["id"], id);
        if matches!(
            id,
            "skim93"
                | "touch93"
                | "tap93"
                | "pair93"
                | "chime93"
                | "yz93_a"
                | "yz93_b"
                | "yz93_c"
                | "wing92"
                | "split92"
                | "arc92"
                | "fork92"
                | "join92"
                | "sy92_a"
                | "sy92_b"
                | "sy92_c"
                | "swal91"
                | "pass91"
                | "yield91"
                | "ring91"
                | "meet91"
                | "gy91_a"
                | "gy91_b"
                | "gy91_c"
                | "flock90"
                | "solo90"
                | "boat90"
                | "line90"
                | "gust90"
                | "hc90_a"
                | "hc90_b"
                | "hc90_c"
                | "bloom89"
                | "bud89"
                | "light89"
                | "open89"
                | "wave89"
                | "pf89_a"
                | "pf89_b"
                | "pf89_c"
                | "puff88"
                | "tuft88"
                | "ink88"
                | "lamp88"
                | "bend88"
                | "hl88_a"
                | "hl88_b"
                | "hl88_c"
                | "hall87"
                | "gust87"
                | "air87"
                | "fade87"
                | "relay87"
                | "chm87_a"
                | "chm87_b"
                | "chm87_c"
                | "bell86"
                | "tone86"
                | "drive86"
                | "tempo86"
                | "share86"
                | "shw86_a"
                | "shw86_b"
                | "shw86_c"
                | "rain85"
                | "drop85"
                | "chime85"
                | "trio85"
                | "pace85"
                | "dew85_a"
                | "dew85_b"
                | "dew85_c"
                | "pearl84"
                | "skip84"
                | "tip84"
                | "three84"
                | "heft84"
                | "win84_a"
                | "win84_b"
                | "win84_c"
                | "skiff83"
                | "dip83"
                | "join83"
                | "flap83"
                | "pond83"
                | "fly83_a"
                | "fly83_b"
                | "fly83_c"
                | "ferry82"
                | "mote82"
                | "glow82"
                | "warm82"
                | "touch82"
                | "den82_a"
                | "den82_b"
                | "den82_c"
                | "lamp81"
                | "wick81"
                | "pool81"
                | "hues81"
                | "gaze81"
                | "qiu81_a"
                | "qiu81_b"
                | "qiu81_c"
                | "maple80"
                | "red80"
                | "link80"
                | "vein80"
                | "relay80"
                | "ju80_a"
                | "ju80_b"
                | "ju80_c"
                | "frost79"
                | "petal79"
                | "pin79"
                | "touch79"
                | "tint79"
                | "lu79_a"
                | "lu79_b"
                | "lu79_c"
                | "snow78"
                | "ear78"
                | "sync78"
                | "wave78"
                | "shed78"
                | "zhu78_a"
                | "zhu78_b"
                | "zhu78_c"
                | "reed77"
                | "sprig77"
                | "bend77"
                | "trio77"
                | "drift77"
                | "liu77_a"
                | "liu77_b"
                | "liu77_c"
                | "willow"
                | "twig76"
                | "slow76"
                | "turn76"
                | "lend76"
                | "liu_a"
                | "liu_b"
                | "liu_c"
                | "kite75"
                | "silk75"
                | "line75"
                | "pair75"
                | "blank75"
                | "fin_a"
                | "fin_b"
                | "fin_c"
                | "yue74"
                | "yi74"
                | "line74"
                | "dash74"
                | "share74"
                | "fish_a"
                | "fish_b"
                | "fish_c"
                | "hui73"
                | "hua73"
                | "thin73"
                | "tip73"
                | "loan73"
                | "edge_a"
                | "edge_b"
                | "edge_c"
                | "yan72"
                | "lue72"
                | "dash72"
                | "flick72"
                | "pace72"
                | "swift_a"
                | "swift_b"
                | "swift_c"
                | "xing71"
                | "lv71"
                | "lan_a"
                | "lan_b"
                | "lan_c"
                | "join71"
                | "gap71"
                | "edge71"
                | "rush_b"
                | "rush_c"
                | "lan70"
                | "ye70"
                | "dian_a"
                | "dian_b"
                | "dian_c"
                | "line70"
                | "press70"
                | "light70"
                | "dian69"
                | "bai69"
                | "koi_a"
                | "koi_b"
                | "koi_c"
                | "red69"
                | "tri69"
                | "mist69"
                | "moon69"
                | "koi68"
                | "solo68"
                | "flow_a"
                | "flow_b"
                | "flow_c"
                | "ember68"
                | "trace68"
                | "cross68"
                | "flow67"
                | "pass67"
                | "deng_a"
                | "deng_b"
                | "deng_c"
                | "line67"
                | "queue67"
                | "meet67"
                | "deng66"
                | "dual66"
                | "bin_a"
                | "bin_b"
                | "bin_c"
                | "bank66"
                | "ring66"
                | "depth66"
                | "bin65"
                | "duo65"
                | "hua_a"
                | "hua_b"
                | "hua_c"
                | "late65"
                | "pair65"
                | "space65"
                | "hua64"
                | "chu64"
                | "lot_a"
                | "lot_b"
                | "lot_c"
                | "ripple6"
                | "star64"
                | "petal64"
                | "slian"
                | "yiban"
                | "pour_a"
                | "pour_b"
                | "pour_c"
                | "ring63"
                | "mark63"
                | "silk63"
                | "tingzhu"
                | "yiqing"
                | "slip_a"
                | "slip_b"
                | "slip_c"
                | "edge62"
                | "spin62"
                | "flow62"
                | "yanyu"
                | "yudi"
                | "pond_a"
                | "pond_b"
                | "pond_c"
                | "wall61"
                | "slip61"
                | "leaf61"
                | "dianbo"
                | "yidi"
                | "xy_a"
                | "xy_b"
                | "xy_c"
                | "spark60"
                | "rain60"
                | "veil60"
                | "xianyue"
                | "yuebai"
                | "mingzhu"
                | "mz_a"
                | "mz_b"
                | "lamp59"
                | "stars59"
                | "bird59"
                | "huifeng"
                | "breeze"
                | "orbs"
                | "orbs_a"
                | "orbs_b"
                | "wind58"
                | "leaf58"
                | "pull58"
                | "yuyu"
                | "shuyu"
                | "beads"
                | "beads_a"
                | "beads_b"
                | "pop57"
                | "ember57"
                | "edge57"
                | "luoyu"
                | "yiling"
                | "tuzhu"
                | "tuzhu_a"
                | "tuzhu_b"
                | "liuyu"
                | "yihen"
                | "orb"
                | "orb_a"
                | "orb_b"
                | "luan"
                | "suling"
                | "whelp"
                | "whelp_a"
                | "whelp_b"
                | "crane"
                | "egret"
                | "glance"
                | "glanceb"
                | "coil"
                | "brush"
                | "tide"
                | "tide_r"
                | "dragon"
                | "inkline"
                | "carp"
                | "carp_n"
                | "jin_p"
                | "bai_p"
                | "wake_p"
                | "jin"
                | "bai"
                | "wake"
                | "shoal"
                | "koi"
                | "nectar"
                | "starlet"
                | "eddy"
                | "aroma"
                | "rain"
                | "twinkle"
                | "scent"
                | "meteor"
                | "vesper"
                | "zephyr"
                | "ever"
                | "six"
                | "gleam"
                | "aster"
                | "bow"
                | "pearl"
                | "crown"
                | "lune"
                | "dew"
                | "tempo"
                | "even"
                | "line"
                | "chime"
                | "river"
                | "reed"
                | "home"
                | "drift"
        ) {
            assert_eq!(doc["label"], title);
        }
    }
}
