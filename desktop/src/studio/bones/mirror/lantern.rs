//! Build editable arrangements from impacts on the current canvas. These
//! operations only modify the visual profiles and the ambient refresh rates.
mod stream;
use super::*;
use mcfx::effect::contact::independent::{
    CurveEase, EventGroup, Facing, Score, SpatialKey, SpatialShape,
};

fn key(tick: u32, shape: SpatialShape) -> SpatialKey {
    SpatialKey {
        tick,
        shape,
        ease: CurveEase::Smooth,
        ..Default::default()
    }
}

fn path(tick: u32, points: Vec<V>) -> SpatialKey {
    SpatialKey {
        points,
        facing: Facing::Tangent,
        ..key(tick, SpatialShape::Path)
    }
}

fn bank() -> Vec<SpatialKey> {
    vec![
        key(0, SpatialShape::Origin),
        path(
            13,
            vec![
                [-3.9, 0.06, -0.8],
                [-2.55, 0.08, 0.8],
                [-1.4, 0.05, 0.65],
                [0.15, 0.16, -0.72],
                [1.7, 0.12, 0.3],
            ],
        ),
        path(
            21,
            vec![
                [-4.4, 0.13, -0.24],
                [-2.7, 0.15, 1.1],
                [-1.4, 0.17, 0.48],
                [0.35, 0.21, -1.12],
                [2., 0.12, -0.65],
            ],
        ),
    ]
}

fn circle(keys: &mut Vec<SpatialKey>) {
    let ring = SpatialKey {
        center: [-1.66, 0.16, 0.12],
        radius: 2.05,
        turn: 164.,
        height: 0.16,
        facing: Facing::Tangent,
        ..key(31, SpatialShape::Ring)
    };
    keys.push(ring.clone());
    keys.push(SpatialKey {
        tick: 37,
        turn: 192.,
        ..ring
    });
}

fn release(keys: &mut Vec<SpatialKey>) {
    keys.push(SpatialKey {
        center: [-1.7, 0.37, -1.22],
        radius: 2.74,
        turn: 88.,
        height: 0.42,
        sweep: 158.,
        ..key(47, SpatialShape::Arc)
    });
    let mut last = path(
        57,
        vec![
            [2.2, 0.76, -1.8],
            [0.3, 0.43, 1.5],
            [-2., 0.86, 2.3],
            [-4.4, 0.55, 1.1],
            [-6.3, 0.92, -1.4],
        ],
    );
    last.scale = 0.55;
    keys.push(last);
}

fn cross() -> Vec<SpatialKey> {
    let pair = |tick, a, b| path(tick, vec![a, b]);
    vec![
        key(0, SpatialShape::Origin),
        pair(8, [-1.72, 0.06, 0.45], [1.43, 0.12, -0.68]),
        pair(14, [-1.17, 0.08, 0.96], [0.65, 0.38, -0.78]),
        pair(20, [-0.35, 0.04, 1.2], [-0.35, 0.87, -0.94]),
        pair(27, [0.78, 0.14, 0.54], [-1.88, 0.33, -1.05]),
        pair(37, [1.8, 0.43, -0.32], [-3.7, 0.15, 0.49]),
    ]
}

