//! Replay only GUI input through the normal blank project and pack exporter.
use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "yue74",
        "墨境 · 跃鲤",
        &["跃鲤起笔", "金尾双鳍", "鱼跃成弧", "入水生波"],
    ),
    ("yi74", "墨境 · 一跃", &["一跃起笔", "鱼跃成弧", "落水余波"]),
    ("line74", "断线重连", &["一笔起线", "断线重连"]),
    ("dash74", "疾笔留形", &["一笔起线", "疾笔留形"]),
    ("share74", "主次分明", &["一笔起线", "主次分明"]),
    ("fish_a", "点睛 · 衡锋原版", &[]),
    ("fish_b", "点睛 · 屏幕采样", &["屏幕描尾"]),
    ("fish_c", "点睛 · 智能补笔", &["鱼尾补笔"]),
];

#[test]
fn gui_only_from_blank_leap74() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec![];
        if id.starts_with("fish_") {
            recipe.push("骨架");
            recipe.extend_from_slice(BRUSH_STEPS[0].2);
        }
        recipe.extend(["形状", "书写笔"]);
        if id.starts_with("fish_") {
            recipe.extend_from_slice(PEN_LESSONS[4].2);
            recipe.extend(["运动补偿", "鱼尾随势", "鱼尾衡锋"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

#[test]
fn leap74_welcome_shortcuts_open_editable_strokes_at_the_lesson_tick() -> Result<()> {
    for (label, id, tick) in [
        ("墨境 · 跃鲤", "yue74", 164),
        ("一跃", "yi74", 164),
        ("断线重连", "line74", 96),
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
fn leap74_screen_lesson_opens_the_inspector_without_altering_the_document() -> Result<()> {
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
        assert_eq!(visible, id != "fish_a", "{id}");
    }
    Ok(())
}

#[test]
fn leap74_fish_branches_only_edit_the_named_tail_setting() -> Result<()> {
    let previous: Value = serde_json::from_slice(flow::builtin_bytes("edge_c")?)?;
    for &(id, title, _) in &LESSONS[5..] {
        let mut expected = previous.clone();
        expected["id"] = json!(id);
        expected["label"] = json!(title);
        for i in 4..=5 {
            let layer = &mut expected["emitters"][i];
            assert!(matches!(
                layer["id"].as_str(),
                Some("tail_high" | "tail_low")
            ));
            match id {
                "fish_a" => (),
                "fish_b" => {
                    layer["cadence"]["screen"] = json!({"profile":"screen","spacing_px":11})
                }
                "fish_c" => {
                    layer["cadence"]["screen"] =
                        json!({"profile":"repair","group":"fish","lend":0.1})
                }
                _ => unreachable!(),
            }
        }
        assert!(
            serde_json::to_vec_pretty(&expected)? == flow::builtin_bytes(id)?,
            "{id} 改动了鱼尾参数以外的内容"
        );
    }
    Ok(())
}
