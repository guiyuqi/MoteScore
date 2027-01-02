//! Two forked swallows share a wingbeat. Their original flight and the
//! encounter corrections remain separate and independently editable.
use super::skiff::{blade, curve, dots, schedule};
use super::{V, Value, json};
use anyhow::{Result, ensure};

const SKY: V = [0., 3.15, 0.];
const SLATE: V = [0.19, 0.39, 0.69];
const GLAZE: V = [0.38, 0.84, 1.];
const WHITE: V = [0.99, 0.98, 0.88];
const ROUGE: V = [1., 0.29, 0.09];

pub(super) fn stroke(
    id: &str,
    name: &str,
    path: &[V],
    count: u32,
    timing: [u32; 2],
    palette: [V; 3],
    limit: u32,
) -> Value {
    let mut l = blade(id, name, path, count, timing, palette, limit);
    let settings = &mut l["source"]["settings"];
    settings.as_object_mut().unwrap().remove("wind");
    settings["style"]["width"] = json!([[0, 0], [0.35, 0.041], [0.72, 0.015], [1, 0]]);
    l["cadence"]["minimum"] = json!(count);
    l["transform"]["translation"] = json!({"const":SKY});
    l
}

fn weight(brief: bool, s: f64) -> Value {
    if brief {
        curve(&[(3, 0.11), (23, s), (120, s), (151, s * 0.86), (169, 0.10)])
    } else {
        curve(&[
            (3, 0.12),
            (36, s),
            (118, s * 0.95),
            (175, s * 0.86),
            (231, s),
            (282, s * 0.72),
            (296, 0.11),
        ])
    }
}

pub(super) fn wings(d: &mut Value, brief: bool) {
    d["timeline"]["duration_ticks"] = 320.into();
    let (n, beats, limit) = if brief { (6, 56, 114) } else { (14, 98, 488) };
    let mut layers = vec![];
    for (id, label, sign, start) in [
        ("sickle_l", "左翼 · 青瓷", -1., 3),
        ("sickle_r", "右翼 · 飞白", 1., 4),
    ] {
        // A hooked leading edge and a narrow return make a crescent wing.
        let path = [
            [0.015, 0.05, 0.22],
            [0.24, 0.14, 0.28],
            [0.49, 0.205, 0.235],
            [0.77, 0.19, 0.104],
            [1.065, 0.091, -0.12],
            [1.41, -0.087, -0.61],
            [1.056, -0.028, -0.39],
            [0.79, -0.015, -0.247],
            [0.48, 0.024, -0.154],
            [0.14, -0.023, -0.175],
        ]
        .map(|[x, y, z]| [sign * x, y, z]);
        let mut l = stroke(
            id,
            label,
            if brief { &path[..6] } else { &path },
            n,
            [start, beats],
            [WHITE, GLAZE, SLATE],
            limit,
        );
        if !brief {
            let s = &mut l["source"]["settings"];
            s["style"]["colors"] = json!([
                [0, WHITE],
                [0.19, GLAZE],
                [0.41, [0.22, 0.52, 0.88]],
                [0.56, WHITE],
                [0.69, SLATE],
                [1, [0.35, 0.62, 0.81]]
            ]);
            s["protect"] = json!([0.20, 0.56]);
            s["style"]["grain"] = json!([
                [0, 0.87],
                [0.19, 1.06],
                [0.56, 0.72],
                [0.77, 0.67],
                [1, 0.86]
            ]);
        }
        l["output"]["config"]["scale"] = weight(brief, if brief { 0.49 } else { 0.59 });
        layers.push(l);
    }
    d["emitters"] = layers.into();
}