// Both lamps carry their own animated paper, flame and faint reflection.
// Lighting keys stay relative to the member, independent of the group clock.
fn lantern_clip(life: u32, simple: bool) -> Value {
    let end = life - 1;
    let mut layers = vec![
        json!({"name":"纸瓣","shape":"lotus","priority":8,"count":8,"petals":4,
        "duration":life,"interval":3,"keys":[
        {"tick":0,"color":[0.18,0.86,0.97],"scale":0.22,"open":0.23,"height":0.32,"size":0.63},
        {"tick":7,"color":[1.0,0.6,0.31],"scale":0.6,"open":0.83,"height":0.33,"size":0.78},
        {"tick":end/2,"color":[1.0,0.31,0.13],"scale":0.68,"open":0.9,"height":0.34,"size":0.86,"angle":32.0},
        {"tick":end-5,"color":[1.0,0.58,0.22],"scale":0.6,"open":0.79,"height":0.24,"size":0.72,"angle":58.0},
        {"tick":end,"color":[0.98,0.26,0.21],"scale":0.33,"height":0.28,"size":0.39,"angle":70.0}]}),
        json!({"name":"金焰","shape":"draw","priority":9,"count":2,"start":4,"duration":life-4,"interval":2,
        "keys":[
        {"tick":4,"color":[1.0,0.5,0.12],"size":0.6,"points":[[0,0.13,0],[0,0.29,0]]},
        {"tick":14,"color":[1.0,0.95,0.53],"size":1.16,"points":[[0,0.2,0],[0.04,0.5,0]]},
        {"tick":end-10,"color":[1.0,0.79,0.16],"size":1.01,"points":[[0,0.16,0],[-0.06,0.42,0]]},
        {"tick":end,"color":[1.0,0.95,0.56],"size":0.53,"points":[[0,0.28,0],[0.02,0.66,0]]}]}),
    ];
    if simple {
        for k in layers[0]["keys"].as_array_mut().unwrap() {
            k["color"] = json!([0.68, 0.93, 1.0]);
        }
    } else {
        layers.push(
            json!({"name":"水影","shape":"ring","priority":3,"count":5,"duration":life,
            "interval":6,"keys":[
            {"tick":0,"color":[0.17,0.82,0.9],"width":0.6,"scale":0.28,"size":0.66},
            {"tick":10,"color":[0.22,0.74,0.85],"width":0.55,"scale":0.68,"size":0.47},
            {"tick":end,"color":[0.28,0.54,0.86],"width":0.45,"scale":0.79,"size":0.32}]}),
        );
    }
    json!({"name":if simple {"双灯"}else{"流灯"},"smart":true,"layers":layers})
}

fn float_lamps(doc: &mut Value, impacts: &[(u32, usize, String)], simple: bool) -> Score {
    let e = &mut doc["contacts"]["simulation"]["emitters"][0];
    e["trail"] = json!(if simple { 0 } else { 1 });
    let m = &mut e["events"][2];
    let life = if simple { 38 } else { 58 };
    m["life"] = json!(life);
    m["clip"] = lantern_clip(life, simple);
    // Water rings still appear at real impact time, including impacts
    // without a lamp or with an intentional delay before ignition.
    e["events"].as_array_mut().unwrap().push(json!({
        "attach":"world","event":"contact","surface":"pond","shape":"ring","life":7,
        "merge":0.08,"interval":3,"color":[0.3,0.89,1.0],"count":8,"scale":0.23,
        "grow":4.6,"fade":0.4,"size":0.63
    }));
    for l in doc["emitters"].as_array_mut().unwrap() {
        let interval = match l["id"].as_str() {
            Some("moon") => {
                if simple {
                    10
                } else {
                    4
                }
            }
            Some("stand") => 6,
            _ => {
                if simple {
                    11
                } else {
                    7
                }
            }
        };
        l["schedule"]["interval_ticks"] = json!(interval);
    }
    let mut score = Score {
        smart: true,
        cap: if simple { 20 } else { 34 },
        ..Default::default()
    };
    let mut g = EventGroup {
        name: if simple { "交灯" } else { "沿河" }.into(),
        keys: if simple { cross() } else { bank() },
        stable: true,
        ..Default::default()
    };
    for (i, (t, _, id)) in impacts.iter().enumerate() {
        let edit = score.edit_mut(id);
        if !(if simple { 5..7 } else { 0..5 }).contains(&i) {
            edit.muted = true;
            continue;
        }
        g.members.push(id.clone());
        edit.transform.delay = if simple {
            2 * (i as i32 - 5)
        } else {
            174 + 2 * i as i32 - *t as i32
        };
        if i % 2 == 1 {
            edit.transform.tint = if simple {
                [1., 0.82, 0.65]
            } else {
                [1., 0.88, 0.86]
            };
        }
    }
    score.groups.push(g);
    score
}

fn depth(g: &mut EventGroup) {
    g.keys = vec![
        key(0, SpatialShape::Origin),
        SpatialKey {
            radius: 1.23,
            turn: 32.,
            height: 0.34,
            center: [0., 0.17, 0.],
            ..key(5, SpatialShape::Line)
        },
        SpatialKey {
            radius: 1.31,
            turn: 43.,
            height: 0.5,
            center: [0., 0.25, 0.],
            ..key(24, SpatialShape::Line)
        },
    ];
}

