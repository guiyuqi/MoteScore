//! Maple leaves in three interleaved exposure groups. Colour never creates
//! a duplicate contour. A material socket carries each leaf and its midrib.
use super::{V, Value, json, stroke};
use anyhow::Result;
use mcfx::effect::stroke::palette::{Score, extract};

const INK: V = [0.15, 0.32, 0.36];
const JADE: V = [0.13, 0.81, 0.61];
const MINT: V = [0.65, 0.98, 0.72];
const BRONZE: V = [0.62, 0.49, 0.25];

fn limb(id: &str, name: &str, points: &[V], n: u32, t: [u32; 3], lite: bool) -> Value {
    let mut line = stroke(id, name, points, n, t, [INK, BRONZE, JADE]);
    line["schedule"]["interval_ticks"] = json!(3);
    line["cadence"]["alive_limit"] = json!(if lite { 114 } else { 488 });
    line["cadence"]["screen"]["balance"] = json!("joint");
    line["output"]["config"]["scale"]["const"] = json!(if lite { 0.51 } else { 0.66 });
    let s = &mut line["source"]["settings"];
    s["style"]["grain"] = json!([[0, 0.93], [0.19, 1.1], [0.66, 0.96], [1, 0.88]]);
    s["write"]["glow"] = json!(0.30);
    line
}
fn branches(doc: &mut Value, lite: bool) {
    doc["timeline"]["duration_ticks"] = json!(320);
    doc["groups"] = json!([{"id":"maples","label":"秋水","pivot":[0,3,0],"transform":{
        "rotation_deg":{"keyframes":[{"tick":0,"value":[0,-10,-3]},{"tick":86,"value":[4,5,1]},
            {"tick":149,"value":[2,12,-1.5]},{"tick":195,"value":[-3,3,2]},{"tick":273,"value":[1,-9,0]}]}}}]);
    let mut stem = if lite {
        limb(
            "spray",
            "一径斜枝",
            &[
                [-2.12, 1.53, 0.4],
                [-1.27, 1.84, 0.06],
                [-0.72, 2.09, -0.18],
                [0.06, 2.43, -0.17],
                [0.55, 2.83, 0.],
            ],
            7,
            [3, 46, 199],
            true,
        )
    } else {
        limb(
            "wood",
            "老枝 · 右上",
            &[
                [-3.48, 1.29, -0.62],
                [-2.82, 1.63, -0.45],
                [-2.19, 2.28, -0.21],
                [-1.41, 2.49, -0.28],
                [-0.67, 2.59, 0.12],
                [-0.03, 3.11, 0.42],
                [0.92, 3.47, 0.52],
                [1.85, 3.6, 0.28],
                [2.53, 3.96, 0.04],
            ],
            20,
            [3, 53, 228],
            false,
        )
    };
    stem["group"] = json!("maples");
    stem["source"]["settings"]["flex"] = json!({"pin":0.05,"delay":9,"length":0.48,"rebound":0.14,
        "keys":[{"tick":0,"delta":[0,-0.2,0]},{"tick":67,"delta":[-0.04,0.17,0.3]},
          {"tick":111,"delta":[0.07,-0.16,-0.17]},{"tick":156,"delta":[0.,0.08,-0.26]},
          {"tick":194,"delta":[-0.06,0.25,0.1]},{"tick":255,"delta":[0.07,-0.19,0.22]}]});
    let mut rows = vec![stem];
    if !lite {
        let mut a = limb(
            "high",
            "上枝 · 挑锋",
            &[
                [0.; 3],
                [-0.08, 0.45, -0.13],
                [0.11, 0.83, -0.08],
                [0.04, 1.37, 0.12],
            ],
            8,
            [22, 20, 230],
            false,
        );
        a["source"]["settings"]["bind"] = json!({"parent":"wood","arc":0.29});
        let mut b = limb(
            "low",
            "下枝 · 垂腕",
            &[
                [0.; 3],
                [0.35, -0.32, 0.42],
                [0.74, -0.38, 0.49],
                [1.32, -0.96, 0.21],
            ],
            10,
            [38, 24, 234],
            false,
        );
        b["source"]["settings"]["bind"] = json!({"parent":"wood","arc":0.56});
        rows.extend([a, b]);
    }
    doc["emitters"] = json!(rows);
}

