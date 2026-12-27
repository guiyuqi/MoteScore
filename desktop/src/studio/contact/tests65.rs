//! Interactions start in Studio and use pointer/keyboard events. The motion
//! report is used to aim gestures and compare physical records across edits.
use super::*;
#[path = "tests67.rs"]
mod guidance67;
#[path = "tests66.rs"]
mod spatial66;
use egui::{Key, Modifiers};
use mcfx::effect::contact::independent::{Instance, Record};

fn individual() -> Result<Session> {
    let mut r = create()?;
    let saved = r.app.snapshot.clone();
    r.click("仅这一次");
    r.draw(vec![]);
    assert!(r.app.instance_lane_open() && saved == r.app.snapshot);
    assert!(instances(&r).len() >= 2);
    Ok(r)
}
fn instances(r: &Session) -> &[Instance] {
    &r.app.effect.simulation_report().unwrap().instances
}
fn contacts(r: &Session) -> Vec<Vec<Record>> {
    r.app
        .effect
        .simulation_report()
        .unwrap()
        .tracks
        .iter()
        .map(|tr| tr.events.clone())
        .collect()
}
fn row(r: &Session, key: &str) -> Rect {
    r.ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("score_row", key))))
        .unwrap()
}
fn ctrl_select(r: &mut Session, from: Pos2, to: Pos2, cancel: bool) {
    let modifiers = Modifiers::COMMAND;
    let pointer = |pos, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    r.modified(vec![Event::PointerMoved(from)], modifiers);
    r.modified(vec![pointer(from, true)], modifiers);
    r.modified(vec![Event::PointerMoved(to)], modifiers);
    if cancel {
        r.modified(
            vec![Event::Key {
                key: Key::Escape,
                pressed: true,
                modifiers,
                physical_key: None,
                repeat: false,
            }],
            modifiers,
        );
    }
    r.modified(vec![pointer(to, false)], modifiers);
    r.draw(vec![]);
}
fn cluster_pair(r: &mut Session) {
    let a = row(r, &instances(r)[0].key).center();
    tap(r, a);
    let b = row(r, &instances(r)[1].key).center();
    ctrl_select(r, b, b, false);
    shortcut(r, Key::G, Modifiers::COMMAND);
    assert_eq!(
        item(r)["score"]["groups"][0]["members"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}
#[test]
fn visual_drag_targets_only_one_instance_and_roundtrips() -> Result<()> {
    let mut r = individual()?;
    let saved = r.app.snapshot.clone();
    let at = contacts(&r);
    let c = screen(&r, pose(&r).center);
    let n = r.app.undo.len();
    let key = instances(&r)
        .iter()
        .find(|x| x.start == r.app.tick)
        .unwrap()
        .key
        .clone();
    for (name, from, to) in [
        ("offset", c, c + vec2(17., -13.)),
        ("angle", c + vec2(0., 52.), c + vec2(52., 0.)),
        ("scale", c + vec2(52., -52.), c + vec2(65., -65.)),
    ] {
        motion41_drag(&mut r, from, to, true);
        assert_eq!(r.app.snapshot, saved);
        motion41_drag(&mut r, from, to, false);
        let edit = &item(&r)["score"]["edits"][0];
        assert_eq!(edit["key"], key);
        assert_ne!(edit["transform"][name], item(&r)[name]);
        assert_eq!(r.app.undo.len(), n + 1);
        assert_eq!(contacts(&r), at);
        assert_eq!(motion41_session(&r.app.snapshot)?.app.doc, r.app.doc);
        undo(&mut r);
        assert!(r.app.snapshot == saved);
    }
    Ok(())
}
#[test]
fn bars_slide_with_stable_identity_and_keep_physical_hits() -> Result<()> {
    let mut r = individual()?;
    let saved = r.app.snapshot.clone();
    let at = contacts(&r);
    for key in [Key::M, Key::L] {
        shortcut(&mut r, key, Modifiers::NONE);
        shortcut(&mut r, key, Modifiers::NONE);
        assert!(r.app.snapshot == saved);
    }
    let key = instances(&r)[0].key.clone();
    let from = row(&r, &key).center();
    let to = from + vec2(180., 0.);
    let before = instances(&r)[0].start;
    motion41_drag(&mut r, from, to, true);
    assert!(saved == r.app.snapshot && r.app.instance_lane_open());
    motion41_drag(&mut r, from, to, false);
    let edited = instances(&r).iter().find(|x| x.key == key).unwrap();
    assert!(edited.start > before);
    assert_eq!(edited.start, r.app.tick);
    assert_eq!(
        item(&r)["score"]["edits"][0]["transform"]["delay"],
        edited.start - before
    );
    assert_eq!(contacts(&r), at);
    shortcut(&mut r, Key::L, Modifiers::NONE);
    assert_eq!(item(&r)["score"]["edits"][0]["locked"], true);
    shortcut(&mut r, Key::M, Modifiers::NONE);
    assert_eq!(
        instances(&r).iter().find(|x| x.key == key).unwrap().emitted,
        0
    );
    shortcut(&mut r, Key::Delete, Modifiers::NONE);
    assert!(saved == r.app.snapshot);
    Ok(())
}
#[test]
fn grouped_member_order_motion_grips_and_departure_are_undoable() -> Result<()> {
    let mut r = individual()?;
    let at = contacts(&r);
    cluster_pair(&mut r);
    for label in ["群体动画", "依次展开"] {
        r.click(label);
    }
    let group = |r: &Session| item(r)["score"]["groups"][0].clone();
    let keys = group(&r)["members"].clone();
    assert_eq!(group(&r)["motion"], "sequence");
    r.click("后移");
    assert_eq!(group(&r)["members"][0], keys[1]);
    undo(&mut r);
    assert_eq!(group(&r)["members"], keys);
    let before = r.app.snapshot.clone();
    let from = row(&r, keys[0].as_str().unwrap()).center();
    motion41_drag(&mut r, from, from + vec2(60., 0.), false);
    assert!(group(&r)["transform"]["delay"].as_i64().unwrap() > 0);
    undo(&mut r);
    assert!(before == r.app.snapshot);
    r.click("起点");
    let c = screen(&r, pose(&r).center);
    motion41_drag(&mut r, c, c + vec2(19., 12.), true);
    assert!(before == r.app.snapshot);
    motion41_drag(&mut r, c, c + vec2(19., 12.), false);
    assert_ne!(group(&r)["transform"]["offset"], json!([0., 0., 0.]));
    assert_eq!(item(&r)["score"]["edits"], json!([]));
    assert_eq!(contacts(&r), at);
    let old = r.app.snapshot.clone();
    r.click("成员");
    r.click("移出当前");
    assert_eq!(group(&r)["members"], json!([keys[1]]));
    undo(&mut r);
    assert!(r.app.snapshot == old);
    r.click("解散本簇");
    assert!(item(&r).get("score").is_none());
    Ok(())
}
#[test]
fn marquee_from_the_viewport_only_changes_document_after_grouping() -> Result<()> {
    let mut r = individual()?;
    let at = contacts(&r);
    let saved = r.app.snapshot.clone();
    let frame = r.app.editor.rect.unwrap().shrink(10.);
    for cancel in [true, false] {
        ctrl_select(&mut r, frame.min, frame.max, cancel);
        assert!(saved == r.app.snapshot);
        shortcut(&mut r, Key::G, Modifiers::COMMAND);
        if cancel {
            assert!(saved == r.app.snapshot);
        }
    }
    let members = &item(&r)["score"]["groups"][0]["members"];
    assert!(members.as_array().unwrap().len() >= 2);
    assert_eq!(contacts(&r), at);
    undo(&mut r);
    assert!(saved == r.app.snapshot);
    Ok(())
}
#[test]
fn instance_group_masks_follow_source_layer_moves_and_double_click_returns() -> Result<()> {
    let mut r = create()?;
    for name in ["建立动画片段", "复制层", "返回主轨", "仅这一次", "隐藏层1"] {
        r.click(name);
    }
    let key = item(&r)["score"]["edits"][0]["key"]
        .as_str()
        .unwrap()
        .to_owned();
    cluster_pair(&mut r);
    r.click("共享层1");
    r.click("联合预算");
    r.click("启用联合预算");
    assert_eq!(item(&r)["score"]["smart"], true);
    let center = row(&r, &key).center();
    tap(&mut r, center);
    tap(&mut r, center);
    r.draw(vec![]);
    assert!(r.app.event_clip_open());
    r.click("层开关0");
    r.click("选择片段层1");
    r.click("上移");
    assert_eq!(item(&r)["score"]["groups"][0]["shared"], json!([0]));
    assert_eq!(item(&r)["score"]["edits"][0]["hidden"], json!([0]));
    r.click("删除层");
    assert_eq!(item(&r)["score"]["groups"][0]["shared"], json!([]));
    assert_eq!(item(&r)["score"]["edits"][0]["hidden"], json!([]));
    r.click("返回主轨");
    assert!(r.app.instance_lane_open());
    Ok(())
}
#[test]
fn disabled_binding_retains_edits_until_explicitly_cleaned() -> Result<()> {
    let mut r = individual()?;
    r.click("保护本次");
    let key = item(&r)["score"]["edits"][0]["key"].clone();
    for label in ["整条规则", "启用图案", "仅这一次"] {
        r.click(label);
    }
    assert!(instances(&r).is_empty());
    assert_eq!(item(&r)["score"]["edits"][0]["key"], key);
    r.click("清理未匹配");
    assert!(item(&r).get("score").is_none());
    undo(&mut r);
    assert_eq!(item(&r)["score"]["edits"][0]["key"], key);
    Ok(())
}

#[test]
fn flower_neighbours_keep_both_impacts_and_source_keys() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("hua64")?)?;
    r.app.choose_tab(Tab::View);
    r.app.jump(199);
    r.app.group_preview();
    r.draw(vec![]);
    let before = r.app.snapshot.clone();
    let at = contacts(&r);
    let overlaps = |r: &Session| instances(r).iter().map(|x| x.contested).sum::<usize>();
    assert!(overlaps(&r) >= 99);
    for label in ["成员", "选近邻"] {
        r.click(label);
    }
    assert!(r.app.snapshot == before);
    r.click("编为一簇");
    let group = |r: &Session| {
        instances(r)
            .iter()
            .filter(|x| x.group.is_some())
            .map(|x| x.track)
            .collect::<Vec<_>>()
    };
    let selected = group(&r);
    assert!(
        selected.contains(&11) && selected.contains(&15),
        "{selected:?}"
    );
    for label in ["群体动画", "镜像展开", "共享层0", "循环本次"] {
        r.click(label);
    }
    assert_eq!(contacts(&r), at);
    let (start, end) = r.app.glyph_loop().unwrap();
    assert!(start <= 199 && end >= 219);
    let drop = |r: &Session, track| {
        r.app
            .effect
            .event_pose(
                track,
                instances(r)
                    .iter()
                    .find(|s| s.track == track && s.group.is_some())
                    .unwrap()
                    .event,
                2,
                211,
            )
            .unwrap()
            .center
    };
    assert_ne!(drop(&r, 11), drop(&r, 15));
    assert!(overlaps(&r) < 99);
    r.click("联合预算");
    r.click("启用联合预算");
    assert_eq!(contacts(&r), at);
    assert_eq!(group(&r), selected);
    let reopened = motion41_session(&r.app.snapshot)?;
    assert_eq!(group(&reopened), selected);
    assert_eq!(drop(&r, 11), drop(&reopened, 11));
    Ok(())
}

