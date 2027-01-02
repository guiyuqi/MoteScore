use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "skim93",
        "墨境 · 剪水",
        &["剪水青翼", "五燕俯冲", "水纹飞珠"],
    ),
    (
        "touch93",
        "墨境 · 轻沾",
        &["轻沾青翼", "单燕俯冲", "一点微澜"],
    ),
    ("tap93", "触水", &["一笔起线", "折翼触水"]),
    ("pair93", "相遇", &["一笔起线", "相遇"]),
    ("chime93", "齐鸣", &["一笔起线", "齐鸣"]),
    ("yz93_a", "燕阵 · 原作", &[]),
    ("yz93_b", "燕阵 · 错影", &["燕阵错影"]),
    ("yz93_c", "燕阵 · 掠波", &["燕阵错影", "燕阵掠波"]),
];

#[test]
fn gui_only_from_blank_skim93() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("yz93_") {
            recipe.extend(["燕阵剪翼", "五燕错拍", "双路合阵"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}

#[test]
fn skim93_home_and_compact_menu_recall_the_expected_frame() -> Result<()> {
    wing92::home(LESSONS, "轻沾", "运动事件与环境", "燕阵对照")
}

#[test]
fn gui_only_from_blank_free_skim93() -> Result<()> {
    use super::free_ride::{save_and_reopen, shortcut};
    let (mut s, ink, copies) = wing92::draw_triplet("free93", "合羽")?;
    let before = s.app.snapshot.clone();
    let lane = s.app.doc["components"][0]["formation"].clone();
    let t = lane["clips"][3]["start"].as_u64().unwrap() as u32;
    let baseline = (t..t + 16)
        .map(|tick| {
            Ok(s.app
                .effect
                .frame(tick)?
                .into_iter()
                .map(|p| p.position)
                .collect::<Vec<_>>())
        })
        .collect::<Result<Vec<_>>>()?;
    for name in ["返回组件", "运动事件", "合队", "定位首响"] {
        s.click(name);
    }
    s.draw(vec![]);
    ensure!(s.app.tick == t, "{}", s.app.message);
    let revised = s.app.snapshot.clone();
    ensure!(revised != before);
    let c = &s.app.doc["components"][0];
    assert_eq!(c["formation"], lane);
    assert_eq!(c["instances"], copies);
    assert_eq!(c["wakes"][0]["kind"], "merge");
    assert_eq!(s.app.doc["emitters"], ink);
    let mut changed = None;
    for (tick, old) in (t..t + 16).zip(baseline) {
        let current = s.app.effect.frame(tick)?;
        assert_eq!(old.len(), current.len());
        if old.into_iter().ne(current.iter().map(|p| p.position)) {
            changed = Some((tick, serde_json::to_vec(&current)?));
        }
    }
    let (tick, visible) = changed.context("合队触发未改变任何可见帧")?;
    shortcut(&mut s, egui::Key::Z, true);
    ensure!(s.app.snapshot == before);
    shortcut(&mut s, egui::Key::Y, true);
    ensure!(s.app.snapshot == revised);
    s.log.push("Ctrl+Z → Ctrl+Y → 空格播放 → 空格暂停".into());
    let reopened = save_and_reopen(s, "free93")?;
    assert_eq!(serde_json::to_vec(&reopened.effect.frame(tick)?)?, visible);
    Ok(())
}
