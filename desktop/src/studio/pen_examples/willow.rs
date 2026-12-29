//! Write the branches first, then give each twig its own delay. The two
//! gold leaves share the stem's local coordinates until the gust frees them.
use super::{GOLD, JADE, V, Value, json, keyed, stroke};

const INK: V = [0.07, 0.36, 0.48];
const PEAR: V = [0.68, 1., 0.21];
const CREAM: V = [1., 0.95, 0.74];
const LEFT: V = [-1.54, 1.89, -0.27];
const FORK: V = [-0.34, 1.72, 0.03];
const RIGHT: V = [0.85, 1.94, 0.34];
const TIP: V = [2.59, 1.52, 0.08];
const BUD: V = [-0.16, -1.49, 0.11];

fn branch(mut p: Value, pivot: V, light: bool, priority: u32) -> Value {
    p["group"] = json!("willow");
    p["transform"]["translation"] = json!({"const":pivot});
    p["schedule"]["interval_ticks"] = json!(if light { 3 } else { 2 });
    p["cadence"]["alive_limit"] = json!(if light { 114 } else { 488 });
    let screen = &mut p["cadence"]["screen"];
    screen["group"] = json!("spring");
    screen["priority"] = json!(priority);
    screen["lend"] = json!(if priority == 50 && !light { 0.18 } else { 0. });
    screen["balance"] = json!("joint");
    p
}

fn bark(doc: &mut Value, light: bool) {
    doc["timeline"]["duration_ticks"] = json!(320);
    doc["groups"] =
        json!([{"id":"willow","label":"临水","transform":{"translation":{"const":[0.,3.23,0.]}}}]);
    let mut base = stroke(
        "bark",
        "斜枝",
        if light {
            &[LEFT, FORK, RIGHT]
        } else {
            &[[-3.18, 1.13, -0.41], [-2.24, 1.78, -0.38], LEFT, FORK]
        },
        if light { 4 } else { 9 },
        [4, 32, if light { 224 } else { 212 }],
        [INK, JADE, CREAM],
    );
    base["source"]["settings"]["style"]["width"] = json!([[0, 0.16], [0.46, 0.052], [1, 0.011]]);
    let mut layers = vec![branch(base, [0.; 3], light, 50)];
    if !light {
        let b = stroke(
            "tip",
            "探春",
            &[FORK, [0.25, 1.82, 0.21], RIGHT, [1.95, 1.67, 0.27], TIP],
            10,
            [13, 32, 216],
            [CREAM, JADE, INK],
        );
        layers.push(branch(b, [0.; 3], false, 50));
    }
    doc["emitters"] = json!(layers);
}

fn shoots(doc: &mut Value, light: bool) {
    let layers = doc["emitters"].as_array_mut().unwrap();
    for (id, name, root, start, tip, colors) in [
        (
            "deep",
            "深碧 · 垂丝",
            LEFT,
            26,
            [0.14, -4.23, 0.22],
            [INK, JADE, PEAR],
        ),
        (
            "pale",
            "新绿 · 垂丝",
            RIGHT,
            if light { 30 } else { 31 },
            [0.63, -3.82, -0.54],
            [JADE, PEAR, CREAM],
        ),
    ] {
        let wide = [
            [0.; 3],
            [-0.12, -0.42, 0.01],
            [-0.06, -0.91, 0.09],
            BUD,
            [-0.33, -2.41, 0.10],
            [-0.12, -3.12, 0.14],
            tip,
        ];
        let full = [
            [0.; 3],
            [-0.12, -0.42, 0.01],
            [-0.06, -0.91, 0.09],
            BUD,
            [0.21, -2.02, 0.29],
            [-0.19, -1.61, 0.11],
            [-0.33, -2.41, 0.10],
            [-0.74, -2.96, -0.06],
            [-0.28, -2.51, 0.11],
            [-0.12, -3.12, 0.14],
            tip,
        ];
        let mut p = stroke(
            id,
            name,
            if light { &wide } else { &full },
            if light { 8 } else { 18 },
            [
                start,
                if light { 58 } else { 50 },
                if !light && id == "deep" { 231 } else { 228 },
            ],
            colors,
        );
        let s = &mut p["source"]["settings"];
        s["smooth"] = json!(0.48);
        if light {
            s["protect"] = json!([0.14, 0.35, 0.54, 0.78]);
        }
        s["style"]["width"] = json!([[0, 0], [0.29, 0.044], [0.5, 0.021], [0.85, 0.086], [1, 0]]);
        p["cadence"]["screen"]["rules"] = json!([{"action":"essential","arc":[0.79,1.]}]);
        if light {
            p["output"]["config"]["scale"]["const"] = json!(0.83);
        }
        layers.push(branch(p, root, light, 95));
    }
    if !light {
        for (id, name, root, path, count, write, colors) in [
            (
                "curl",
                "回青",
                FORK,
                [
                    [0.; 3],
                    [-0.27, -0.83, 0.18],
                    [-0.05, -1.71, 0.26],
                    [0.29, -2.18, 0.65],
                    [0.2, -2.89, 0.83],
                ],
                11,
                [61, 43, 251],
                [JADE, PEAR, JADE],
            ),
            (
                "silk",
                "远丝",
                TIP,
                [
                    [0.; 3],
                    [0.12, -0.73, -0.26],
                    [0.03, -1.43, -0.59],
                    [-0.27, -2.08, -0.77],
                    [-0.48, -2.63, -0.74],
                ],
                9,
                [66, 38, 246],
                [INK, JADE, CREAM],
            ),
        ] {
            let p = stroke(id, name, &path, count, write, colors);
            layers.push(branch(p, root, false, 76));
        }
    }
}