// One outline with five pointed lobes. A forward fold gives the two halves
// different foreshortening when the branch turns towards the side camera.
fn leaf_path(length: f64, fold: f64) -> Vec<V> {
    [
        (0., 0.),
        (-0.25, 0.04),
        (-0.62, -0.06),
        (-0.45, 0.14),
        (-0.84, 0.36),
        (-0.38, 0.4),
        (-0.58, 0.88),
        (-0.17, 0.67),
        (0., 1.29),
        (0.18, 0.71),
        (0.59, 0.84),
        (0.36, 0.37),
        (0.82, 0.29),
        (0.48, 0.09),
        (0.59, -0.085),
        (0.21, 0.02),
        (0., 0.),
    ]
    .into_iter()
    .map(|(x, y)| {
        [
            x * length,
            y * length,
            length * (fold * x + 0.31 * x * x - 0.09 * y * y),
        ]
    })
    .collect()
}
fn contour(line: &mut Value, parent: &str, angle: f64, fall: bool) {
    let s = &mut line["source"]["settings"];
    let mut bind = json!({"parent":parent,"arc":1.0,"angle":angle});
    if fall {
        bind["release"] = json!(186);
        bind["spin"] = json!(-2.7);
        bind["gravity"] = json!([-0.00062, -0.00083, 0.00023]);
        bind["inherit"] = json!(0.55);
    }
    s["bind"] = bind;
    s["style"]["colors"] = json!([
        [0, JADE],
        [0.29, MINT],
        [0.52, [0.87, 1., 0.64]],
        [0.76, JADE],
        [1, INK]
    ]);
    // The sparse rim only has 19–28 samples. Pin the main apex below,
    // then cover both adjacent gaps over a three-emission cycle.
    s["temporal"] = json!({"mode":"interleave","phases":3,"continuity":1.0,"corners":false});
    s["smooth"] = json!(0.14);
    s["style"]["width"] = json!([[0, 0.], [0.5, 0.012], [1, 0.]]);
    s["style"]["scatter"] = json!(0.);
}
fn leaves(doc: &mut Value, lite: bool) {
    let l = doc["emitters"].as_array_mut().unwrap();
    if lite {
        let path = leaf_path(1.79, 0.42);
        for (id, name, side, t) in [
            ("dawn", "左缘 · 初霜", path[..=8].to_vec(), [52, 49, 201]),
            (
                "dusk",
                "右缘 · 含露",
                path[8..].iter().rev().copied().collect(),
                [62, 47, 201],
            ),
        ] {
            let mut edge = limb(id, name, &side, 12, t, true);
            contour(&mut edge, "spray", -21., false);
            l.push(edge);
        }
        let mut vein = limb(
            "light",
            "叶心 · 一线",
            &[
                [0.; 3],
                [0.05, 0.7, 0.03],
                [-0.02, 1.27, -0.05],
                [0., 1.98, -0.19],
            ],
            5,
            [69, 25, 198],
            true,
        );
        vein["source"]["settings"]["bind"] = json!({"parent":"dawn","arc":0.,"tangent":false});
        l.push(vein);
    } else {
        for (id, parent, name, len, fold, angle, n, m, start, vanish) in [
            ("north", "high", "高枫", 1.59, 0.38, 16., 28, 9, 43, 228),
            ("south", "low", "垂枫", 1.30, -0.32, 207., 26, 9, 65, 228),
            ("east", "wood", "飞枫", 1.08, 0.49, -19., 19, 6, 75, 240),
        ] {
            let mut edge = limb(
                id,
                &format!("{name} · 叶缘"),
                &leaf_path(len, fold),
                n,
                [start, 43, vanish],
                false,
            );
            contour(&mut edge, parent, angle, id == "east");
            edge["source"]["settings"]["protect"] = json!([match id {
                "north" => 0.4885,
                "south" => 0.5374,
                _ => 0.4824,
            }]);
            let mut vein = limb(
                &format!("{id}_mid"),
                &format!("{name} · 叶脉"),
                &[
                    [0.; 3],
                    [0.03, 0.33 * len, 0.03],
                    [-0.01, 0.72 * len, -0.05],
                    [0., 1.18 * len, -0.10 * len],
                ],
                m,
                [start + 6, 24, vanish + if id == "east" { 3 } else { 0 }],
                false,
            );
            vein["source"]["settings"]["bind"] = json!({"parent":id,"arc":0.,"tangent":false});
            vein["source"]["settings"]["style"]["colors"] =
                json!([[0, INK], [0.51, JADE], [1, MINT]]);
            l.extend([edge, vein]);
        }
    }
}
fn autumn_colors() -> Value {
    json!([{"id":"amber","rgb":[1.,0.68,0.09]},{"id":"silk","rgb":[1.,0.94,0.48]},
           {"id":"rouge","rgb":[1.,0.12,0.025]},{"id":"wine","rgb":[0.61,0.045,0.12]},
           {"id":"ochre","rgb":[0.66,0.28,0.12]}])
}
fn dye(doc: &mut Value, lite: bool) -> Result<()> {
    let flow = json!({"mode":"branch","start":if lite{78}else{73},"pace":if lite{14.2}else{7.5},"edge":16});
    doc["color_score"] = json!({"swatches":autumn_colors(),
        "schemes":[{"id":"snow","label":"霜蓝","swatches":[{"id":"rouge","rgb":[0.27,0.66,1.]},
            {"id":"wine","rgb":[0.22,0.14,0.52]},{"id":"amber","rgb":[0.12,0.85,0.86]},
            {"id":"silk","rgb":[0.92,1.,1.]},{"id":"ochre","rgb":[0.22,0.39,0.55]}]}],
        "assets":[{"id":"bark","label":"赭石 · 枝","flow":flow,"ink":{"base":{"size":0.96}},
            "grade":{"tone":{"mix":0.74},"stops":[{"at":0,"color":"ochre"},{"at":0.75,"color":"amber"},{"at":1,"color":"wine"}]}},
            {"id":"leaf","label":"丹枫 · 缘","flow":flow,"ink":{"base":{"size":0.96},"marks":[
                {"arc":if lite{1.}else{0.5},"radius":0.092,"look":{"size":1.21,"gain":1.09}}]},
             "grade":{"stops":if lite{json!([{"at":0,"color":"wine"},{"at":0.35,"color":"rouge"},
                {"at":0.81,"color":"amber"},{"at":1,"color":"silk"}])}else{json!([
                {"at":0,"color":"wine"},{"at":0.16,"color":"rouge"},{"at":0.38,"color":"amber"},
                {"at":0.5,"color":"silk"},{"at":0.59,"color":"amber"},{"at":0.81,"color":"rouge"},{"at":1,"color":"wine"}])}}},
            {"id":"vein","label":"金线 · 脉","flow":flow,"ink":{"base":{"size":0.86}},
             "grade":{"stops":[{"at":0,"color":"amber"},{"at":0.83,"color":"silk"},{"at":1,"color":"rouge"}]}}],
        "master":{"keys":[{"tick":0,"smooth":true,"tone":{"lightness":-0.08}},
          {"tick":85,"smooth":true,"tone":{"saturation":0.9}},{"tick":166,"smooth":true,"tone":{"warmth":0.07,"saturation":1.10}},
          {"tick":203,"smooth":true,"tone":{"lightness":0.045}},{"tick":273,"tone":{"lightness":-0.19,"warmth":-0.18}}]}});
    for (i, row) in doc["emitters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        let id = row["id"].as_str().unwrap();
        let style = match id {
            "spray" | "wood" | "low" | "high" => "bark",
            "light" | "north_mid" | "south_mid" | "east_mid" => "vein",
            _ => "leaf",
        };
        let mut track = json!({"style":style,"rank":i});
        match id {
            "dusk" => {
                track["delay"] = json!(12);
                track["grade"] = json!({"tone":{"hue":-8.}});
            }
            "south" => track["grade"] = json!({"tone":{"hue":14.,"warmth":0.11}}),
            "east" => {
                track["grade"] = json!({"keys":[{"tick":119,"tone":{},"smooth":true},
                {"tick":187,"tone":{"hue":-23,"saturation":1.21},"smooth":true},
                {"tick":243,"tone":{"hue":-8,"lightness":0.08}}]})
            }
            "wood" => track["mask"] = json!([[0, 0.22], [0.53, 0.63], [1, 1.]]),
            _ => (),
        }
        row["refine"] = json!({"color":track});
    }
    let score = Score::read(doc)?;
    score.write(doc)
}

