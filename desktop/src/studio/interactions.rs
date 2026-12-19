use super::{animation::Preset, *};
use egui::{
    Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, ViewportCommand, ViewportEvent,
    ViewportId,
};

fn draw(app: &mut Studio, ctx: &Context, events: Vec<Event>, close: bool) -> Vec<ViewportCommand> {
    let mut raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280., 800.))),
        events,
        ..Default::default()
    };
    if close {
        raw.viewports
            .get_mut(&ViewportId::ROOT)
            .unwrap()
            .events
            .push(ViewportEvent::Close);
    }
    ctx.run(raw, |ctx| app.draw(ctx))
        .viewport_output
        .remove(&ViewportId::ROOT)
        .unwrap()
        .commands
}
fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}
fn key(key: egui::Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn scrubbing_animated_tracks_and_switching_tabs_is_read_only() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    for (src, index, ticks) in [
        (GLYPH, 5, [23, 60, 82]),
        (BLOOM, 0, [5, 17, 55]),
        (BLOOM, 7, [5, 27, 83]),
    ] {
        app.load(src)?;
        app.selected = index;
        let doc = app.snapshot.clone();
        for t in ticks {
            app.jump(t);
            for tr in [
                Track::Translation,
                Track::Rotation,
                Track::Scale,
                Track::Color,
                Track::Radius,
                Track::Reveal,
                Track::Density,
                Track::Size,
            ] {
                app.show_animation(tr);
                draw(&mut app, &ctx, vec![], false);
                assert!(app.snapshot == doc, "edited {tr:?} at {t}");
            }
            for tab in [Tab::Home, Tab::Draw, Tab::Project, Tab::View] {
                app.choose_tab(tab);
                draw(&mut app, &ctx, vec![], false);
                assert!(app.snapshot == doc, "tab changed source at {t}");
            }
        }
        assert!(!app.dirty());
    }
    Ok(())
}
#[test]
fn pointer_retimes_key_without_crossing_neighbors_then_undo_and_escape() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(BLOOM)?;
    app.jump(2);
    for _ in 0..3 {
        draw(&mut app, &ctx, vec![], false);
    }
    let start = app.anim.markers[1];
    let to = app.anim.markers[2] + egui::vec2(30., 2.);
    let undo = app.undo.len();
    draw(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(start), button(start, true)],
        false,
    );
    assert_eq!(app.tick, 36);
    assert!(app.anim.drag.is_some());
    draw(&mut app, &ctx, vec![Event::PointerMoved(to)], false);
    draw(&mut app, &ctx, vec![button(to, false)], false);
    assert_eq!(app.tick, 79);
    assert_eq!(app.doc["emitters"][0]["reveal"]["keyframes"][1]["tick"], 79);
    assert_eq!(app.undo.len(), undo + 1);
    assert!(app.dirty());
    app.history(true);
    assert!(!app.dirty());
    draw(&mut app, &ctx, vec![], false);
    draw(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(start), button(start, true)],
        false,
    );
    draw(&mut app, &ctx, vec![Event::PointerMoved(to)], false);
    assert!(app.dirty());
    draw(
        &mut app,
        &ctx,
        vec![key(egui::Key::Escape, Modifiers::NONE)],
        false,
    );
    draw(&mut app, &ctx, vec![button(to, false)], false);
    assert!(!app.dirty());
    assert_eq!(app.tick, 36);
    Ok(())
}
#[test]
fn presets_are_editable_atomic_and_exportable() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(SIGIL)?;
    app.anim.range = [2, 61];
    app.apply_preset(Preset::Bloom);
    assert_eq!(app.effect.frame(0)?.len(), 0);
    assert_eq!(app.effect.frame(60)?.len(), 2403);
    assert!(app.effect.frame(32)?.len() < 2403);
    assert_eq!(
        pack::compile(&app.snapshot, "unfold")?.stats["particle_commands"],
        app.effect.counts.total
    );
    app.history(true);
    assert!(!app.dirty());
    app.selected = 5;
    app.apply_preset(Preset::Draw);
    let l = &mut app.doc["emitters"][5];
    assert_eq!(l["reveal_mode"], "sequential");
    assert_eq!(Track::Reveal.keys(l)[0]["tick"], 4);
    assert_eq!(Track::Reveal.keys(l)[1]["tick"], 60);
    Track::Reveal.put(l, 32, json!(0.75), true);
    Track::Translation.put(l, 32, json!([0, 1, 0]), true);
    assert_eq!(Track::Translation.keys(l)[0]["value"], json!([0, 0, 0]));
    app.finish_edit();
    let bytes = source_bytes(&app.doc)?;
    let original = app.effect.frame(32)?;
    assert_eq!(original, Effect::parse(&bytes)?.frame(32)?);
    assert_eq!(
        original.iter().filter(|s| s.emitter == "runes").count(),
        288
    );
    app.history(true);
    app.history(true);
    assert!(!app.dirty());
    Ok(())
}
#[test]
fn close_asks_only_on_change_cancellation_and_failed_save_preserve_work() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.running = false;
    for _ in 0..3 {
        draw(&mut app, &ctx, vec![], false);
    }
    assert!(!draw(&mut app, &ctx, vec![], true).contains(&ViewportCommand::CancelClose));
    app.density(false);
    assert!(draw(&mut app, &ctx, vec![], true).contains(&ViewportCommand::CancelClose));
    assert!(matches!(app.pending, Some(Pending::Exit)));
    draw(
        &mut app,
        &ctx,
        vec![key(egui::Key::Escape, Modifiers::NONE)],
        false,
    );
    assert!(app.pending.is_none() && !app.allow_close && app.dirty());
    app.history(true);
    assert!(!app.dirty());
    app.history(false);
    let bytes = app.snapshot.clone();
    let dir = crate::studio::test_directory("close-test")?;
    app.root = dir.join("blocked");
    fs::write(&app.root, b"file")?;
    draw(&mut app, &ctx, vec![], true);
    app.resolve(&ctx, true);
    assert!(app.pending.is_some() && !app.allow_close && app.save_error.is_some());
    assert!(bytes == app.snapshot);
    app.root = dir.clone();
    let output = ctx.run(Default::default(), |ctx| app.resolve(ctx, true));
    assert!(
        output.viewport_output[&ViewportId::ROOT]
            .commands
            .contains(&ViewportCommand::Close)
    );
    assert!(app.allow_close && !app.dirty());
    let saved: Value = serde_json::from_slice(&fs::read(dir.join("projects/wisp-001.mcfx.json"))?)?;
    assert_eq!(saved, app.doc);
    fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn loading_another_effect_waits_for_discard_and_export_does_not_clear_later_changes() -> Result<()>
{
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.density(false);
    app.request(Pending::Document(BLOOM.to_owned()));
    assert_eq!(app.doc["id"], "wisp");
    app.resolve(&ctx, false);
    assert_eq!(app.doc["id"], "bloom");
    assert!(!app.dirty());
    app.density(false);
    let (tx, rx) = std::sync::mpsc::channel();
    app.exported = Some(app.snapshot.clone());
    app.exporting = Some(rx);
    app.density(false);
    assert!(draw(&mut app, &ctx, vec![], true).contains(&ViewportCommand::CancelClose));
    tx.send(Ok("已导出".into()))?;
    draw(&mut app, &ctx, vec![], false);
    assert!(!app.allow_close && app.dirty());
    app.resolve(&ctx, false);
    assert!(app.allow_close);
    Ok(())
}

