//! Flexible ink. The drawing remains editable after each step. Attachments use
//! the original arc, independently of the selected particle density.
use super::{GOLD, JADE, LIGHT, V, Value, json, stroke, willow};

const DEEP: V = [0.035, 0.26, 0.32];
const CELADON: V = [0.47, 0.97, 0.51];
const CITRON: V = [0.96, 1., 0.46];
const AMBER: V = [1., 0.34, 0.055];
const BLADE: [V; 5] = [
    [0.; 3],
    [0.28, 0.06, 0.07],
    [0.61, 0.035, 0.18],
    [0.96, -0.14, 0.22],
    [1.27, -0.48, 0.13],
];

fn motion(keys: &[(u32, V)], pin: f64, delay: u32, length: f64) -> Value {
    json!({"keys":keys.iter().map(|(tick,delta)|json!({"tick":tick,"delta":delta})).collect::<Vec<_>>(),
        "pin":pin,"weight":1., "rebound":0.23, "delay":delay, "length":length})
}

fn paint(mut layer: Value, light: bool) -> Value {
    layer["group"] = json!("bamboo");
    layer["schedule"]["interval_ticks"] = json!(if light { 3 } else { 2 });
    layer["cadence"]["alive_limit"] = json!(if light { 114 } else { 488 });
    layer["cadence"]["screen"]["balance"] = json!("joint");
    layer
}

fn stem(doc: &mut Value, light: bool) {
    let path = if light {
        [
            [-2.25, -1.17, -0.45],
            [-1.34, -0.26, -0.22],
            [-0.21, 0.52, -0.12],
            [0.39, 0.73, 0.13],
            [1.25, 0.86, 0.28],
        ]
    } else {
        [
            [-1.15, -2.62, -0.47],
            [-0.74, -1.46, -0.25],
            [-0.27, -0.71, 0.18],
            [0.18, 0.64, 0.21],
            [0.84, 2.33, -0.04],
        ]
    };
    let mut base = paint(
        stroke(
            "culm",
            "墨竹",
            &path,
            if light { 12 } else { 18 },
            [4, 48, if light { 239 } else { 244 }],
            [DEEP, JADE, CELADON],
        ),
        light,
    );
    let s = &mut base["source"]["settings"];
    s["protect"] = if light {
        json!([0.59, 0.96])
    } else {
        json!([0.4, 0.68])
    };
    // Pause at bamboo nodes with short bright dashes and a narrower shaft.
    s["style"]["width"] = json!([
        [0, 0.19],
        [0.37, 0.083],
        [0.4, 0.24],
        [0.44, 0.084],
        [0.65, 0.077],
        [0.68, 0.21],
        [0.72, 0.057],
        [1, 0.013]
    ]);
    s["style"]["colors"] = json!([
        [0, DEEP],
        [0.37, JADE],
        [0.4, CITRON],
        [0.43, DEEP],
        [0.65, JADE],
        [0.68, LIGHT],
        [0.71, DEEP],
        [1, CELADON]
    ]);
    base["cadence"]["screen"]["priority"] = json!(100);
    doc["timeline"]["duration_ticks"] = json!(320);
    doc["groups"] =
        json!([{"id":"bamboo","label":"清篁","transform":{"translation":{"const":[0.,3.23,0.]}}}]);
    doc["emitters"] = json!([base]);
}

fn branches(doc: &mut Value) {
    for (id, label, path, arc, count, start) in [
        (
            "low",
            "侧生 · 低枝",
            [
                [0.; 3],
                [-0.46, 0.56, 0.06],
                [-0.78, 0.74, 0.20],
                [-1.38, 0.96, 0.58],
                [-1.79, 1.24, 0.8],
            ],
            0.4,
            10,
            35,
        ),
        (
            "high",
            "斜上 · 高枝",
            [
                [0.; 3],
                [0.56, 0.49, -0.12],
                [0.86, 0.54, -0.35],
                [1.18, 0.49, -0.49],
                [1.83, 0.68, -0.74],
            ],
            0.68,
            12,
            45,
        ),
    ] {
        let mut branch = paint(
            stroke(
                id,
                label,
                &path,
                count,
                [start, 29, if id == "high" { 242 } else { 238 }],
                [DEEP, JADE, LIGHT],
            ),
            false,
        );
        let s = &mut branch["source"]["settings"];
        s["bind"] = json!({"parent":"culm","arc":arc,"tangent":true});
        s["protect"] = json!([0.57, 0.82]);
        branch["cadence"]["screen"]["priority"] = json!(90);
        doc["emitters"].as_array_mut().unwrap().push(branch);
    }
}

