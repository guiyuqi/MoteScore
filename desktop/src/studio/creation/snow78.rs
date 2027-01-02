use super::*;

const LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "snow78",
        "墨境 · 芦雪",
        &["芦雪立苇", "扫叶点穗", "西风飞絮"],
    ),
    (
        "ear78",
        "墨境 · 一穗",
        &["一穗起笔", "扫叶点穗", "西风飞絮"],
    ),
    ("sync78", "同起同落", &["一笔起线", "同起同落"]),
    ("wave78", "风过草低", &["一笔起线", "风过草低"]),
    ("shed78", "借风而去", &["一笔起线", "借风而去"]),
    ("zhu78_a", "风竹 · 原版", &[]),
    ("zhu78_b", "风竹 · 同风", &["提取竹风"]),
    ("zhu78_c", "风竹 · 过风", &["提取竹风", "竹林过风"]),
];

#[test]
fn gui_only_from_blank_snow78() -> Result<()> {
    for &(id, title, steps) in LESSONS {
        let mut recipe = vec!["形状", "书写笔"];
        if id.starts_with("zhu78_") {
            recipe.extend(["风竹立竿", "竹节分枝", "落笔成叶", "柔枝迎风"]);
        }
        recipe.extend_from_slice(steps);
        exercise(id, title, &recipe)?;
    }
    Ok(())
}
#[test]
fn snow78_welcome_reopen_preserves_editable_motion() -> Result<()> {
    for (label, id) in [
        ("墨境 · 芦雪", "snow78"),
        ("一穗", "ear78"),
        ("同起同落", "sync78"),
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
        let pen = &r.app.doc["emitters"][r.app.selected]["source"]["settings"];
        assert!(!pen["bind"].is_object() && pen["drives"].is_array(), "{id}");
        assert!(r.app.pen.motion_tracks());
        assert_eq!(r.app.tick, pen_preview(id).unwrap());
        assert!(r.app.pen_open() && !r.app.dirty());
    }
    for &(id, _, _) in LESSONS {
        let bytes = flow::builtin_bytes(id)?;
        let mut r = motion41_session(bytes)?;
        assert_eq!(r.app.tick, pen_preview(id).unwrap());
        assert!(!r.app.effect.frame(r.app.tick)?.is_empty(), "{id}");
        r.click("笔触动作");
        r.click("笔触关联");
        r.click("笔触动作");
        assert_eq!(r.app.doc, serde_json::from_slice::<Value>(bytes)?);
        assert!(r.app.pen_open() && !r.app.dirty());
    }
    Ok(())
}

#[test]
fn snow78_project_gesture_snapshot_does_not_modify_saved_patterns() -> Result<()> {
    let root = test_directory("shelf78")?;
    fs::create_dir_all(root.join("src/demo"))?;
    fs::write(
        root.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        root.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut r = motion41_session(flow::builtin_bytes("reed77")?)?;
    r.app.connect(&root)?;
    r.app.workspace.visible = false;
    r.app.open_pen();
    r.click("书写笔动作");
    r.click("提取同形动作");
    let first = r.app.snapshot.clone();
    r.click("工程动作库");
    r.click("写入工程动作");
    let path = root.join("content/mcfx-gestures/gust1.gesture.json");
    let raw = fs::read(&path).with_context(|| r.app.message.clone())?;
    let saved: Value = serde_json::from_slice(&raw)?;
    assert_eq!(saved["motion"], r.app.doc["stroke_motions"][0]);
    assert_eq!(first, r.app.snapshot);
    r.click("读取动作 gust1");
    r.click("导入动作副本");
    assert_eq!(r.app.doc["stroke_motions"][1]["id"], "gust2");
    assert_eq!(
        r.app.doc["emitters"][0]["source"]["settings"]["drives"][0]["motion"],
        "gust1"
    );
    assert_eq!(fs::read(&path)?, raw);
    r.app.history(true);
    assert_eq!(first, r.app.snapshot);
    fs::remove_dir_all(root)?;
    Ok(())
}