pub(super) fn tail(d: &mut Value, brief: bool) {
    let mut new = vec![];
    let sched = schedule(5, if brief { 56 } else { 98 });
    if brief {
        let mut l = dots(
            "split",
            "双剪",
            &sched,
            &[
                [-0.09, 0., -0.38],
                [-0.33, 0.10, -0.91],
                [0.09, 0., -0.38],
                [0.33, 0.10, -0.91],
            ],
            GLAZE,
            0.39,
        );
        l["output"]["config"]["scale"] = weight(true, 0.44);
        new.push(l);
    } else {
        for (id, label, q) in [("fork_l", "长剪 · 左", -1.), ("fork_r", "长剪 · 右", 1.)] {
            let path = [
                [0.02, -0.02, -0.22],
                [0.095, 0., -0.51],
                [0.24, 0.06, -0.79],
                [0.51, 0.19, -1.19],
            ]
            .map(|[x, y, z]| [x * q, y, z]);
            let mut l = stroke(id, label, &path, 5, [5, 98], [WHITE, SLATE, GLAZE], 488);
            l["output"]["config"]["scale"] = weight(false, 0.5);
            new.push(l);
        }
        let mut spine = dots(
            "spine",
            "雪腹",
            &sched,
            &[
                [0., -0.019, -0.36],
                [0., -0.041, -0.14],
                [0., -0.032, 0.07],
                [0., 0.025, 0.33],
            ],
            WHITE,
            0.6,
        );
        spine["output"]["config"]["scale"] = weight(false, 0.62);
        new.push(spine);
    }
    let mut throat = dots(
        "throat",
        "朱喉",
        &sched,
        &[[0., 0.092, 0.42], [0., 0.07, 0.56]],
        ROUGE,
        0.59,
    );
    throat["output"]["config"]["scale"] = weight(brief, if brief { 0.44 } else { 0.66 });
    new.push(throat);
    for layer in &mut new {
        layer["transform"]["translation"] = json!({"const":SKY});
    }
    d["emitters"].as_array_mut().unwrap().extend(new);
}

pub(super) fn beat(d: &mut Value, brief: bool) {
    let layers = d["emitters"].as_array_mut().unwrap();
    // Two quick strokes, then a shallow glide as the pair passes.
    for (i, q) in [-1., 1.].into_iter().enumerate() {
        let poses = [
            (3, 15.),
            (16, -18.),
            (30, 34.),
            (42, -21.),
            (55, 28.),
            (66, -15.),
            (78, 29.),
            (89, -16.),
            (105, 27.),
            (113, 7.),
            (129, 3.),
            (141, 26.),
            (153, -16.),
            (162, 27.),
            (174, -12.),
            (189, 21.),
            (207, 5.),
            (221, -7.),
            (231, 29.),
            (242, -15.),
            (256, 32.),
            (268, -18.),
            (282, 24.),
            (297, 3.),
        ]
        .map(|(t, r)| (t, [0., 0., q * r]));
        layers[i]["transform"]["rotation_deg"] = curve(if brief { &poses[..14] } else { &poses });
        if !brief {
            layers[i + 2]["transform"]["rotation_deg"] = curve(&[
                (5, [0., 0., 0.]),
                (84, [0., q * 6., 0.]),
                (120, [0., q * 15., 0.]),
                (163, [0., 0., 0.]),
                (217, [0., q * 11., 0.]),
                (260, [0., 0., 0.]),
                (296, [0., q * 4., 0.]),
            ]);
        }
    }
    let ids = layers.iter().map(|l| &l["id"]).collect::<Vec<_>>();
    d["components"] =
        json!([{"id":"swift","label":"剪尾燕","layers":ids,"pivot":SKY,"instances":[]}]);
}

// Author both shoulders in the same space. Convert the second to the
// component's local coordinates so editing the flight still moves both.
fn relative(p: V, q: V, [pitch, yaw, roll]: V) -> V {
    let trig = |v: f64| (libm::cos(v.to_radians()), libm::sin(v.to_radians()));
    let [x, y, z] = std::array::from_fn(|i| q[i] - p[i]);
    let (c, s) = trig(yaw);
    let (x, z) = (c * x - s * z, s * x + c * z);
    let (c, s) = trig(pitch);
    let (y, z) = (c * y - s * z, s * y + c * z);
    let (c, s) = trig(roll);
    [x * c + y * s, y * c - x * s, z].map(|v| libm::round(v * 10000.) / 10000.)
}