fn foliage(doc: &mut Value, light: bool) {
    let branches = [
        ("blade", "叶 · 初青", "low", 0.57, 147., 1., 8, 60),
        ("tip", "叶 · 点翠", "low", 1., 209., 0.86, 8, 67),
        ("dew", "叶 · 金露", "low", 0.82, -96., 0.98, 8, 72),
        ("sky", "叶 · 空碧", "high", 0.57, 63., 0.94, 7, 77),
        ("rain", "叶 · 雨影", "high", 0.82, -55., 1.12, 8, 82),
        ("sun", "叶 · 暖阳", "high", 1., 6., 0.89, 8, 87),
    ];
    let single = [
        ("blade", "叶 · 初青", "culm", 0.59, 64., 1.16, 7, 35),
        ("dew", "叶 · 金露", "culm", 0.96, -46., 1.21, 8, 51),
    ];
    for &(id, label, parent, arc, angle, scale, n, start) in
        if light { &single[..] } else { &branches[..] }
    {
        let colors = match id {
            "sun" | "dew" => [CITRON, GOLD, AMBER],
            "rain" | "tip" => [DEEP, JADE, LIGHT],
            _ => [JADE, CELADON, CITRON],
        };
        let mut mark = paint(
            stroke(
                id,
                label,
                &BLADE,
                n,
                [start, 24, if light { 220 } else { 232 }],
                colors,
            ),
            light,
        );
        let s = &mut mark["source"]["settings"];
        s["bind"] = json!({"parent":parent,"arc":arc,"angle":angle,"scale":scale,"tangent":true});
        if id != "blade" {
            s["bind"]["master"] = json!("blade");
        }
        s["style"]["width"] = json!([[0, 0.], [0.24, 0.11], [0.51, 0.21], [0.74, 0.13], [1., 0.]]);
        s["style"]["grain"] = json!([[0, 0.55], [0.33, 1.14], [0.65, 1.02], [1, 0.38]]);
        mark["cadence"]["screen"]["priority"] =
            json!(if id == "dew" || id == "sun" { 85 } else { 65 });
        doc["emitters"].as_array_mut().unwrap().push(mark);
    }
}

fn gust(doc: &mut Value) {
    for (i, p) in doc["emitters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        let name = p["id"].as_str().unwrap().to_owned();
        let s = &mut p["source"]["settings"];
        let (amount, delay, pin) = match name.as_str() {
            "culm" => (1.08, 11, 0.12),
            "low" => (0.48, 16, 0.),
            "high" => (0.37, 17, 0.),
            _ => (0.28, 18 + i as u32, 0.),
        };
        let delta = |x, y, z| [amount * x, amount * y, amount * z];
        s["flex"] = motion(
            &[
                (0, [0.; 3]),
                (96, [0.; 3]),
                (119, delta(0.37, -0.1, -0.08)),
                (146, delta(1., -0.28, -0.29)),
                (171, delta(-0.38, 0.07, 0.18)),
                (195, delta(0.2, -0.07, -0.11)),
                (223, [0.; 3]),
            ],
            pin,
            delay,
            0.88,
        );
        let (release, spin, gravity) = match name.as_str() {
            "dew" => (142, -2.41, [0.00019, -0.00037, -0.00014]),
            "sun" => (164, 1.83, [-0.00009, -0.00073, 0.00025]),
            _ => continue,
        };
        let bind = &mut s["bind"];
        bind["release"] = json!(release);
        bind["spin"] = json!(spin);
        bind["inherit"] = json!(0.54);
        bind["gravity"] = json!(gravity);
    }
}

