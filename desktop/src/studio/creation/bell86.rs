use super::free_ride::{draw_pair, save_and_reopen, shortcut};
use super::*;

const STUDIES: &[(&str, &str, &[&str])] = &[
    (
        "bell86",
        "墨境 · 风铃",
        &["风铃悬竹", "悬舌系笺", "金声回荡"],
    ),
    (
        "tone86",
        "墨境 · 一声",
        &["一声勾铃", "悬舌系笺", "金声回荡"],
    ),
    ("drive86", "一参多用", &["一笔起线", "一参多用"]),
    ("tempo86", "轻重缓急", &["一笔起线", "轻重缓急"]),
    ("share86", "同源异形", &["一笔起线", "同源异形"]),
    ("shw86_a", "听雨 · 原作", &[]),
    ("shw86_b", "听雨 · 应势", &["应势赋色"]),
    ("shw86_c", "听雨 · 缓急", &["应势赋色", "缓急分声"]),
];

#[test]
fn gui_only_from_blank_bell86() -> Result<()> {
    for &(id, title, steps) in STUDIES {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("shw86_") {
            recipe.extend(["听雨荷叶", "斜雨入池", "映光溅玉"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

fn verify_pair(app: &Studio, value: f64) -> Result<()> {
    let hits = &app.effect.ride_plan.instances;
    ensure!(hits.len() == 2 && hits[0].key == hits[1].key);
    for h in hits {
        let v = h.motion.values.get("impact").context("缺少力度参数")?;
        ensure!((v - value).abs() < 1e-6, "力度 {v} 期望 {value}");
        ensure!(h.active && !h.clipped);
    }
    ensure!(hits[0].motion.scale == hits[1].motion.scale);
    ensure!((hits[0].motion.scale - (0.5 + value * 0.5)).abs() < 1e-6);
    Ok(())
}

// No ribbon study, example source or imported clip. The two curves, driver,
// per-impact override and round trip all originate in public Studio gestures.
#[test]
fn gui_only_from_blank_free_bell86() -> Result<()> {
    let mut s = draw_pair("free86", "双璧", [[12., -72.], [5., 65.]])?;
    s.click("参数");
    s.click("新建力度");
    s.draw(vec![]);
    verify_pair(&s.app, 1.)?;
    let source = s.app.snapshot.clone();
    let t = s.app.effect.ride_plan.instances[0].contact.tick;
    let old = s
        .app
        .effect
        .frame(t + 9)?
        .into_iter()
        .map(|p| p.position)
        .collect::<Vec<_>>();
    ensure!(old.len() == 36);
    s.click("本次加重");
    s.draw(vec![]);
    verify_pair(&s.app, 1.2)?;
    let revised = s.app.snapshot.clone();
    let now = s
        .app
        .effect
        .frame(t + 9)?
        .into_iter()
        .map(|p| p.position)
        .collect::<Vec<_>>();
    ensure!(old != now && now.len() == old.len());
    s.click("恢复联动");
    s.draw(vec![]);
    verify_pair(&s.app, 1.)?;
    s.click("本次加重");
    s.draw(vec![]);
    ensure!(s.app.snapshot == revised);
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == source);
    verify_pair(&s.app, 1.)?;
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == revised);
    verify_pair(&s.app, 1.2)?;

    let reopened = save_and_reopen(s, "free86")?;
    verify_pair(&reopened, 1.2)?;
    ensure!(
        reopened
            .effect
            .frame(t + 9)?
            .iter()
            .map(|p| p.position)
            .eq(now)
    );
    Ok(())
}

#[test]
fn bell86_home_opens_clip_without_editing_source() -> Result<()> {
    for (name, id) in [
        ("墨境 · 风铃", "bell86"),
        ("一声", "tone86"),
        ("一参多用", "drive86"),
    ] {
        let ctx = Context::default();
        let mut app = Studio::start(&ctx)?;
        app.workflow(None)?;
        let mut r = Session {
            app,
            ctx,
            time: 0.,
            log: vec![],
        };
        r.click(name);
        r.draw(vec![]);
        assert_eq!(r.app.doc["id"], id);
        assert!(r.app.ride_open() && r.app.ride.events);
        assert!(r.app.ride.page == ride::Page::Clips);
        assert_eq!(r.app.tick, pen_preview(id).unwrap());
        assert!(!r.app.dirty());
        assert_eq!(
            r.app.doc,
            serde_json::from_slice::<Value>(flow::builtin_bytes(id)?)?
        );
    }
    Ok(())
}

// In the compact ribbon, an older start step is only available from
// the overflow menu. Repeat the same controls a laptop user can reach.
#[test]
fn bell86_rain_controls_on_compact_ribbon() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("creation.viewport"), vec2(1240., 800.)));
    let mut s = Session {
        app,
        ctx,
        time: 0.,
        log: vec![],
    };
    s.click("空白造型");
    s.draw(vec![]);
    s.type_text("作品 ID", "shw86_c");
    s.type_text("作品名称", "听雨 · 缓急");
    for label in [
        "命名",
        "形状",
        "书写笔",
        "听雨荷叶",
        "斜雨入池",
        "映光溅玉",
        "应势赋色",
        "缓急分声",
    ] {
        s.click(label);
    }
    ensure!(
        s.log
            .iter()
            .any(|label| matches!(label.as_str(), "更多作品" | "选择作品")),
        "{:?}",
        s.log
    );
    ensure!(
        s.app.doc == serde_json::from_slice::<Value>(flow::builtin_bytes("shw86_c")?)?,
        "{} / {:?}",
        s.app.message,
        s.log
    );
    Ok(())
}