fn widget(r: &Session, title: &str) -> Rect {
    r.ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", title))))
        .unwrap_or_else(|| panic!("未找到 {title}"))
}

fn wheel(dy: f32) -> Event {
    Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0., dy),
        modifiers: Modifiers::NONE,
    }
}
#[test]
fn compact_window_keeps_scope_and_group_actions_within_reach() -> Result<()> {
    let mut r = individual()?;
    let frame = |r: &mut Session, events| {
        r.time += 0.035;
        let _ = r.ctx.run(
            egui::RawInput {
                time: Some(r.time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(940., 640.))),
                events,
                ..Default::default()
            },
            |ctx| r.app.draw(ctx),
        );
    };
    for _ in 0..4 {
        frame(&mut r, vec![]);
    }
    let inspect = |r: &Session, label: &str| {
        let b = widget(r, label);
        assert!(b.left() >= 628. && b.right() < 940., "{label}: {b:?}");
        b.center()
    };
    for name in [
        "整条规则",
        "仅这一次",
        "这一簇",
        "选择实例",
        "编排",
        "成员",
        "联合预算",
        "保护本次",
    ] {
        inspect(&r, name);
    }
    for name in ["成员", "选择成员0", "选择成员1", "编为一簇"] {
        let mut p = inspect(&r, name);
        if p.y > 575. {
            // Scroll the inspector, keeping the pointer outside its inner
            // member list. The bottom action bar must be reachable.
            frame(
                &mut r,
                vec![Event::PointerMoved(Pos2::new(660., 315.)), wheel(-450.)],
            );
            for _ in 0..15 {
                frame(&mut r, vec![]);
            }
            p = inspect(&r, name);
        }
        assert!(p.y < 600., "{name} {p:?}");
        for event in [Event::PointerMoved(p), down(p, true), down(p, false)] {
            frame(&mut r, vec![event]);
        }
        for _ in 0..3 {
            frame(&mut r, vec![]);
        }
    }
    assert!(
        item(&r)["score"]["groups"][0]["members"]
            .as_array()
            .unwrap()
            .len()
            >= 2
    );
    inspect(&r, "群体动画");
    Ok(())
}