#[test]
fn project_prompt_saves_animated_source_and_detects_external_changes() -> Result<()> {
    let dir = crate::studio::test_directory("animated-save")?;
    fs::create_dir_all(dir.join("src/demo"))?;
    fs::write(
        dir.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        dir.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"description":"demo","pack_format":81}}"#,
    )?;
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.connect(&dir)?;
    app.load(BLOOM)?;
    app.jump(12);
    draw(
        &mut app,
        &ctx,
        vec![key(egui::Key::K, Modifiers::NONE)],
        false,
    );
    assert!(app.dirty() && Track::Reveal.key(&app.doc["emitters"][0], 12).is_ok());
    let baseline = app.snapshot.clone();
    app.request(Pending::Document(GLYPH.to_vec()));
    app.resolve(&ctx, true);
    assert_eq!(app.doc["id"], "glyph");
    assert!(!app.dirty());
    app.read_effect("bloom")?;
    assert!(app.snapshot == baseline && !app.dirty());
    app.workspace.id = "next".to_string();
    assert!(app.dirty());
    app.workspace.id = "bloom".to_string();
    app.density(false);
    fs::write(dir.join("content/mcfx/bloom.mcfx.json"), BLOOM)?;
    app.request(Pending::Exit);
    app.resolve(&ctx, true);
    assert!(app.dirty() && app.save_error.is_some() && !app.allow_close);
    assert_eq!(fs::read(dir.join("content/mcfx/bloom.mcfx.json"))?, BLOOM);
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn sheet_pointer_moves_group_keys_windows_and_undo_as_one() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(ORRERY)?;
    app.jump(44);
    for _ in 0..3 {
        draw(&mut app, &ctx, vec![], false);
    }
    let row = app
        .arrange
        .rows
        .iter()
        .find(|(n, _)| *n == Node::Group(0))
        .unwrap()
        .1;
    let origin = row.left() + 210.;
    // The timeline extends under the floating scrollbar.
    let at = |t: f32| {
        egui::pos2(
            origin + (1280. - 310. - 8. - 22. - origin) * t / 99.,
            row.center().y,
        )
    };
    let undo = app.undo.len();
    let press = |app: &mut Studio, p: Pos2| {
        draw(
            app,
            &ctx,
            vec![Event::PointerMoved(p), button(p, true)],
            false,
        );
        assert!(app.arrange.slide.is_some());
    };
    let stop = |app: &mut Studio, p: Pos2| {
        draw(
            app,
            &ctx,
            vec![Event::PointerMoved(p), button(p, false)],
            false,
        );
        assert!(app.arrange.slide.is_none());
    };
    press(&mut app, at(42.));
    draw(&mut app, &ctx, vec![Event::PointerMoved(at(58.))], false);
    stop(&mut app, at(63.));
    assert_eq!(
        app.doc["groups"][0]["transform"]["rotation_deg"]["keyframes"][0]["tick"],
        14
    );
    assert_eq!(
        app.doc["groups"][0]["transform"]["scale"]["keyframes"][0]["tick"],
        14
    );
    assert_eq!(app.doc["emitters"][2]["schedule"]["end_tick"], 100);
    assert_eq!(app.doc["emitters"][0]["schedule"]["start_tick"], 0);
    assert_eq!(app.doc["emitters"][5]["schedule"]["end_tick"], 96);
    assert_eq!(app.undo.len(), undo + 1);
    app.history(true);
    assert!(!app.dirty());
    draw(&mut app, &ctx, vec![], false);
    press(&mut app, at(28.));
    stop(&mut app, at(34.));
    assert_eq!(Track::Rotation.keys(&app.doc["groups"][0])[1]["tick"], 34);
    assert_eq!(Track::Scale.keys(&app.doc["groups"][0])[1]["tick"], 24);
    app.history(true);
    draw(&mut app, &ctx, vec![], false);
    press(&mut app, at(44.));
    draw(&mut app, &ctx, vec![Event::PointerMoved(at(47.))], false);
    assert!(app.dirty());
    draw(
        &mut app,
        &ctx,
        vec![key(egui::Key::Escape, Modifiers::NONE)],
        false,
    );
    stop(&mut app, at(47.));
    assert!(!app.dirty());
    Ok(())
}
#[test]
fn group_and_whole_curve_inspector_can_key_and_reopen() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(ORRERY)?;
    for n in [Node::Whole, Node::Group(1)] {
        app.focus_node(n);
        app.arrange.sheet = false;
        app.jump(37);
        for tr in [Track::Translation, Track::Rotation, Track::Scale] {
            app.show_animation(tr);
            draw(&mut app, &ctx, vec![], false);
            assert!(!app.dirty());
            draw(
                &mut app,
                &ctx,
                vec![key(egui::Key::K, Modifiers::NONE)],
                false,
            );
            assert!(tr.key(n.get(&app.doc), 37).is_ok());
            let source = source_bytes(&app.doc)?;
            assert_eq!(Effect::parse(&source)?.frame(38)?, app.effect.frame(38)?);
            app.history(true);
            assert!(!app.dirty());
        }
    }
    Ok(())
}

