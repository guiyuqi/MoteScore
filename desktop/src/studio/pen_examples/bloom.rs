//! The green line, five petal silhouettes and a pair of stamens share one
//! local clock. One petal separates in each copy, facing back into the group.
use super::skiff::{blade, curve, dots, schedule};
use super::{V, Value, json};
use anyhow::{Result, ensure};
use mcfx::effect::component;

const MOSS: V = [0.15, 0.56, 0.43];
const GREEN: V = [0.34, 0.96, 0.61];
const GOLD: V = [1., 0.72, 0.15];
const ROSE: V = [1., 0.22, 0.35];
const CREAM: V = [1., 0.90, 0.72];

fn center(single: bool) -> V {
    if single {
        [-0.33, 2.86, 0.]
    } else {
        [-2.5, 2.79, -0.5]
    }
}

fn sprout(d: &mut Value, single: bool) {
    d["timeline"]["duration_ticks"] = 320.into();
    let [x, y, z] = center(single);
    let mut path = [
        [x - 0.91, y - 1.45, z + 0.15],
        [x - 0.42, y - 1.60, z + 0.21],
        [x - 0.14, y - 1.98, z + 0.18],
        [x - 0.05, y - 2.20, z + 0.16],
        [x + 0.22, y - 1.58, z + 0.24],
        [x + 0.86, y - 1.28, z + 0.18],
        [x + 0.43, y - 1.68, z + 0.14],
        [x - 0.05, y - 2.20, z + 0.16],
        [x - 0.24, y - 1.24, z - 0.04],
        [x - 0.18, y - 0.61, z - 0.09],
        [x, y, z],
    ];
    // Keep the root fixed while the leaves unfold and the stem grows.
    let base = path[3];
    for point in &mut path {
        for (coord, origin) in point.iter_mut().zip(base) {
            *coord -= origin;
        }
    }
    let mut stem = if single {
        blade(
            "bud_stem",
            "双叶 · 托蕾",
            &[
                path[0], path[3], path[5], path[6], path[3], path[8], path[10],
            ],
            9,
            [37, 78],
            [GREEN, MOSS, GOLD],
            114,
        )
    } else {
        blade(
            "tide_stem",
            "双叶 · 托花",
            &path,
            14,
            [4, 74],
            [GREEN, MOSS, GOLD],
            488,
        )
    };
    let s = stem["source"]["settings"].as_object_mut().unwrap();
    s.remove("wind");
    let start = if single { 37 } else { 4 };
    stem["transform"] = json!({
        "translation":{"const":base},
        "scale":curve(&[(start,[0.54,0.13,0.54]),(start+11,[0.93,0.27,0.93]),
                         (if single {56} else {30},[1.,1.,1.])])
    });
    d["emitters"] = json!([stem]);
}

// Five radial lobes with lowered inner joins. Opening stretches the radial
// plane while lowering the tips, so the flower reads from above and in profile.
fn blossom(d: &mut Value, single: bool) {
    let pos = center(single);
    let layers = d["emitters"].as_array_mut().unwrap();
    for (i, (id, label, warm)) in [
        ("sail", "离瓣", CREAM),
        ("peach", "桃色", [1., 0.32, 0.40]),
        ("jade", "玉露", [1., 0.78, 0.66]),
        ("cloud", "云白", [1., 0.72, 0.85]),
        ("dawn", "朝霞", [1., 0.45, 0.34]),
    ]
    .into_iter()
    .enumerate()
    {
        let a = i as f64 * std::f64::consts::TAU / 5. - 0.36;
        let (u, v) = (libm::cos(a), libm::sin(a));
        let radius = if single { 1.36 } else { 1.06 };
        let at = |r: f64, h: f64, t: f64| {
            [
                (u * r - v * t) * radius,
                h - 0.34 * v * r,
                (v * r + u * t) * radius,
            ]
        };
        let pts = [
            at(0.40, 0.22, -0.20),
            at(0.78, 0.60, -0.24),
            at(1.0, 0.86, 0.),
            at(0.76, 0.62, 0.24),
            at(0.35, 0.23, 0.18),
        ];
        let inner = i == 0 || i == 2;
        let (start, beats, n) = match (single, inner) {
            (true, true) => (57, 69, 4),
            (true, false) => (56, 64, 4),
            (false, true) => (30, 80, 5),
            (false, false) => (38, 70, 5),
        };
        let end = start + beats * 3;
        let open = if single { 73 } else { 55 } + 4 * i as u32;
        let peak = open + 54;
        let mut l = dots(id, label, &schedule(start, beats), &pts[..n], warm, 0.51);
        l["output"]["config"]["scale"] = curve(&[
            (start, 0.12),
            (open, 0.37),
            (peak, 0.55),
            (end - 34, 0.46),
            (end - 1, 0.11),
        ]);
        l["output"]["config"]["color"] =
            curve(&[(start, ROSE), (open, ROSE), (peak, warm), (end - 1, CREAM)]);
        l["transform"] = json!({
            "translation":{"const":pos},
            "scale":curve(&[(start,[0.12,0.25,0.12]),(open,[0.25,0.94,0.25]),
                            (peak,[1.,0.82,1.]),(151,[1.02,0.75,1.02])])
        });
        layers.push(l);
    }
    if !single {
        let mut heart = dots(
            "heart",
            "蕊心",
            &schedule(30, 80),
            &[[0.08, 0.20, 0.10], [-0.07, 0.12, -0.05]],
            GOLD,
            0.68,
        );
        heart["transform"]["translation"] = json!({"const":pos});
        heart["output"]["config"]["scale"] = curve(&[
            (30, 0.12),
            (65, 0.52),
            (144, 0.65),
            (225, 0.38),
            (269, 0.09),
        ]);
        layers.push(heart);
    }
}