fn duet(d: &mut Value, brief: bool) {
    let mut lead = vec![];
    let mut peer = vec![];
    // Tick, Azure shoulder, second shoulder, Azure pose, relative heading
    // and bank. The third act is deliberately absent in the short study.
    let opening = [
        (
            0,
            [-3.46, 1.15, -3.68],
            [3.55, -0.54, -3.38],
            [-15., 15., -9.],
            -32.,
            16.,
        ),
        (
            24,
            [-2.97, 0.69, -2.41],
            [2.84, -0.09, -2.5],
            [-18., 18., -6.],
            -38.,
            13.,
        ),
        (
            42,
            [-2.56, 0.17, -1.30],
            [2.4, 0.46, -1.51],
            [-23., 11., -3.],
            -26.,
            8.,
        ),
        (
            66,
            [-2.1, -0.29, -0.28],
            [2.04, 0.32, -0.57],
            [-19., 14., 6.],
            -33.,
            -13.,
        ),
        (
            90,
            [-1.68, -0.54, 0.4],
            [1.68, 0.09, -0.36],
            [-16., 37., 18.],
            -84.,
            -4.,
        ),
        (
            105,
            [-1.03, -0.5, 0.68],
            [1., -0.29, -0.42],
            [-12., 70., 19.],
            -147.,
            6.,
        ),
        (
            120,
            [0., -0.37, 0.74],
            [0., -0.37, -0.4],
            [-4., 89., 13.],
            -180.,
            0.,
        ),
        (
            135,
            [1.29, -0.45, 0.52],
            [-1.17, -0.13, -0.15],
            [2., 107., 14.],
            -180.,
            6.,
        ),
    ];
    let finish = [
        (
            153,
            [2.08, -0.35, -0.14],
            [-1.94, 0.45, 0.24],
            [6., 155., 19.],
            -176.,
            2.,
        ),
        (
            174,
            [1.55, 0.23, -1.43],
            [-1.38, 0.91, 1.09],
            [23., 217., 24.],
            -179.,
            4.,
        ),
        (
            192,
            [0.15, 0.61, -2.25],
            [-0.37, 0.34, 1.13],
            [7., 266., 13.],
            -176.,
            5.,
        ),
        (
            210,
            [-1.24, 0.5, -1.39],
            [1.35, -0.49, 0.45],
            [-11., 320., 12.],
            -160.,
            8.,
        ),
        (
            222,
            [-1.66, 0.16, -0.71],
            [1.84, -0.86, 0.13],
            [-21., 350., 5.],
            -76.,
            -5.,
        ),
        (
            231,
            [-1.82, 0.15, -0.06],
            [1.95, -0.83, 0.33],
            [-24., 367., -4.],
            -9.,
            -4.,
        ),
        (
            252,
            [-1.24, 0.41, 0.91],
            [2.51, -0.26, 0.69],
            [18., 403., -13.],
            -4.,
            18.,
        ),
        (
            270,
            [-0.27, 1.03, 0.31],
            [3.12, 0.36, 0.07],
            [19., 466., -8.],
            0.,
            9.,
        ),
        (
            294,
            [1.1, 1.87, -1.43],
            [3.88, 1.38, -1.72],
            [22., 514., -3.],
            0.,
            7.,
        ),
        (
            309,
            [1.39, 2.04, -2.31],
            [4.1, 1.76, -2.76],
            [21., 520., -2.],
            0.,
            4.,
        ),
    ];
    let pass = [
        (
            153,
            [2.99, -0.23, 0.07],
            [-2.68, 0.4, -0.23],
            [9., 115., 5.],
            -188.,
            4.,
        ),
        (
            174,
            [4.61, 0.76, -0.86],
            [-4.52, 1.13, -1.41],
            [18., 136., 1.],
            -216.,
            -6.,
        ),
    ];
    let exit = if brief {
        pass.as_slice()
    } else {
        finish.as_slice()
    };
    for &(t, p, q, r, yaw, bank) in opening.iter().chain(exit) {
        lead.push(json!({"tick":t,"offset":p,"rotation":r}));
        peer.push(json!({"tick":t,"offset":relative(p,q,r),"rotation":[0.,yaw,bank]}));
    }
    let g = &mut d["components"][0];
    g["motion"] = json!({"keys":lead});
    g["instances"] = json!([{"id":"wingmate","tint":[2.58,0.82,0.48],"timing":{"start":3},"motion":{"keys":peer}}]);
}