#[test]
fn wheel_marquee_on_scrolled_sheet_and_curve_leave_source_untouched() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(ORRERY)?;
    app.jump(28);
    app.tools.boxing = true;
    for _ in 0..3 {
        draw(&mut app, &ctx, vec![], false);
    }
    let find = |app: &Studio, n, t| {
        app.tools
            .hits
            .iter()
            .find(|((node, tr, tick), _)| *node == n && *tr == Track::Rotation && *tick == t)
            .unwrap()
            .1
    };
    let start = find(&app, Node::Group(0), 28);
    draw(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(start),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: egui::vec2(0., 1.),
                modifiers: Modifiers::CTRL,
            },
        ],
        false,
    );
    assert!(app.tools.view.len() < 100);
    let a = find(&app, Node::Group(0), 28) - egui::vec2(3., 7.);
    let b = find(&app, Node::Group(1), 34) + egui::vec2(3., 7.);
    let drag = |app: &mut Studio, a: Pos2, b: Pos2| {
        draw(
            app,
            &ctx,
            vec![Event::PointerMoved(a), button(a, true)],
            false,
        );
        draw(app, &ctx, vec![Event::PointerMoved(b)], false);
        assert!(app.arrange.slide.is_none() && app.anim.drag.is_none());
        draw(app, &ctx, vec![button(b, false)], false);
    };
    drag(&mut app, a, b);
    assert!(
        app.tools
            .selected
            .contains(&(Node::Group(0), Track::Rotation, 28))
    );
    assert!(
        app.tools
            .selected
            .contains(&(Node::Group(1), Track::Rotation, 34))
    );
    assert!(!app.dirty());
    app.arrange.sheet = false;
    draw(&mut app, &ctx, vec![], false);
    draw(&mut app, &ctx, vec![], false);
    let p = find(&app, Node::Group(0), 28);
    drag(&mut app, p - egui::vec2(9., 9.), p + egui::vec2(9., 9.));
    assert_eq!(app.tools.selected.len(), 1);
    assert!(
        app.tools
            .selected
            .contains(&(Node::Group(0), Track::Rotation, 28))
    );
    assert!(!app.dirty());
    Ok(())
}
#[test]
fn render_mode_blocks_edits_restores_camera_and_still_guards_exit() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(BURST)?;
    app.choose_tab(Tab::Animate);
    app.density(false);
    app.jump(16);
    let snapshot = app.snapshot.clone();
    let yaw = app.camera.yaw;
    draw(
        &mut app,
        &ctx,
        vec![key(egui::Key::F6, Modifiers::NONE)],
        false,
    );
    assert!(app.render.is_some());
    app.camera.yaw += 1.;
    app.jump(2);
    draw(
        &mut app,
        &ctx,
        vec![
            key(egui::Key::K, Modifiers::NONE),
            key(egui::Key::Z, Modifiers::COMMAND),
        ],
        false,
    );
    assert_eq!(app.snapshot, snapshot);
    let commands = draw(&mut app, &ctx, vec![], true);
    assert!(commands.contains(&ViewportCommand::CancelClose));
    assert!(matches!(app.pending, Some(Pending::Exit)));
    app.pending = None;
    draw(
        &mut app,
        &ctx,
        vec![key(egui::Key::Escape, Modifiers::NONE)],
        false,
    );
    assert_eq!((app.camera.yaw, app.tick), (yaw, 16));
    assert!(app.render.is_none() && app.dirty());
    assert_eq!(app.snapshot, snapshot);
    Ok(())
}