fn release(d: &mut Value, single: bool) {
    let [x, y, z] = center(single);
    let at = |u, v, w| [x + u, y + v, z + w];
    let t = &mut d["emitters"][1]["transform"];
    let keys = t["scale"]["keyframes"].as_array_mut().unwrap();
    for (tick, size) in [(185, 0.76), (204, 0.46), (252, 0.38), (267, 0.25)] {
        keys.push(json!({"tick":tick,"value":[size,size,size],"easing":"smooth"}));
    }
    t["rotation_deg"] = curve(&[
        (151, [0.; 3]),
        (184, [-36., 42., 14.]),
        (211, [61., 122., 23.]),
        (267, [72., 251., -38.]),
    ]);
    if single {
        t["translation"] = curve(&[
            (151, at(0., 0., 0.)),
            (183, at(0.75, 0.06, 0.17)),
            (212, at(0.39, -0.93, 0.83)),
            (238, at(1.60, -1.33, 0.97)),
            (263, at(1.21, -2.12, 0.65)),
        ]);
    } else {
        t["translation"] = curve(&[
            (151, at(0., 0., 0.)),
            (178, at(0.98, 1.47, 0.77)),
            (205, at(2.39, 1.87, 0.02)),
            (228, at(2.58, 1.92, -0.23)),
            (251, at(2.50, 1.89, 0.)),
            (267, at(2.83, 2.64, -0.25)),
        ]);
    }
}