#[test]
fn long_member_list_can_select_a_distant_pair_by_scrolling() -> Result<()> {
    let mut source = create()?.app.doc;
    let e = &mut source["contacts"]["simulation"]["emitters"][0];
    e["count"] = json!(6);
    e["interval"] = json!(1);
    e["events"][0]["max_active"] = json!(128);
    let mut r = motion41_session(&serde_json::to_vec(&source)?)?;
    r.app.choose_tab(Tab::View);
    r.app.group_preview();
    r.click("成员");
    let n = instances(&r).len();
    assert!(n > 100, "{n}");
    let distant = n - 1;
    let pair = json!([instances(&r)[0].key, instances(&r)[distant].key]);
    let snapshot = r.app.snapshot.clone();
    r.click("选择成员0");
    let inside = widget(&r, "查看成员1").center();
    r.draw(vec![Event::PointerMoved(inside), wheel(-32. * n as f32)]);
    for _ in 0..24 {
        r.draw(vec![]);
    }
    r.click(&format!("选择成员{distant}"));
    assert!(r.app.snapshot == snapshot);
    r.click("编为一簇");
    assert_eq!(item(&r)["score"]["groups"][0]["members"], pair);
    Ok(())
}

#[test]
fn viewport_picks_the_displaced_visual_pin_not_the_original_hit() -> Result<()> {
    let mut r = individual()?;
    let first = instances(&r)[0].key.clone();
    let select = row(&r, &first).center();
    tap(&mut r, select);
    let at = contacts(&r);
    let c = screen(&r, pose(&r).center);
    motion41_drag(&mut r, c, c + vec2(87., 13.), false);
    let second = row(&r, &instances(&r)[1].key).center();
    tap(&mut r, second);
    let pin = screen(&r, instances(&r)[0].position);
    assert!(pin.distance(c) > 50.);
    tap(&mut r, pin);
    shortcut(&mut r, Key::L, Modifiers::NONE);
    let edits = item(&r)["score"]["edits"].as_array().unwrap();
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0]["key"], first);
    assert_eq!(edits[0]["locked"], true);
    assert_eq!(contacts(&r), at);
    Ok(())
}

#[test]
fn moving_right_from_a_negative_delay_advances_from_the_hit() -> Result<()> {
    let mut s = individual()?;
    s.click("保护本次");
    let mut source = s.app.doc;
    let edit =
        &mut source["contacts"]["simulation"]["emitters"][0]["events"][0]["score"]["edits"][0];
    let key = edit["key"].as_str().unwrap().to_owned();
    edit["transform"]["delay"] = json!(-18);
    let mut r = motion41_session(&serde_json::to_vec(&source)?)?;
    r.app.choose_tab(Tab::View);
    r.app.group_preview();
    r.draw(vec![]);
    let get = |r: &Session| instances(r).iter().find(|x| x.key == key).unwrap().start;
    let hit = get(&r);
    let p = row(&r, &key).center();
    motion41_drag(&mut r, p, p + vec2(42., 0.), false);
    assert!(get(&r) > hit);
    assert_eq!(
        item(&r)["score"]["edits"][0]["transform"]["delay"],
        get(&r) - hit
    );
    undo(&mut r);
    assert_eq!(item(&r)["score"]["edits"][0]["transform"]["delay"], -18);
    Ok(())
}