#[test]
fn load_chart_seeks_peak_and_refreshes_after_source_edit() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(BURST)?;
    app.tools.load = true;
    app.tools.metric = 2;
    for _ in 0..3 {
        draw(&mut app, &ctx, vec![], false);
    }
    let (plot, peak) = app.tools.chart.unwrap();
    let click = |app: &mut Studio, p| {
        draw(
            app,
            &ctx,
            vec![Event::PointerMoved(p), button(p, true)],
            false,
        );
        draw(app, &ctx, vec![button(p, false)], false);
    };
    click(&mut app, peak.center());
    assert_eq!(app.tick, 18);
    assert_eq!(app.effect.busiest(18), Some(("spark", 128)));
    click(&mut app, plot.center());
    assert!(app.tick.abs_diff(50) <= 1);
    assert!(!app.dirty());
    app.doc["emitters"][3]["enabled"] = json!(false);
    app.finish_edit();
    assert_eq!(app.effect.busiest(18), Some(("wave", 112)));
    assert_eq!(app.effect.load_profile().unwrap()[18].requested, 156);
    app.history(true);
    assert_eq!(app.effect.load_profile().unwrap()[18].requested, 284);
    Ok(())
}

#[test]
fn field_timeline_only_retimes_its_own_keys_and_can_undo() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(ABYSS)?;
    let saved = app.snapshot.clone();
    let layers = app.doc["emitters"].clone();
    for _ in 0..3 {
        draw(&mut app, &ctx, vec![], false);
    }
    assert_eq!(app.anim.markers.len(), 6);
    let start = app.anim.markers[1];
    let to = app.anim.markers[2] + egui::vec2(20., 0.);
    draw(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(start), button(start, true)],
        false,
    );
    assert_eq!(app.tick, 22);
    draw(&mut app, &ctx, vec![Event::PointerMoved(to)], false);
    draw(&mut app, &ctx, vec![button(to, false)], false);
    assert_eq!(app.tick, 69);
    assert_eq!(app.doc["fields"][0]["strength"]["keyframes"][1]["tick"], 69);
    assert!(app.doc["emitters"] == layers);
    app.history(true);
    assert!(app.snapshot == saved);
    Ok(())
}
#[test]
fn inspecting_age_fields_and_layer_load_keeps_document_clean() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(ABYSS)?;
    let saved = app.snapshot.clone();
    app.choose_tab(Tab::Life);
    for i in 0..dynamics::LIFE.len() {
        app.dynamics.age = i as u32 * 20;
        app.dynamics.life_track = i;
        draw(&mut app, &ctx, vec![], false);
        assert!(app.snapshot == saved);
    }
    app.choose_tab(Tab::Field);
    for i in 0..dynamics::fields(&app.doc).len() {
        app.dynamics.field = i;
        for j in 0..dynamics::FIELD.len() {
            app.dynamics.field_track = j;
            draw(&mut app, &ctx, vec![], false);
            assert!(app.snapshot == saved);
        }
    }
    app.tools.load = true;
    app.tools.layers = true;
    for i in 0..4 {
        app.tools.metric = i;
        app.tools.solo = i % 2 == 1;
        draw(&mut app, &ctx, vec![], false);
    }
    assert!(app.snapshot == saved && !app.dirty());
    app.load(RING)?;
    let ring = app.snapshot.clone();
    app.choose_tab(Tab::Life);
    app.toggle_life();
    assert!(app.life_active());
    assert_eq!(app.doc["emitters"][0]["emission"]["mode"], "hybrid");
    app.history(true);
    assert!(app.snapshot == ring && !app.dirty());
    Ok(())
}