fn leaves(doc: &mut Value, light: bool) {
    let layers = doc["emitters"].as_array_mut().unwrap();
    for (id, name, root, start, sign) in [
        ("gold", "金叶", LEFT, if light { 61 } else { 62 }, -1.),
        ("amber", "琥珀", RIGHT, 67, 1.),
    ]
    .into_iter()
    .take(if light { 1 } else { 2 })
    {
        let mut leaf = stroke(
            id,
            name,
            &[
                BUD,
                [sign * 0.42, -1.65, 0.18],
                [sign * 0.68, -1.98, 0.35],
                [sign * 0.76, -2.29, 0.48],
                [sign * 0.47, -2.06, 0.32],
                [sign * 0.32, -1.81, 0.22],
                BUD,
            ],
            if light { 8 } else { 6 },
            if light {
                [start, 43, 252]
            } else {
                [start, 28, 213]
            },
            [CREAM, GOLD, [1., 0.29, 0.03]],
        );
        leaf["source"]["settings"]["style"]["width"] =
            json!([[0, 0], [0.26, 0.11], [0.54, 0.], [0.78, 0.07], [1, 0]]);
        leaf["output"]["config"]["scale"]["const"] = json!(if light { 0.78 } else { 0.67 });
        layers.push(branch(leaf, root, light, 80));
    }
}

fn gust(doc: &mut Value) {
    for p in doc["emitters"].as_array_mut().unwrap() {
        let id = p["id"].as_str().unwrap();
        let (delay, amp) = match id {
            "deep" | "gold" => (0, 1.),
            "pale" | "amber" => (9, 0.9),
            "curl" => (5, 0.74),
            "silk" => (15, 0.57),
            _ => continue,
        };
        let t = |tick: u32| tick + delay;
        let mut angles = vec![
            (0, [0.; 3]),
            (t(79), [0.; 3]),
            (t(105), [-4., 0., 7. * amp]),
            (t(132), [-9., 0., 24. * amp]),
            (t(143), [0.; 3]),
        ];
        let departure = match id {
            "gold" => Some((
                LEFT,
                [-0.31, 0.37, 0.31],
                [1.29, -0.41, -0.63],
                [0.53, -0.76, -1.32],
                [1.91, -0.68, -1.61],
            )),
            "amber" => Some((
                RIGHT,
                [1.07, 0.84, 0.63],
                [1.82, 0.26, 0.84],
                [2.01, -0.52, 1.36],
                [2.54, -0.68, 0.68],
            )),
            _ => None,
        };
        if let Some((root, a, b, c, d)) = departure {
            p["transform"]["translation"] = keyed(&[
                (0, root),
                (t(143), root),
                (t(164), a),
                (t(189), b),
                (t(214), c),
                (t(249), d),
            ]);
            angles.extend([
                (t(164), [-13., 19., -14.]),
                (t(189), [6., -26., 24.]),
                (t(214), [18., 9., -8.]),
                (t(249), [-19., 33., 42.]),
            ]);
        } else {
            angles.extend([
                (t(153), [10., 0., -21. * amp]),
                (t(163), [3., 0., -17. * amp]),
                (t(187), [-5., 0., 12. * amp]),
                (t(212), [4., 0., -4. * amp]),
                (t(239), [0.; 3]),
            ]);
        }
        p["transform"]["rotation_deg"] = keyed(&angles);
    }
}