fn exercise(d: &mut Value, name: &str) {
    d["timeline"]["duration_ticks"] = 320.into();
    let path = [
        [-0.52, -0.16, -0.09],
        [-0.28, 0.1, 0.12],
        [0., 0.17, 0.22],
        [0.26, 0.1, 0.13],
        [0.52, -0.16, -0.09],
    ];
    let mark = stroke("arc", "半弧", &path, 6, [3, 79], [SLATE, WHITE, GLAZE], 54);
    d["emitters"] = json!([mark]);
    let (source, copy) = match name {
        "让行" => (
            json!({"keys":[{"tick":3,"offset":[-3.,0.,0.]},{"tick":120},{"tick":237,"offset":[3.,0.,0.]}]}),
            json!({"keys":[{"tick":3,"offset":[6.,0.,0.]},{"tick":120},{"tick":237,"offset":[-6.,0.,0.]}]}),
        ),
        "环绕" => (
            json!({"keys":[{"tick":3}]}),
            json!({"keys":[{"tick":3,"offset":[2.,0.42,0.]}]}),
        ),
        _ => (
            json!({"keys":[{"tick":3,"offset":[-1.46,-0.6,0.]},{"tick":120,"offset":[-0.52,0.23,0.]},{"tick":237,"offset":[-1.46,0.71,0.]}]}),
            json!({"keys":[{"tick":3,"offset":[3.28,0.,0.]}]}),
        ),
    };
    d["components"] = json!([{"id":"ink","label":name,"layers":["arc"],"pivot":SKY,
        "motion":source,"instances":[{"id":"second","tint":[2.58,0.82,0.48],"motion":copy}]}]);
}

pub(super) fn settings(name: &str) -> Value {
    match name {
        "让行" => json!({"mode":"lift","gap":1.2,"limit":1.55}),
        "环绕" => json!({"mode":"rules","limit":4.1,"rules":[
            {"kind":"orbit","member":"second","target":"ink","start":6,"end":234,"radius":2.,"turns":1.,"offset":[2.,0.42,0.]}
        ]}),
        "交会" => json!({"mode":"rules","limit":2.8,"rules":[
            {"kind":"meet","member":"second","target":"ink","start":45,"end":195,"offset":[1.04,0.,0.]}
        ]}),
        "燕影相随" => json!({"mode":"rules","limit":2.,"rules":[
            {"kind":"meet","member":"wingmate","target":"swift","start":90,"end":150,"offset":[0.,1.49,-1.14]},
            {"kind":"follow","member":"wingmate","target":"swift","start":224,"end":282,"offset":[3.63,-0.9,0.08]}
        ]}),
        "隔空擦肩" => json!({"mode":"rules","limit":2.,"rules":[
            {"kind":"meet","member":"wingmate","target":"swift","start":90,"end":150,"offset":[0.,1.49,-1.14]}
        ]}),
        "三雁错羽" => json!({"mode":"space","view":"side","gap":1.25,"limit":1.6}),
        "三雁远航" => json!({"mode":"auto","view":"side","gap":0.45,"limit":1.6}),
        _ => Value::Null,
    }
}

// UI steps