#[test]
fn budget_has_undo_exit_guard_and_independent_preview_controls() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(ABYSS)?;
    app.choose_tab(Tab::Budget);
    let doc = app.snapshot.clone();
    app.preset_abyss();
    assert!(app.dirty());
    assert_eq!(app.effect.frame(76)?.len(), 420);
    let policy = app.perf.policy.clone();
    draw(&mut app, &ctx, vec![], true);
    assert!(matches!(app.pending, Some(Pending::Exit)));
    app.pending = None;
    app.history(true);
    assert_eq!(app.effect.frame(76)?.len(), 698);
    assert!(!app.dirty());
    app.history(false);
    assert_eq!(app.perf.policy, policy);
    let dir = test_directory("quality")?;
    app.root = dir.clone();
    app.save_current(false)?;
    let file = dir.join("projects/abyss-001.mcfx.json");
    assert!(file.is_file());
    assert_eq!(Policy::beside(&file)?, policy);
    app.load_configured(&std::fs::read(&file)?, Policy::beside(&file)?)?;
    app.perf.instances = 4;
    app.perf.spacing = 40;
    app.perf.distance = 24;
    app.refresh_output();
    draw(&mut app, &ctx, vec![], false);
    assert!(!app.dirty() && app.snapshot == doc);
    assert_eq!(app.effect.frame(76)?.len(), 148);
    assert!(
        app.perf
            .forecast
            .as_ref()
            .unwrap()
            .after
            .iter()
            .all(|v| v.commands <= 4 * 148)
    );
    app.start_comparison(&ctx);
    draw(&mut app, &ctx, vec![], false);
    assert!(app.render.is_some());
    draw(
        &mut app,
        &ctx,
        vec![key(egui::Key::Escape, Modifiers::NONE)],
        false,
    );
    assert!(app.render.is_none() && !app.dirty());
    assert_eq!(app.tick, 62);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
