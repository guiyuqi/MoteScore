//! Build a score from the actual water impacts on the current canvas. The
//! recipes edit the same groups, masks and accents as the instance inspector.
use super::*;
use mcfx::effect::contact::independent::{Accent, EventGroup, GroupMotion, Score};

fn pair(keys: &[String]) -> EventGroup {
    EventGroup {
        name: "并蒂".into(),
        members: keys[5..7].to_vec(),
        motion: GroupMotion::Mirror,
        spread: 1.16,
        unfold: 10,
        shared: vec![0],
        transform: Accent {
            scale: 0.76,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn simplify(mark: &mut Value, keys: &[String], score: &mut Score) {
    for (i, k) in keys.iter().enumerate() {
        if i != 5 && i != 6 {
            score.edit_mut(k).muted = true;
        }
    }
    let clip = &mut mark["clip"];
    clip["name"] = json!("双生");
    let layers = clip["layers"].as_array_mut().unwrap();
    layers.truncate(2);
    for k in layers[1]["keys"].as_array_mut().unwrap() {
        k["color"] = json!([0.89, 0.98, 1.0]);
        k["size"] = json!(0.88);
    }
    score.smart = true;
    score.cap = 18;
    score.avoid = 0.025;
}

fn finale(mark: &mut Value, keys: &[String], score: &mut Score) {
    mark["clip"]["name"] = json!("并蒂");
    mark["life"] = json!(27);
    let layers = mark["clip"]["layers"].as_array_mut().unwrap();
    layers[1]["duration"] = json!(27);
    layers[1]["keys"].as_array_mut().unwrap().push(json!({
        "tick":26,"open":0.23,"height":0.44,"scale":0.68,"size":0.46,"angle":41.0,
        "light":0.74,"color":[1.0,0.66,0.44]}));
    layers[3]["name"] = json!("衔金");
    layers[3]["start"] = json!(0);
    layers[3]["duration"] = json!(21);
    layers[3]["keys"].as_array_mut().unwrap().insert(
        0,
        json!({
            "tick":0,"size":0.75,"color":[1.0,0.81,0.24],
            "points":[[-0.09,0.18,0.0],[0.0,0.3,-0.06],[0.09,0.18,0.0]]
        }),
    );
    // The last impact lifts a single gold heart between the two blooms.
    for k in &keys[..7] {
        score.edit_mut(k).hidden = vec![3];
    }
    score.edit_mut(&keys[7]).transform = Accent {
        offset: [0., 0.06, 0.],
        scale: 1.17,
        ..Default::default()
    };
    let a = score.edit_mut(&keys[5]);
    a.transform.angle = -18.;
    a.transform.tint = [1., 0.82, 0.9];
    let b = score.edit_mut(&keys[6]);
    b.transform.angle = 18.;
    b.transform.tint = [0.95, 0.99, 1.];
    score.cap = 32;
}

impl Studio {
    pub(super) fn bindi_guide(&mut self, ui: &mut Ui) -> bool {
        let Some(mark) = self.doc.pointer("/contacts/simulation/emitters/0/events/2") else {
            return false;
        };
        if mark["clip"]["name"] != "花时"
            || mark["surface"] != "pond"
            || mark["clip"]["layers"].as_array().map(Vec::len) != Some(4)
        {
            return false;
        }
        let Some(r) = self.effect.simulation_report() else {
            return false;
        };
        let mut impacts = r
            .instances
            .iter()
            .filter_map(|inst| {
                let tr = &r.tracks[inst.track];
                (tr.emitter == 0 && inst.binding == 2)
                    .then(|| (tr.events[inst.event].tick, tr.id, inst.key.clone()))
            })
            .collect::<Vec<_>>();
        impacts.sort_unstable();
        if impacts.len() != 8 || impacts[5].0 != impacts[6].0 {
            return false;
        }
        let keys = impacts.into_iter().map(|x| x.2).collect::<Vec<_>>();
        let mut score = self.effect.event_binding(0, 2).unwrap().score.clone();
        let (hint, buttons): (&str, &[&str]) = if score == Score::default() {
            (
                "保留两滴水的碰撞时间。可以先保存花时原版。",
                &["错开一朵", "两滴共环", "群花留白"],
            )
        } else if score.groups.len() == 1
            && score.groups[0].members == keys[5..7]
            && !score.smart
            && score.edits.is_empty()
        {
            (
                "看第 199 刻一环双瓣。可以继续编排前段或只保留双花。",
                &["错落成簇", "素白双花"],
            )
        } else if score.groups.len() == 2
            && score.groups[0].members == keys[5..7]
            && score.groups[1].members == keys[..3]
        {
            if !score.smart {
                (
                    "保留编排版，再比较相同画面在紧预算下怎样让位。",
                    &["联合留白"],
                )
            } else {
                (
                    "保留联合预算版。加入合瓣动作，让第三滴点亮金蕊。",
                    &["收瓣衔金"],
                )
            }
        } else {
            return false;
        };
        ui.small(hint);
        let mut step = None;
        ui.horizontal_wrapped(|ui| {
            for &s in buttons {
                if button(ui, s) {
                    step = Some(s);
                }
            }
        });
        let Some(action) = step else { return false };
        let e = &mut self.doc["contacts"]["simulation"]["emitters"][0];
        if action == "素白双花" {
            e["trail"] = json!(0);
            for i in 0..2 {
                e["events"][i]["enabled"] = json!(false)
            }
        }
        let m = &mut e["events"][2];
        let tick = match action {
            "错开一朵" => {
                score.edit_mut(&keys[1]).transform.delay = 8;
                143
            }
            "两滴共环" => {
                score.groups.push(pair(&keys));
                209
            }
            "群花留白" => {
                score.smart = true;
                score.cap = 14;
                score.edit_mut(&keys[6]).locked = true;
                204
            }
            "错落成簇" => {
                score.groups.push(EventGroup {
                    name: "三点春".into(),
                    members: keys[..3].to_vec(),
                    motion: GroupMotion::Relay,
                    stagger: 2,
                    turn: 14.,
                    spread: 1.02,
                    unfold: 9,
                    transform: Accent {
                        scale: 0.78,
                        ..Default::default()
                    },
                    ..Default::default()
                });
                score.edit_mut(&keys[7]).hidden = vec![1, 2];
                score.edit_mut(&keys[7]).locked = true;
                score.cap = 24;
                211
            }
            "联合留白" => {
                score.smart = true;
                204
            }
            "素白双花" => {
                simplify(m, &keys, &mut score);
                214
            }
            "收瓣衔金" => {
                finale(m, &keys, &mut score);
                214
            }
            _ => unreachable!(),
        };
        m["score"] = json!(score);
        if action == "素白双花" {
            for layer in self.doc["emitters"].as_array_mut().unwrap() {
                let interval = if layer["id"] == "stand" { 7 } else { 12 };
                layer["schedule"]["interval_ticks"] = json!(interval);
            }
        }
        self.mirror_step(vec![], None, tick);
        if !self.message.starts_with("无法修改") {
            self.message =
                "视图 → 粒子物理 → 图案 → 第三条规则 → 编排。用 Ctrl+Z 撤销这一步。".into();
        }
        true
    }
}