/// Offer only the next construction step. Do not erase a hand-edited
/// formation, a prior encounter or another group in the open document.
pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    let Some(rows) = d["emitters"].as_array() else {
        return &[];
    };
    let first = &d["emitters"][0];
    let c = &d["components"][0];
    if c.get("formation").is_some()
        || c.get("encounter").is_some()
        || d["components"].as_array().is_some_and(|v| v.len() != 1)
    {
        return &[];
    }
    let pair = |index: usize, id: &str| c["instances"][index]["id"] == id;
    if c["id"] == "goose"
        && c["motion"].is_object()
        && first["id"] == "port"
        && pair(0, "west")
        && pair(1, "east")
        && c["instances"].as_array().is_some_and(|v| v.len() == 2)
    {
        return &["三雁错羽", "三雁远航"];
    }
    if first["id"] != "sickle_l"
        || d["emitters"][1]["id"] != "sickle_r"
        || rows[..2]
            .iter()
            .any(|e| e["source"]["kind"] != "ink_stroke")
    {
        return &[];
    }
    let brief = first["source"]["settings"]["count"] == 6;
    if d.get("components").is_none() {
        return if rows.len() == 2 {
            &["剪尾朱喉"]
        } else if rows.len() == if brief { 4 } else { 6 }
            && rows.last().is_some_and(|v| v["id"] == "throat")
            && rows[0..2]
                .iter()
                .all(|l| l["transform"].get("rotation_deg").is_none())
        {
            &["掠水振翅"]
        } else {
            &[]
        };
    }
    if c["id"] == "swift" {
        let Some(parts) = c["instances"].as_array() else {
            return &[];
        };
        if c.get("motion").is_none() && parts.is_empty() {
            return if brief {
                &["两燕相向"]
            } else {
                &["燕影追逐"]
            };
        }
        if c["motion"].is_object() && parts.len() == 1 && pair(0, "wingmate") {
            return if brief {
                &["隔空擦肩"]
            } else {
                &["燕影相随"]
            };
        }
    }
    &[]
}

pub(super) fn apply(name: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    let brief = d["emitters"][0]["source"]["settings"]["count"] == 6;
    let mut work = match name {
        "双燕弯翼" | "擦肩弯翼" => {
            ensure!(
                d["emitters"][0]["id"] == "empty_canvas"
                    && d["emitters"].as_array().is_some_and(|v| v.len() == 1)
                    && d.get("components").is_none(),
                "请从空白造型开始"
            );
            wings(d, name == "擦肩弯翼");
            return Ok(Some((66, 0)));
        }
        "让行" | "交会" | "环绕" => {
            let mut blank = json!({});
            super::study("一笔起线", &mut blank);
            ensure!(
                d["emitters"] == blank["emitters"] && d.get("components").is_none(),
                "请从空白造型点「一笔起线」"
            );
            let mut draft = d.clone();
            exercise(&mut draft, name);
            draft
        }
        "剪尾朱喉" | "掠水振翅" | "两燕相向" | "燕影追逐" | "隔空擦肩" | "燕影相随"
        | "三雁错羽" | "三雁远航" => {
            ensure!(offer(d).contains(&name), "前一步尚未完成，或已手工修改组件");
            match name {
                "剪尾朱喉" => tail(d, brief),
                "掠水振翅" => beat(d, brief),
                "两燕相向" | "燕影追逐" => duet(d, brief),
                _ => {
                    solve(d, name)?;
                    return Ok(Some((if name.starts_with("三雁") { 135 } else { 120 }, 0)));
                }
            }
            return Ok(Some((66, 0)));
        }
        _ => return Ok(None),
    };
    solve(&mut work, name)?;
    *d = work;
    Ok(Some((if name == "环绕" { 60 } else { 120 }, 0)))
}

fn solve(d: &mut Value, name: &str) -> Result<()> {
    use mcfx::effect::component::encounter;
    let id = d["components"][0]["id"].as_str().unwrap_or("");
    let settings = serde_json::from_value(settings(name))?;
    let (report, plan) = encounter::plan(d, id, &settings)?;
    ensure!(report["changed"] == true, "当前轨迹没有可用修正，保留原作");
    *d = plan;
    Ok(())
}

#[test]
fn swallow91_edited_duet_does_not_overwrite_user_copies() -> Result<()> {
    let mut d = json!({"emitters":[{"id":"empty_canvas"}]});
    for name in ["双燕弯翼", "剪尾朱喉", "掠水振翅"] {
        apply(name, &mut d)?;
    }
    assert_eq!(offer(&d), &["燕影追逐"]);
    d["components"][0]["instances"] = json!([{"id":"extra"}]);
    let manual = d.clone();
    assert!(apply("燕影追逐", &mut d).is_err());
    assert_eq!(manual, d);
    assert!(offer(&d).is_empty());
    Ok(())
}