impl Studio {
    pub(super) fn lantern_guide(&mut self, ui: &mut Ui) -> bool {
        let Some(mark) = self.doc.pointer("/contacts/simulation/emitters/0/events/2") else {
            return false;
        };
        if mark["surface"] != "pond" {
            return false;
        }
        let Some(binding) = self.effect.event_binding(0, 2) else {
            return false;
        };
        let mut score = binding.score.clone();
        let Some(first) = score.groups.first() else {
            return false;
        };
        let clip = mark["clip"]["name"].as_str().unwrap_or_default();
        let (hint, buttons): (&str, &[&str]) = match (clip, first.keys.len()) {
            ("并蒂", 0) if first.members.len() == 2 => (
                "保留原版，试着让两朵花在侧面分开。",
                &["前后错层", "五灯入水", "两灯交错"],
            ),
            ("并蒂", 3) if !first.stable => {
                ("检查第 211 刻的侧面，再试用多机位建议。", &["机位择优"])
            }
            ("双生", 0) if first.members.len() == 2 => {
                ("练习让白花向前后错开，保持原有落点。", &["前后错层"])
            }
            ("流灯", 3) => ("保留沿河排灯练习，继续将河道弯成灯环。", &["五灯成环"]),
            ("流灯", 5) => (
                "保留聚散成环练习，展开弯月，让莲灯各自漂走。",
                &["月弧远去"],
            ),
            _ => match stream::lesson(clip, first) {
                Some(lesson) => lesson,
                None => return false,
            },
        };
        let Some(r) = self.effect.simulation_report() else {
            return false;
        };
        let mut impacts = r
            .instances
            .iter()
            .filter_map(|i| {
                let tr = &r.tracks[i.track];
                (tr.emitter == 0 && i.binding == 2)
                    .then(|| (tr.events[i.event].tick, tr.id, i.key.clone()))
            })
            .collect::<Vec<_>>();
        impacts.sort_unstable();
        if impacts.len() != 8
            || impacts[0].0 != 131
            || impacts[4].0 != 174
            || impacts[5].0 != 199
            || impacts[6].0 != 199
        {
            return false;
        }
        ui.small(hint);
        let mut step = None;
        ui.horizontal_wrapped(|ui| {
            for &name in buttons {
                if button(ui, name) {
                    step = Some(name)
                }
            }
        });
        let Some(step) = step else { return false };
        let tick = match step {
            "五灯入水" | "两灯交错" => {
                let simple = step == "两灯交错";
                score = float_lamps(&mut self.doc, &impacts, simple);
                if simple { 219 } else { 187 }
            }
            "五灯成环" => {
                circle(&mut score.groups[0].keys);
                205
            }
            "月弧远去" => {
                release(&mut score.groups[0].keys);
                221
            }
            "前后错层" => {
                depth(&mut score.groups[0]);
                211
            }
            "机位择优" => {
                if let Some(best) = self
                    .effect
                    .spatial_suggestions(0, 2, 0, 211)
                    .into_iter()
                    .next()
                {
                    score.groups[0].keys = best.keys;
                }
                score.groups[0].stable = true;
                211
            }
            _ => match stream::apply(&mut score.groups[0], step) {
                Some(t) => t,
                None => return false,
            },
        };
        if step == "拉出水线" {
            // Removing the formation keys releases the thinning at the end of
            // the arc. Trade only background refreshes for these extra samples.
            if let Some(stand) = self.doc["emitters"]
                .as_array_mut()
                .and_then(|layers| layers.iter_mut().find(|e| e["id"] == "stand"))
                && stand["schedule"]["interval_ticks"] == 6
            {
                stand["schedule"]["interval_ticks"] = json!(8);
            }
        }
        self.doc["contacts"]["simulation"]["emitters"][0]["events"][2]["score"] = json!(score);
        self.mirror_step(vec![], None, tick);
        if !self.message.starts_with("无法修改") {
            self.message = if score.groups[0].guide.is_some() {
                "视图 → 运动引导。拖动路线点，或打开交会查看避让前后。".into()
            } else {
                "视图 → 粒子物理 → 图案 → 这一簇 → 空间。按 K 记录造型。".into()
            };
        }
        true
    }
}
