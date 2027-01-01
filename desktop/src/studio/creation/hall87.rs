use super::*;

const STUDIES: &[(&str, &str, &[&str])] = &[
    (
        "hall87",
        "墨境 · 风过长廊",
        &["勾檐悬铃", "系笺引风", "风至铃响"],
    ),
    (
        "gust87",
        "墨境 · 一阵风",
        &["一枝垂铃", "系笺引风", "风至铃响"],
    ),
    ("air87", "呼吸微光", &["一笔起线", "呼吸微光"]),
    ("fade87", "一触渐隐", &["一笔起线", "一触渐隐"]),
    ("relay87", "层层传递", &["一笔起线", "层层传递"]),
    ("chm87_a", "风铃 · 原作", &[]),
    ("chm87_b", "风铃 · 余音", &["浅金余音"]),
    ("chm87_c", "风铃 · 共鸣", &["浅金余音", "廊下共鸣"]),
];

#[test]
fn gui_only_from_blank_hall87() -> Result<()> {
    for &(id, title, steps) in STUDIES {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("chm87_") {
            recipe.extend(["风铃悬竹", "悬舌系笺", "金声回荡"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}
// Both layers of this free study come from the standard clip builder.
// The first receives the brightness envelope, both receive the shared width.
#[test]
fn gui_only_from_blank_free_hall87() -> Result<()> {
    use super::free_ride::{draw_pair, save_and_reopen, shortcut};

    let mut s = draw_pair("free87", "回光", [[-18., -56.], [15., 52.]])?;
    let hits = &s.app.effect.ride_plan.instances;
    ensure!(hits.len() == 2 && hits[0].key == hits[1].key);
    let t = hits[0].contact.tick + 6;
    let snapshot = |app: &Studio| -> Result<Vec<_>> {
        Ok(app
            .effect
            .frame(t)?
            .into_iter()
            .map(|p| (p.position, p.dust.color))
            .collect())
    };
    let initial = snapshot(&s.app)?;
    ensure!(initial.len() == 36);
    for title in ["调制", "新建调制", "使用包络", "加入绑定"] {
        s.click(title);
    }
    s.draw(vec![]);
    let track = &s.app.doc["modulators"][0];
    ensure!(track["id"] == "mod1" && track["shape"] == "envelope" && track["clock"] == "local");
    let b = &track["bindings"];
    ensure!(b[0]["layer"] == s.app.doc["emitters"][0]["id"] && b[0]["channel"] == "light");
    ensure!(b[1]["clip"] == s.app.doc["response_clips"][0]["id"] && b[1]["channel"] == "width");
    let crest = snapshot(&s.app)?;
    let before = s.app.snapshot.clone();
    s.click("反向输出");
    s.draw(vec![]);
    ensure!(s.app.doc["modulators"][0]["invert"] == true);
    let inverted = snapshot(&s.app)?;
    ensure!(crest.len() == 36 && inverted.len() == 36 && initial != inverted);
    for (i, row) in s.app.doc["emitters"].as_array().unwrap().iter().enumerate() {
        let id = row["id"].as_str().unwrap();
        let mut changed = (false, false);
        for (j, p) in s
            .app
            .effect
            .frame(t)?
            .iter()
            .enumerate()
            .filter(|(_, p)| p.emitter == id)
        {
            changed.0 |= p.position != crest[j].0;
            changed.1 |= p.dust.color != crest[j].1;
        }
        ensure!(
            changed == (true, i == 0),
            "调制无效 · 第 {} 层 {changed:?}",
            i + 1
        );
    }
    let after = s.app.snapshot.clone();
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == before && snapshot(&s.app)? == crest);
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == after && snapshot(&s.app)? == inverted);
    let reopened = save_and_reopen(s, "free87")?;
    ensure!(snapshot(&reopened)? == inverted);
    Ok(())
}

#[test]
fn hall87_home_and_compact_menu_open_saved_work_unchanged() -> Result<()> {
    for (name, id, category) in [
        ("墨境 · 风过长廊", "hall87", ""),
        ("一阵风", "gust87", ""),
        ("呼吸微光", "air87", ""),
        ("层层传递", "relay87", "共享参数与调制"),
        ("风铃 · 原作", "chm87_a", "风铃对照"),
        ("风铃 · 共鸣", "chm87_c", "风铃对照"),
    ] {
        let ctx = Context::default();
        let mut app = Studio::start(&ctx)?;
        app.workflow(None)?;
        let mut s = Session {
            app,
            ctx,
            time: 0.,
            log: vec![],
        };
        if !category.is_empty() {
            s.ctx
                .data_mut(|d| d.insert_temp(egui::Id::new("creation.viewport"), vec2(1190., 750.)));
            s.open_older_example("更多习作…");
            s.click(category);
        }
        s.click(name);
        s.draw(vec![]);
        assert_eq!(s.app.doc["id"], id);
        assert!(s.app.ride_open());
        assert_eq!(s.app.modulating(), id != "chm87_a");
        assert_eq!(s.app.tick, pen_preview(id).unwrap());
        assert!(!s.app.dirty());
        assert_eq!(
            s.app.doc,
            serde_json::from_slice::<Value>(flow::builtin_bytes(id)?)?
        );
    }
    Ok(())
}

// Drag only the two handles drawn by the modulation overlay. Compare the
// resolved signal to tolerate serialization of implicit default fields.
#[test]
fn hall87_viewport_cancel_move_and_turn_preserve_the_signal_curve() -> Result<()> {
    use super::free_ride::shortcut;
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut s = Session {
        app,
        ctx,
        time: 0.,
        log: vec![],
    };
    s.click("墨境 · 风过长廊");
    s.draw(vec![]);
    ensure!(s.app.modulating() && !s.app.dirty());
    for rotate in [false, true] {
        let initial = s.app.effect.ride_plan.modulators[0].clone();
        let before = s.app.snapshot.clone();
        let world = std::array::from_fn(|i| {
            (initial.origin[i]
                + if rotate {
                    2. * initial.direction[i]
                } else {
                    0.
                }) as f32
        });
        let rect = s.app.editor.rect.context("未显示风源")?;
        let p = s.app.physics_camera().project(rect, world).0;
        let q = p + if rotate {
            vec2(3., -28.)
        } else {
            vec2(14., -6.)
        };
        ensure!(rect.contains(p) && rect.contains(q));
        for cancel in [true, false] {
            s.draw(vec![Event::PointerMoved(p)]);
            s.draw(vec![down(p, true)]);
            s.draw(vec![Event::PointerMoved(q)]);
            ensure!(s.app.snapshot == before);
            if cancel {
                shortcut(&mut s, egui::Key::Escape, false);
            }
            s.draw(vec![down(q, false)]);
            s.draw(vec![]);
            if cancel {
                ensure!(
                    s.app.snapshot == before && s.app.modulating(),
                    "Esc 应只取消当前拖动"
                );
            }
        }
        let m = &s.app.effect.ride_plan.modulators[0];
        let mut expected = initial.clone();
        if rotate {
            ensure!(
                m.direction != initial.direction,
                "风向没有改变 · {}",
                s.app.message
            );
            expected.direction = m.direction;
        } else {
            ensure!(
                m.origin != initial.origin,
                "风源没有移动 · {}",
                s.app.message
            );
            expected.origin = m.origin;
        }
        assert_eq!(m, &expected);
        let after = s.app.snapshot.clone();
        shortcut(&mut s, egui::Key::Z, true);
        ensure!(s.app.snapshot == before);
        shortcut(&mut s, egui::Key::Y, true);
        ensure!(s.app.snapshot == after);
        assert_eq!(s.app.effect.ride_plan.modulators[0], expected);
    }
    Ok(())
}
