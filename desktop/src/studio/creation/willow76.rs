//! Replay only GUI input through the normal blank project and pack exporter.
use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "willow",
        "墨境 · 风柳",
        &["风柳起枝", "写垂丝", "点金叶", "风起叶落"],
    ),
    (
        "twig76",
        "墨境 · 柳梢",
        &["柳梢起枝", "写垂丝", "点金叶", "风起叶落"],
    ),
    ("slow76", "徐行", &["一笔起线", "徐行"]),
    ("turn76", "折返", &["一笔起线", "折返"]),
    ("lend76", "借墨有度", &["一笔起线", "借墨有度"]),
    ("liu_a", "点睛 · 守形", &[]),
    ("liu_b", "点睛 · 匀锋", &["鱼尾匀锋"]),
    ("liu_c", "点睛 · 行笔", &["鱼尾行笔"]),
];

#[test]
fn gui_only_from_blank_willow76() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec![];
        if id.starts_with("liu_") {
            recipe.push("骨架");
            recipe.extend_from_slice(BRUSH_STEPS[0].2);
        }
        recipe.extend(["形状", "书写笔"]);
        if id.starts_with("liu_") {
            recipe.extend_from_slice(PEN_LESSONS[4].2);
            recipe.extend(["运动补偿", "鱼尾随势", "鱼尾衡锋", "鱼尾补笔", "鱼尾守形"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

#[test]
fn willow76_welcome_shortcuts_open_editable_strokes_at_the_lesson_tick() -> Result<()> {
    for (label, id, tick) in [
        ("墨境 · 风柳", "willow", 164),
        ("柳梢", "twig76", 164),
        ("徐行", "slow76", 96),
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
        r.open_older_example(label);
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
fn willow76_screen_lesson_opens_the_inspector_without_altering_the_document() -> Result<()> {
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