pub(super) fn lesson(doc: &mut Value, name: &str) {
    let pair = |id: &str, label: &str, points: &[V]| {
        let mut p = limb(id, label, points, 6, [3, 0, 200], true);
        p["cadence"]["alive_limit"] = json!(54);
        p
    };
    let mut base = pair(
        "start",
        "第一笔",
        &[
            [-2.27, 2.33, -0.21],
            [-1.38, 3., -0.18],
            [-0.72, 3.17, 0.26],
            [0., 3., 0.],
        ],
    );
    let mut next = pair(
        "end",
        "第二笔",
        &[
            [0.; 3],
            [0.6, 0.34, 0.21],
            [1.27, 0.89, 0.42],
            [2.25, 0.93, 0.36],
        ],
    );
    let mut look = json!({"id":"lantern","label":"秋灯","grade":{"stops":[{"at":0,"color":"rouge"},{"at":1,"color":"silk"}]}});
    let mut b = json!({"style":"lantern","rank":1});
    match name {
        "一色多笔" => {
            base["source"]["settings"]["points"] =
                json!([[-1.58, 2.24, 0], [0, 3.52, 0.42], [1.58, 3.33, -0.26]]);
            next["source"]["settings"]["points"] =
                json!([[-1.58, 2.66, 0], [0, 3.94, 0.42], [1.58, 3.75, -0.26]]);
            look["grade"]["stops"] = json!([{"at":0,"color":"amber"},{"at":0.5,"color":"silk"},{"at":1,"color":"rouge"}]);
            b["reverse"] = json!(true);
        }
        "点染一叶" => {
            base["source"]["settings"]["points"] = json!([
                [-1.4, 2.32, 0],
                [-0.59, 3.67, 0.42],
                [0.76, 3.92, -0.26],
                [1.42, 4.2, 0.]
            ]);
            next["source"]["settings"]["points"] = json!([
                [-1.4, 2.32, 0],
                [-0.22, 2.51, 0.32],
                [0.89, 3.34, -0.09],
                [1.42, 4.2, 0.]
            ]);
            look["flow"] = json!({"mode":"arrival","start":136,"pace":25.,"edge":18});
            b["mask"] = json!([[0, 0.07], [0.4, 0.35], [0.78, 1.0]]);
            b["grade"] = json!({"keys":[{"tick":92,"tone":{},"smooth":true},{"tick":153,"tone":{"hue":-35,"saturation":1.3}}]});
        }
        _ => {
            next["source"]["settings"]["bind"] = json!({"parent":"start","arc":1.});
            look["flow"] = json!({"mode":"branch","start":38,"pace":23,"edge":12,"hold":31});
        }
    }
    doc["color_score"] = json!({"assets":[look],"swatches":autumn_colors()});
    base["refine"] = json!({"color":{"style":"lantern"}});
    next["refine"] = json!({"color":b});
    doc["emitters"] = json!([base, next]);
}
fn group_frost(d: &mut Value) -> Result<()> {
    let ids = d["emitters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_string())
        .collect::<Vec<_>>();
    let stems = extract(d, &ids[..4], "root", "茎叶与蕊")?;
    *d = extract(&stems, &ids[4..], "petals", "十二瓣 · 凝霜")?;
    Ok(())
}
fn light_frost(d: &mut Value) -> Result<()> {
    let mut score = Score::read(d)?;
    score.swatches = serde_json::from_value(autumn_colors())?;
    let petals = score.assets.iter_mut().find(|a| a.id == "petals").unwrap();
    petals.grade = serde_json::from_value(
        json!({"tone":{"mix":0.85},"stops":[{"at":0,"color":"rouge"},
        {"at":0.42,"color":"amber"},{"at":0.86,"color":"silk"},{"at":1,"color":[1.,0.96,0.83]}]}),
    )?;
    petals.flow = Some(serde_json::from_value(
        json!({"mode":"ring","center":[0.20,3.87,0.],
        "axis":[0.26,0.36,0.89],"start":119,"angle":90,"clockwise":true,"span":78,"edge":15}),
    )?);
    score.write(d)
}
pub(super) fn apply(step: &str, doc: &mut Value) -> Result<Option<(u32, usize)>> {
    Ok(Some(match step {
        "染秋起枝" | "初红起枝" => {
            branches(doc, step == "初红起枝");
            (56, 0)
        }
        "勾勒枫叶" => {
            let lite = doc["emitters"][0]["id"] == "spray";
            leaves(doc, lite);
            (118, if lite { 1 } else { 3 })
        }
        "循枝染秋" => {
            let lite = doc["emitters"][0]["id"] == "spray";
            dye(doc, lite)?;
            (167, if lite { 1 } else { 3 })
        }
        "一色多笔" | "点染一叶" | "逐枝入秋" => {
            lesson(doc, step);
            (if step == "点染一叶" { 136 } else { 102 }, 1)
        }
        "合并霜色" => {
            group_frost(doc)?;
            (173, 6)
        }
        "花间循光" => {
            light_frost(doc)?;
            (173, 6)
        }
        _ => return Ok(None),
    }))
}
pub(super) fn offer(d: &Value, l: &[Value]) -> &'static [&'static str] {
    if d["groups"][0]["id"] == "maples" && d.get("color_score").is_none() {
        return match (l[0]["id"].as_str(), l.len()) {
            (Some("wood"), 3) | (Some("spray"), 1) => &["勾勒枫叶"],
            (Some("wood"), 9) | (Some("spray"), 4) => &["循枝染秋"],
            _ => &[],
        };
    }
    if l.len() == 16
        && d["groups"][0]["id"] == "frost"
        && l.iter()
            .all(|e| e["group"] == "frost" && e["refine"].is_object())
    {
        if d.get("color_score").is_none() {
            return &["合并霜色"];
        }
        if d["color_score"]["assets"]
            .as_array()
            .is_some_and(|a| a.len() == 2 && a[1]["id"] == "petals" && !a[1]["flow"].is_object())
            && d["color_score"]["swatches"] == json!([])
        {
            return &["花间循光"];
        }
    }
    &[]
}