fn practice(doc: &mut Value, step: &str) {
    let path = [
        [-2.17, -1., -0.28],
        [-1.32, -0.27, -0.18],
        [-0.48, 0.35, 0.09],
        [0.18, 0.56, 0.25],
        [1.27, 0.8, 0.38],
    ];
    let alone = step == "定根弯梢";
    let mut p = stroke(
        "branch",
        "定根",
        &path,
        if alone { 12 } else { 6 },
        [3, 0, 200],
        [DEEP, JADE, LIGHT],
    );
    p["source"]["settings"]["flex"] = motion(
        &[
            (0, [0.; 3]),
            (45, [0.; 3]),
            (102, [0.59, -1.46, 0.46]),
            (147, [-0.24, 0.47, -0.25]),
            (193, [0.; 3]),
        ],
        0.14,
        9,
        0.83,
    );
    let mut layers = vec![p];
    if !alone {
        for (id, name, arc, angle) in [
            ("first", "叶 · 远", 0.57, 72.),
            ("second", "叶 · 中", 0.78, -56.),
            ("third", "叶 · 近", 1., 14.),
        ] {
            let colors = if id == "second" {
                [CITRON, GOLD, AMBER]
            } else {
                [JADE, CELADON, LIGHT]
            };
            let mut leaf = stroke(id, name, &BLADE, 6, [3, 0, 200], colors);
            let s = &mut leaf["source"]["settings"];
            s["style"]["width"] = json!([[0., 0.], [0.5, 0.16], [1., 0.]]);
            s["bind"] = json!({"parent":"branch","arc":arc,"angle":angle,"tangent":true});
            if id != "first" {
                s["bind"]["master"] = json!("first");
            }
            if id == "second" && step == "风过叶落" {
                let b = &mut s["bind"];
                b["release"] = json!(96);
                b["spin"] = json!(2.3);
                b["inherit"] = json!(0.78);
                b["gravity"] = json!([0.00015, -0.00017, 0.0001]);
            }
            layers.push(leaf);
        }
    }
    for p in &mut layers {
        if p["id"] == "second" || p["id"] == "third" {
            p["schedule"]["start_tick"] = json!(6);
        }
        p["schedule"]["interval_ticks"] = json!(if alone { 3 } else { 6 });
        p["group"] = json!("practice");
    }
    doc["groups"] = json!([{"id":"practice","label":"练习","transform":{"translation":{"const":[0.,3.23,0.]}}}]);
    doc["emitters"] = json!(layers);
}

fn bend_willow(layers: &mut [Value]) {
    for (p, (amount, delay)) in
        layers[2..6]
            .iter_mut()
            .zip([(0.96, 7), (0.87, 12), (0.58, 11), (0.48, 17)])
    {
        let d = |x, y, z| [x * amount, y * amount, z * amount];
        p["source"]["settings"]["flex"] = motion(
            &[
                (0, [0.; 3]),
                (70, [0.; 3]),
                (105, d(0.39, 0.04, 0.14)),
                (128, d(1., 0.16, 0.3)),
                (150, d(-0.73, 0.23, -0.27)),
                (175, d(0.39, 0.04, 0.08)),
                (210, d(-0.13, 0.02, -0.08)),
                (232, [0.; 3]),
            ],
            0.025,
            delay,
            0.84,
        );
    }
}

fn follow_willow(layers: &mut [Value]) {
    // The leaf stalk coincides with knot 3 of each bending willow. These are
    // the two rest-arc fractions of that knot under the fixed path subdivision.
    for (i, parent, arc, release, spin) in [
        (6, "deep", 0.22416411684498228, 143, -1.36),
        (7, "pale", 0.2212069067652187, 152, 1.75),
    ] {
        layers[i]["transform"] = json!({});
        layers[i]["source"]["settings"]["bind"] = json!({"parent":parent,"arc":arc,"tangent":true,
            "release":release,"inherit":0.21,"gravity":[0.00046,-0.00036,-0.00014],"spin":spin});
    }
}

