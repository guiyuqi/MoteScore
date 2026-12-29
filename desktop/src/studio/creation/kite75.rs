//! Replay only GUI input through the normal blank project and pack exporter.
use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "kite75",
        "墨境 · 纸鸢",
        &["纸鸢立骨", "描金双翼", "风中系绫", "翻飞散墨"],
    ),
    (
        "silk75",
        "墨境 · 牵丝",
        &["牵丝立骨", "描金双翼", "风中系绫", "翻飞散墨"],
    ),
    ("line75", "一线不断", &["一笔起线", "一线不断"]),
    ("pair75", "双翼齐展", &["一笔起线", "双翼齐展"]),
    ("blank75", "断墨留白", &["一笔起线", "断墨留白"]),
    ("fin_a", "点睛 · 智能补笔", &[]),
    ("fin_b", "点睛 · 连锋", &["鱼尾连锋"]),
    ("fin_c", "点睛 · 守形", &["鱼尾守形"]),
];

#[test]
fn gui_only_from_blank_kite75() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec![];
        if id.starts_with("fin_") {
            recipe.push("骨架");
            recipe.extend_from_slice(BRUSH_STEPS[0].2);
        }
        recipe.extend(["形状", "书写笔"]);
        if id.starts_with("fin_") {
            recipe.extend_from_slice(PEN_LESSONS[4].2);
            recipe.extend(["运动补偿", "鱼尾随势", "鱼尾衡锋", "鱼尾补笔"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

#[test]
fn kite75_welcome_shortcuts_open_editable_strokes_at_the_lesson_tick() -> Result<()> {
    for (label, id, tick) in [
        ("墨境 · 纸鸢", "kite75", 164),
        ("牵丝", "silk75", 164),
        ("一线不断", "line75", 96),
    ] {
        let ctx = Context::default();
        let mut app = Studio::start(&ctx)?;
        app.workflow(None)?;
        let mut r = Session {
            ctx,
            app,
            time: 0.,
            log: vec![],
        };
        r.click(label);
        r.draw(vec![]);
        assert_eq!(r.app.doc["id"], id);
        assert_eq!(r.app.tick, tick);
        assert!(r.app.pen_open() && !r.app.dirty());
        assert!(
            !r.app.effect.frame(tick)?.is_empty(),
            "{label} 的开场刻空白"
        );
    }
    Ok(())
}

#[test]
fn kite75_screen_lesson_opens_the_inspector_without_altering_the_document() -> Result<()> {
    for &(id, _, _) in LESSONS {
        let source = flow::builtin_bytes(id)?;
        let r = motion41_session(source)?;
        let layer = &r.app.doc["emitters"][r.app.selected];
        assert_eq!(r.app.tick, pen_preview(id).unwrap(), "{id}");
        assert_eq!(r.app.doc, serde_json::from_slice::<Value>(source)?);
        assert!(!r.app.dirty());
        assert!(
            r.app
                .effect
                .frame(r.app.tick)?
                .iter()
                .any(|p| layer["id"] == p.emitter),
            "{id} selected an inactive stroke"
        );
        let trial = egui::Id::new(("assembly", "试算补笔"));
        let visible = r.ctx.data(|d| d.get_temp::<Rect>(trial).is_some());
        assert!(visible, "{id}");
    }
    Ok(())
}

#[test]
fn kite75_branches_preserve_every_other_tail_setting() -> Result<()> {
    let previous: Value = serde_json::from_slice(flow::builtin_bytes("fish_c")?)?;
    for &(id, title, _) in &LESSONS[5..] {
        let mut expected = previous.clone();
        expected["id"] = json!(id);
        expected["label"] = json!(title);
        for i in 4..=5 {
            if id != "fin_a" {
                let screen = &mut expected["emitters"][i]["cadence"]["screen"];
                screen["continuity"] = json!(if id == "fin_b" { "balanced" } else { "contour" });
                screen["max_break_px"] = json!(120.);
            }
        }
        assert!(
            serde_json::to_vec_pretty(&expected)? == flow::builtin_bytes(id)?,
            "{id} 鱼尾对照改动越界"
        );
    }
    Ok(())
}