fn lesson(doc: &mut Value, step: &str) {
    let mut layers = Vec::new();
    let shared = step == "借墨有度";
    let turning = step == "折返";
    let mut ink = stroke(
        "mark",
        step,
        &[
            [-2.84, -1.16, -0.31],
            [-1.46, 0.71, -0.04],
            [-0.48, 1.06, 0.09],
            [0.14, 0.55, 0.19],
            [0.94, -0.32, 0.41],
            [2.62, 0.03, 0.18],
        ],
        if shared { 5 } else { 12 },
        [3, 0, 200],
        [INK, JADE, CREAM],
    );
    ink["transform"]["rotation_deg"] = if turning || shared {
        keyed(&[
            (0, [0., -24., -5.]),
            (78, [0., 9., 17.]),
            (92, [0., 27., 44.]),
            (110, [-12., -7., -41.]),
            (143, [-3., 21., 11.]),
            (230, [0., 2., -3.]),
        ])
    } else {
        keyed(&[
            (0, [0., -15., -13.]),
            (113, [5., 0., 12.]),
            (230, [0., 12., -8.]),
        ])
    };
    let screen = &mut ink["cadence"]["screen"];
    if shared {
        screen["group"] = json!("ink");
        screen["priority"] = json!(96);
        screen["lend"] = json!(0.);
        let mut spare = stroke(
            "echo",
            "余墨",
            &[
                [-0.38, -1.42, 0.19],
                [0.21, -1.69, 0.21],
                [0.56, -1.73, 0.24],
                [1.42, -1.47, 0.23],
            ],
            7,
            [3, 0, 200],
            [CREAM, GOLD, CREAM],
        );
        let spare_screen = &mut spare["cadence"]["screen"];
        spare_screen["group"] = json!("ink");
        spare_screen["priority"] = json!(25);
        spare_screen["lend"] = json!(0.5);
        spare_screen["segments"] = json!([{"start":3,"end":78,"policy":"hold","floor":1.},{"start":78,"end":141,"policy":"auto","floor":0.66},{"start":141,"end":240,"policy":"hold","floor":1.}]);
        layers.push(spare);
    }
    screen["segments"] = if turning || shared {
        json!([{"start":78,"end":141,"policy":"motion","floor":0.95}])
    } else {
        json!([{"start":16,"end":174,"policy":"detail","floor":0.95}])
    };
    layers.insert(0, ink);
    for p in &mut layers {
        p["cadence"]["screen"]["balance"] = json!(if step == "徐行" { "even" } else { "joint" });
        if shared {
            p["cadence"]["screen"]["spacing_px"] = json!(18.);
        }
        p["schedule"]["interval_ticks"] = json!(3);
        p["transform"]["translation"] = json!({"const":[0.,3.23,0.]});
        p["output"]["config"]["scale"]["const"] = json!(0.83);
    }
    doc["emitters"] = json!(layers);
}

pub(super) fn apply(step: &str, doc: &mut Value) -> Option<(u32, usize)> {
    match step {
        "风柳起枝" | "柳梢起枝" => {
            bark(doc, step == "柳梢起枝");
            Some((52, 0))
        }
        "写垂丝" => {
            let n = doc["emitters"].as_array()?.len();
            shoots(doc, n == 1);
            Some((104, n))
        }
        "点金叶" => {
            let n = doc["emitters"].as_array()?.len();
            leaves(doc, n == 3);
            Some((130, n))
        }
        "风起叶落" => {
            gust(doc);
            Some((
                164,
                if doc["emitters"].as_array()?.len() == 4 {
                    1
                } else {
                    2
                },
            ))
        }
        "徐行" | "折返" | "借墨有度" => {
            lesson(doc, step);
            Some((96, 0))
        }
        "鱼尾匀锋" | "鱼尾行笔" => {
            for p in doc["emitters"].as_array_mut()?.get_mut(4..=5)? {
                p["cadence"]["screen"]["balance"] = json!(if step == "鱼尾匀锋" {
                    "even"
                } else {
                    "joint"
                });
            }
            Some((250, 4))
        }
        _ => None,
    }
}

// Only advance an unfinished lesson. Hand-edited transforms have priority.
pub(super) fn offer(layers: &[Value]) -> &'static [&'static str] {
    if layers.iter().any(|p| p["group"] != "willow") {
        return &[];
    }
    let ids = layers
        .iter()
        .filter_map(|p| p["id"].as_str())
        .collect::<Vec<_>>();
    match ids.as_slice() {
        ["bark"] | ["bark", "tip"] => &["写垂丝"],
        ["bark", "deep", "pale"] | ["bark", "tip", "deep", "pale", "curl", "silk"] => &["点金叶"],
        ["bark", "deep", "pale", "gold"]
        | [
            "bark",
            "tip",
            "deep",
            "pale",
            "curl",
            "silk",
            "gold",
            "amber",
        ] if layers.iter().all(|p| {
            let transform = &p["transform"];
            transform.get("rotation_deg").is_none()
                && match p["id"].as_str() {
                    Some("gold" | "deep") => transform["translation"]["const"] == json!(LEFT),
                    Some("amber" | "pale") => transform["translation"]["const"] == json!(RIGHT),
                    _ => true,
                }
        }) =>
        {
            &["风起叶落"]
        }
        _ => &[],
    }
}