fn tide(d: &mut Value) -> Result<()> {
    let layers: Vec<_> = d["emitters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| &x["id"])
        .collect();
    let pos = center(false);
    d["components"] = json!([{
        "id":"lotus","label":"五瓣小莲","layers":layers,"pivot":pos,
        "instances":[
            {"id":"mid","offset":[2.5,-0.22,2.43],"scale":1.11,"yaw":90.,"tint":[1.0,0.85,0.76]},
            {"id":"east","offset":[5.,0.21,-0.15],"scale":0.9,"yaw":175.,"tint":[0.86,0.88,1.0]}
        ]
    }]);
    component::sequence(
        d,
        "lotus",
        &json!({"kind":"wave","direction":[1,0,0],"step":8.4,"snap":3}),
    )
}

fn exercise(d: &mut Value, name: &str) -> Result<()> {
    d["timeline"]["duration_ticks"] = 320.into();
    let (path, colors) = match name {
        "逐灯" => (
            [
                [0., 0.61, 0.],
                [-0.46, 0., 0.14],
                [0., -0.61, 0.],
                [0.46, 0., -0.14],
                [0., 0.61, 0.],
            ],
            [GOLD, [1., 0.33, 0.07], CREAM],
        ),
        "花开" => (
            [
                [-0.73, 0.74, 0.],
                [-0.53, 0.12, 0.17],
                [0., -0.25, 0.],
                [0.53, 0.12, -0.17],
                [0.73, 0.74, 0.],
            ],
            [ROSE, GOLD, CREAM],
        ),
        _ => (
            [
                [-0.78, -0.51, -0.10],
                [-0.46, 0.12, 0.13],
                [0., 0.54, 0.26],
                [0.43, 0.41, 0.15],
                [0.78, 0.22, -0.23],
            ],
            [MOSS, GREEN, [0.73, 0.96, 1.]],
        ),
    };
    let mut row = blade("mark", name, &path, 4, [3, 79], colors, 54);
    row["cadence"]["minimum"] = 4.into();
    row["source"]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("wind");
    let pivot = [-2., 2.85, 0.];
    row["transform"]["translation"] = json!({"const":pivot});
    match name {
        "逐灯" => {
            row["transform"]["rotation_deg"] = curve(&[
                (3, [0., 0., -17.]),
                (45, [0., 0., 12.]),
                (117, [0., 0., -7.]),
                (237, [0., 0., 0.]),
            ])
        }
        "花开" => {
            row["transform"]["scale"] = curve(&[
                (3, [0.16, 0.44, 0.16]),
                (42, [0.31, 1.15, 0.31]),
                (146, [1.17, 0.84, 1.17]),
                (237, [0.28, 0.52, 0.28]),
            ])
        }
        _ => {
            row["transform"]["translation"] = curve(&[
                (3, pivot),
                (48, [-2., 3.94, 0.]),
                (93, [-2., 2.36, 0.]),
                (138, [-2., 3.72, 0.]),
                (183, [-2., 2.65, 0.]),
                (237, pivot),
            ])
        }
    }
    d["emitters"] = json!([row]);
    d["components"] = json!([{
        "id":"motif","label":name,"layers":["mark"],"pivot":pivot,
        "instances":[{"id":"mid","offset":[2.,0.,0.4]},{"id":"east","offset":[4.,0.,0.80]}]
    }]);
    match name {
        "逐灯" => component::sequence(d, "motif", &json!({"kind":"order","step":36})),
        "花开" => {
            let copies = &mut d["components"][0]["instances"];
            copies[0]["timing"] = json!({"speed":1.125,"to":238});
            copies[1]["timing"] = json!({"speed":1.5,"to":238});
            Ok(())
        }
        _ => component::sequence(
            d,
            "motif",
            &json!({"kind":"wave","direction":[1,0,0],"step":18.,"snap":3}),
        ),
    }
}

pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    let layers = &d["emitters"];
    let id = layers[0]["id"].as_str();
    let count = layers.as_array().map_or(0, Vec::len);
    let c = &d["components"][0];
    let free_petal = layers[1]["id"] == "sail"
        && layers[1]["transform"].get("rotation_deg").is_none()
        && layers[1]["transform"]["scale"]["keyframes"]
            .as_array()
            .and_then(|keys| keys.last())
            .is_some_and(|k| k["tick"] == 151);
    if d.get("components").is_none() {
        return match (id, count) {
            (Some("tide_stem" | "bud_stem"), 1) => &["五瓣合蕾"],
            (Some("tide_stem"), 7) if free_petal => &["风托花瓣"],
            (Some("tide_stem"), 7) if layers[1]["transform"]["rotation_deg"].is_object() => {
                &["三花逐浪"]
            }
            (Some("bud_stem"), 6) if free_petal => &["一瓣落英"],
            _ => &[],
        };
    }
    if id == Some("stem")
        && c["id"] == "flower"
        && c.get("timing").is_none()
        && c["instances"]
            .as_array()
            .is_some_and(|rows| rows.len() == 2 && rows.iter().all(|r| r.get("timing").is_none()))
    {
        &["三株次第", "按风起演"]
    } else {
        &[]
    }
}

pub(super) fn apply(name: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    match name {
        "花潮新芽" | "初蕾新芽" => {
            ensure!(
                d["emitters"][0]["id"] == "empty_canvas" && d.get("components").is_none(),
                "请从空白造型开始"
            );
            sprout(d, name == "初蕾新芽");
            return Ok(Some((48, 0)));
        }
        "逐灯" | "花开" | "风浪" => {
            let mut empty = json!({});
            super::study("一笔起线", &mut empty);
            ensure!(
                d["emitters"] == empty["emitters"] && d.get("components").is_none(),
                "请在空白造型中点一笔起线"
            );
            exercise(d, name)?;
            return Ok(Some((if name == "花开" { 120 } else { 135 }, 0)));
        }
        "五瓣合蕾" | "风托花瓣" | "一瓣落英" | "三花逐浪" | "三株次第" | "按风起演" =>
        {
            ensure!(offer(d).contains(&name), "请先完成上一步");
            let single = d["emitters"][0]["id"] == "bud_stem";
            match name {
                "五瓣合蕾" => blossom(d, single),
                "风托花瓣" | "一瓣落英" => release(d, single),
                "三花逐浪" => tide(d)?,
                "三株次第" => {
                    component::sequence(d, "flower", &json!({"kind":"order","step":9}))?
                }
                _ => component::sequence(
                    d,
                    "flower",
                    &json!({"kind":"wave","direction":[1,0,0],"step":4.2,"snap":3}),
                )?,
            }
        }
        _ => return Ok(None),
    }
    Ok(Some((165, 0)))
}