pub(super) fn apply(step: &str, doc: &mut Value) -> Option<(u32, usize)> {
    match step {
        "风竹立竿" | "一枝起笔" => {
            stem(doc, step == "一枝起笔");
            Some((54, 0))
        }
        "竹节分枝" => {
            branches(doc);
            Some((78, 1))
        }
        "落笔成叶" => {
            let n = doc["emitters"].as_array()?.len();
            foliage(doc, n == 1);
            Some((116, n))
        }
        "柔枝迎风" => {
            gust(doc);
            Some((154, 0))
        }
        "定根弯梢" | "一枝三叶" | "风过叶落" => {
            practice(doc, step);
            Some((96, 0))
        }
        "柳丝柔弯" => {
            bend_willow(doc["emitters"].as_array_mut()?);
            Some((132, 2))
        }
        "金叶随枝" => {
            follow_willow(doc["emitters"].as_array_mut()?);
            Some((132, 6))
        }
        _ => None,
    }
}

pub(super) fn offer(layers: &[Value]) -> &'static [&'static str] {
    if layers.iter().any(|p| p["group"] != "bamboo") {
        return &[];
    }
    let ids = layers
        .iter()
        .filter_map(|p| p["id"].as_str())
        .collect::<Vec<_>>();
    match ids.as_slice() {
        ["culm"] if layers[0]["schedule"]["interval_ticks"] == 2 => &["竹节分枝"],
        ["culm"] | ["culm", "low", "high"] => &["落笔成叶"],
        ["culm", "blade", "dew"]
        | [
            "culm",
            "low",
            "high",
            "blade",
            "tip",
            "dew",
            "sky",
            "rain",
            "sun",
        ] if layers.iter().all(|p| {
            let s = &p["source"]["settings"];
            s.get("flex").is_none()
                && (p["id"] == "culm" || s["bind"]["parent"].is_string())
                && ["release", "gravity", "inherit", "spin"]
                    .iter()
                    .all(|k| s["bind"].get(k).is_none())
        }) =>
        {
            &["柔枝迎风"]
        }
        _ => &[],
    }
}

pub(super) fn willow_offer(layers: &[Value]) -> &'static [&'static str] {
    let next = willow::offer(layers);
    if !next.is_empty()
        || layers.len() != 8
        || layers[0]["group"] != "willow"
        || layers[2]["transform"]["rotation_deg"]
            .get("keyframes")
            .is_none()
    {
        return next;
    }
    // Never replace a hand-drawn motion or move an edited leaf by reapplying
    // the controlled A/B/C conversion. Edit those bindings in the inspector.
    static REFERENCE: std::sync::LazyLock<[Vec<Value>; 2]> = std::sync::LazyLock::new(|| {
        let mut expected = json!({});
        for step in ["风柳起枝", "写垂丝", "点金叶", "风起叶落"] {
            willow::apply(step, &mut expected).unwrap();
        }
        let original = expected["emitters"].take().as_array().unwrap().clone();
        let mut bent = original.clone();
        bend_willow(&mut bent);
        [original, bent]
    });
    if layers == REFERENCE[0] {
        &["柳丝柔弯"]
    } else if layers == REFERENCE[1] {
        &["金叶随枝"]
    } else {
        &[]
    }
}

#[test]
fn reed77_conversions_preserve_edited_branches_and_manual_animations() {
    let mut d: Value =
        serde_json::from_slice(include_bytes!("../../../../examples/liu77_b.mcfx.json")).unwrap();
    assert_eq!(
        willow_offer(d["emitters"].as_array().unwrap()),
        &["金叶随枝"]
    );
    d["emitters"][6]["transform"]["translation"]["keyframes"][0]["value"][0] = json!(9.);
    assert!(willow_offer(d["emitters"].as_array().unwrap()).is_empty());
    let mut bamboo = json!({});
    for step in ["一枝起笔", "落笔成叶"] {
        apply(step, &mut bamboo).unwrap();
    }
    assert_eq!(offer(bamboo["emitters"].as_array().unwrap()), &["柔枝迎风"]);
    bamboo["emitters"][2]["source"]["settings"]["bind"]["release"] = json!(150);
    assert!(offer(bamboo["emitters"].as_array().unwrap()).is_empty());
}
