//! One pair of wings beats in the bird's local frame. Only the component
//! steers and banks. A change of formation never rewrites a stroke.
use super::skiff::{blade, curve, dots, schedule};
use super::{V, Value, json};
use anyhow::{Result, ensure};

const SKY: V = [0., 3.15, 0.];
const ASH: V = [0.21, 0.42, 0.63];
const SHELL: V = [1., 0.94, 0.76];
const ICE: V = [0.63, 0.91, 1.];
const SAFFRON: V = [1., 0.46, 0.075];

fn brush(
    id: &str,
    label: &str,
    path: &[V],
    count: u32,
    timing: [u32; 2],
    colors: [V; 3],
    limit: u32,
) -> Value {
    let mut l = blade(id, label, path, count, timing, colors, limit);
    l["source"]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("wind");
    l["cadence"]["minimum"] = count.into();
    l["transform"]["translation"] = json!({"const":SKY});
    l
}

fn wings(doc: &mut Value, solo: bool) {
    doc["timeline"]["duration_ticks"] = 320.into();
    let (n, beats, limit) = if solo { (8, 96, 114) } else { (11, 98, 488) };
    // Shoulder, wrist, long primary, then a short return under the elbow.
    // A shallow arch remains visible even when looking at a level wing.
    let mut layers = vec![];
    for (id, label, q, start) in [
        ("port", "左翅 · 青灰", -1., 3),
        ("starboard", "右翅 · 飞白", 1., 4),
    ] {
        let path = [
            [0.045, 0.02, 0.11],
            [0.29, 0.115, 0.195],
            [0.54, 0.17, 0.24],
            [0.80, 0.126, 0.185],
            [1.04, 0.025, 0.045],
            [1.37, -0.142, -0.28],
            [1.03, -0.058, -0.215],
            [0.75, 0.012, -0.12],
            [0.46, 0.018, -0.15],
            [0.19, -0.013, -0.21],
        ]
        .map(|[x, y, z]| [q * x, y, z]);
        let mut wing = brush(
            id,
            label,
            &path,
            n,
            [start, beats],
            [SHELL, ICE, ASH],
            limit,
        );
        wing["source"]["settings"]["style"]["colors"] = json!([
            [0, SHELL],
            [0.28, ICE],
            [0.49, [0.24, 0.56, 0.89]],
            [0.63, ASH],
            [0.87, [0.42, 0.64, 0.83]],
            [1, ICE]
        ]);
        wing["source"]["settings"]["style"]["width"] =
            json!([[0, 0], [0.28, 0.06], [0.55, 0.015], [1, 0]]);
        wing["source"]["settings"]["protect"] = json!([0.29, 0.56]);
        let width = if solo { 0.60 } else { 0.68 };
        wing["output"]["config"]["scale"] = curve(&[
            (3, 0.18),
            (33, width),
            (135, width),
            (240, width * 0.86),
            (289, 0.14),
        ]);
        layers.push(wing);
    }
    doc["emitters"] = layers.into();
}

fn plumage(doc: &mut Value, solo: bool) {
    let layers = doc["emitters"].as_array_mut().unwrap();
    // A short body, a long raised neck and a separate warm bill. The leading
    // contour and the tail redraw between the two alternating wing exposures.
    let mut neck = dots(
        "neck",
        "雁颈",
        &schedule(3, if solo { 97 } else { 99 }),
        &if solo {
            [
                [0., -0.002, -0.59],
                [0., 0., -0.24],
                [0., 0.09, 0.33],
                [0., 0.21, 0.76],
            ]
        } else {
            [
                [0., 0.015, 0.15],
                [0., 0.073, 0.36],
                [0., 0.184, 0.57],
                [0., 0.21, 0.76],
            ]
        },
        SHELL,
        0.58,
    );
    neck["output"]["config"]["scale"] = curve(&[(3, 0.19), (29, 0.62), (219, 0.63), (296, 0.16)]);
    layers.push(neck);
    if !solo {
        let mut tail = dots(
            "tail",
            "尾翎",
            &schedule(4, 99),
            &[
                [0., -0.03, -0.08],
                [0., -0.04, -0.31],
                [-0.08, 0.017, -0.53],
                [0.08, 0.017, -0.53],
            ],
            ASH,
            0.50,
        );
        tail["output"]["config"]["scale"] =
            curve(&[(4, 0.15), (32, 0.62), (185, 0.58), (296, 0.13)]);
        layers.push(tail);
    }
    let mut bill = dots(
        "bill",
        "一点朱砂",
        &schedule(5, 98),
        &[[0., 0.17, 0.92]],
        SAFFRON,
        0.73,
    );
    bill["output"]["config"]["scale"] =
        curve(&[(5, 0.36), (27, 0.70), (147, 0.78), (273, 0.55), (296, 0.12)]);
    layers.push(bill);
    for layer in &mut layers[2..] {
        layer["transform"]["translation"] = json!({"const":SKY});
    }
}

fn beat(doc: &mut Value, solo: bool) {
    let layers = doc["emitters"].as_array_mut().unwrap();
    // The downstroke takes less time than the recovery. Hold the leading
    // edge level through the closest pass before lifting into the turn.
    for (i, sign) in [-1., 1.].into_iter().enumerate() {
        let poses = [
            (3, 27.),
            (21, -19.),
            (36, 5.),
            (54, 32.),
            (75, -22.),
            (100, 31.),
            (118, -13.),
            (134, 4.),
            (154, 6.),
            (172, 30.),
            (189, -21.),
            (212, 28.),
            (231, -16.),
            (255, 32.),
            (273, -19.),
            (297, 28.),
        ]
        .map(|(t, roll)| (t, [0., 0., sign * roll]));
        layers[i]["transform"]["rotation_deg"] = curve(&poses);
    }
    let ids = layers.iter().map(|l| &l["id"]).collect::<Vec<_>>();
    doc["components"] = json!([{
        "id":"goose","label":if solo {"孤鸿"} else {"白额雁"},"pivot":SKY,"layers":ids,"instances":[]
    }]);
}

#[expect(
    clippy::approx_constant,
    reason = "The final Z coordinate is measured in blocks, not radians"
)]
fn travel(doc: &mut Value, solo: bool) {
    let group = &mut doc["components"][0];
    let mut keys = vec![];
    // At the closest pass, narrow into a column along X. Widen the
    // formation again after turning away from the audience.
    for (tick, offset, rotation, scale) in [
        (0, [-2.38, 1.08, -3.75], [-9.0, 14.0, -7.0], 0.6),
        (24, [-2.12, 0.83, -2.42], [-9.0, 17.0, -4.0], 0.74),
        (60, [-0.65, 0.37, -0.5], [-8.0, 5.0, -1.0], 0.98),
        (84, [-0.32, 0.03, 0.31], [-7.0, 11.0, 4.0], 1.0),
        (94, [0.04, -0.2, 0.45], [-6.0, 20.0, 12.0], 1.0),
        (135, [1.8, -0.74, 0.84], [1.0, 80.0, 9.0], 1.0),
        (146, [2.17, -0.61, 0.54], [7.0, 100.0, 5.0], 1.02),
        (171, [1.97, -0.35, -0.66], [11.0, 145.0, -8.0], 0.9),
        (197, [1.42, 0.23, -1.21], [8.0, 189.0, -3.0], 0.96),
        (224, [0.35, 0.58, -1.64], [10.0, 189.0, -7.0], 0.95),
        (245, [-0.31, 0.92, -2.15], [9.0, 202.0, 0.0], 0.89),
        (282, [-0.96, 1.49, -3.14], [14.0, 197.0, 4.0], 0.72),
        (309, [-1.61, 1.91, -4.08], [13.0, 192.0, 4.0], 0.52),
    ] {
        let mut key = if solo {
            json!({})
        } else {
            match tick {
                0 | 24 => {
                    json!({"form":"custom","points":[[0,0,0],[-3.47,-1.5,-1.4],[5.35,1.5,-0.75]]})
                }
                60 | 84 | 94 => json!({"form":"vee","spacing":3.40,"angle":127.}),
                135 | 146 => json!({"form":"column","spacing":2.10}),
                171 => json!({"form":"vee","spacing":2.77,"angle":118.}),
                197 => json!({"form":"line","spacing":2.98}),
                224 | 245 => json!({"form":"fan","spacing":3.65,"angle":136.}),
                _ => json!({"form":"custom","points":[[0,0,0],[-5.77,-1.7,0.82],[5.14,1.38,-1.5]]}),
            }
        };
        key["tick"] = tick.into();
        key["offset"] = json!(offset);
        key["rotation"] = json!(rotation);
        key["scale"] = json!(if solo { scale * 1.45 } else { scale });
        keys.push(key);
    }
    group["motion"] = json!({"keys":keys});
    if !solo {
        // The wings momentarily overlap in projection as the flock banks.
        // Separate the two followers vertically without modifying the source.
        let bank = |lift: f64| {
            json!({"keys":[
                {"tick":80},{"tick":105,"offset":[0,lift,0]},
                {"tick":118,"offset":[0,lift,0]},{"tick":143},
                {"tick":161,"offset":[0,lift*0.9,0]},{"tick":191}
            ]})
        };
        group["instances"] = json!([
            {"id":"west","offset":[-2.6,0.,-1.8],"scale":0.90,"tint":[0.82,0.94,1.],"timing":{"start":3},"motion":bank(-0.61)},
            {"id":"east","offset":[2.6,0.,-1.8],"scale":0.86,"tint":[1.,0.89,0.73],"timing":{"start":6},"motion":bank(1.04)}
        ]);
    }
}

fn boat(doc: &mut Value) {
    // Both brush strokes share a keel. Local +Z is the bow.
    let hull = brush(
        "hull",
        "一叶舟",
        &[
            [0., 0.0, -1.09],
            [-0.11, -0.22, -0.61],
            [-0.15, -0.27, 0.0],
            [-0.09, -0.17, 0.65],
            [0., 0.08, 1.18],
        ],
        6,
        [3, 79],
        [ASH, ICE, SHELL],
        54,
    );
    let sail = brush(
        "sail",
        "帆影",
        &[
            [0., -0.13, 0.05],
            [0., 1.16, 0.05],
            [0.16, 0.65, -0.39],
            [0.14, 0.09, -0.66],
            [0., 0.02, 0.05],
        ],
        6,
        [3, 79],
        [SAFFRON, SHELL, SAFFRON],
        54,
    );
    doc["emitters"] = json!([hull, sail]);
    doc["components"] = json!([{"id":"skiff","label":"舟与帆","pivot":SKY,"layers":["hull","sail"],"motion":{
        "orient":"path","keys":[
            {"tick":3,"offset":[-3.72,-0.75,-0.32]},
            {"tick":54,"offset":[-2.13,-0.43,0.57],"rotation":[0.,0.,-9.]},
            {"tick":102,"offset":[-0.47,-0.65,0.66]},
            {"tick":165,"offset":[1.70,-0.52,-0.66],"rotation":[0.,0.,8.]},
            {"tick":237,"offset":[3.80,-0.77,-0.13]}
        ]
    }}]);
}

fn exercise(doc: &mut Value, name: &str) {
    doc["timeline"]["duration_ticks"] = 320.into();
    if name == "行舟" {
        boat(doc);
        return;
    }
    let line = name == "列阵";
    let (path, palette) = if line {
        (
            [
                [-0.69, -0.29, -0.18],
                [-0.24, 0.13, 0.15],
                [0., 0.24, 0.33],
                [0.24, 0.13, 0.15],
                [0.69, -0.29, -0.18],
            ],
            [ICE, SHELL, ICE],
        )
    } else {
        (
            [
                [-0.28, 0.05, -0.23],
                [0., 0.30, 0.02],
                [0.37, 0.71, 0.06],
                [0.44, 1.12, 0.08],
                [0.42, 1.43, 0.11],
            ],
            [[0.15, 0.79, 0.56], SHELL, SAFFRON],
        )
    };
    let mut row = brush("mark", name, &path, 4, [3, 79], palette, 54);
    let pivot = if line { SKY } else { [-2., 2.4, 0.] };
    row["transform"]["translation"] = json!({"const":pivot});
    if !line {
        row["transform"]["rotation_deg"] = curve(&[
            (3, [0., 0., 0.]),
            (52, [0., 0., 2.]),
            (82, [0., 0., -52.]),
            (120, [0., 0., 7.]),
            (159, [0., 0., -20.]),
            (237, [0., 0., 0.]),
        ]);
    }
    doc["emitters"] = json!([row]);
    doc["components"] = json!([{
        "id":"motif","label":name,"pivot":pivot,"layers":["mark"],
        "instances":[{"id":"second","offset":[2.,0.,0.15]},{"id":"third","offset":[4.,0.,0.3]}]
    }]);
    let group = &mut doc["components"][0];
    if line {
        group["motion"] = json!({"keys":[
            {"tick":3,"form":"line","spacing":2.5},
            {"tick":48,"form":"vee","spacing":2.7,"angle":98.,"rotation":[10.,9.,-5.]},
            {"tick":105,"form":"column","spacing":2.2,"offset":[2.18,0.44,0.],"rotation":[0.,90.,10.]},
            {"tick":138,"form":"column","spacing":2.2,"offset":[2.68,0.64,0.],"rotation":[0.,90.,10.]},
            {"tick":183,"form":"line","spacing":2.5,"rotation":[0.,17.,-9.]},
            {"tick":225,"form":"fan","spacing":2.8,"angle":110.,"rotation":[18.,4.,0.]}
        ]});
    } else {
        group["sequence"] = json!({"kind":"wave","direction":[1,0,0],"step":18.,"snap":3});
    }
}

pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    let first = d["emitters"][0]["id"].as_str();
    let c = &d["components"][0];
    if first == Some("tide_stem") && c["id"] == "lotus" && c.get("motion").is_none() {
        return if c.get("sequence").is_none() {
            &["联动花期"]
        } else {
            &["迎风轻摆"]
        };
    }
    if first != Some("port")
        || d["emitters"][1]["id"] != "starboard"
        || d["emitters"][0]["source"]["kind"] != "ink_stroke"
        || d["emitters"][1]["source"]["kind"] != "ink_stroke"
    {
        return &[];
    }
    let lone = d["emitters"][0]["source"]["settings"]["count"] == 8;
    if c["id"] == "goose"
        && c.get("motion").is_none()
        && c["instances"].as_array().is_some_and(Vec::is_empty)
        && d["components"]
            .as_array()
            .is_some_and(|items| items.len() == 1)
    {
        return if lone {
            &["独过汀洲"]
        } else {
            &["雁阵归途"]
        };
    }
    if d.get("components").is_none() {
        return match d["emitters"].as_array().map(Vec::len) {
            Some(2) => &["雁颈点朱"],
            Some(4 | 5) if d["emitters"][2]["id"] == "neck" => &["展翅滑翔"],
            _ => &[],
        };
    }
    &[]
}

pub(super) fn apply(name: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    match name {
        "归雁双翼" | "孤鸿双翼" => {
            ensure!(
                d["emitters"][0]["id"] == "empty_canvas" && d.get("components").is_none(),
                "请从空白造型开始"
            );
            wings(d, name == "孤鸿双翼");
        }
        "行舟" | "列阵" | "风过" => {
            let mut empty = json!({});
            super::study("一笔起线", &mut empty);
            ensure!(
                d["emitters"] == empty["emitters"] && d.get("components").is_none(),
                "请在空白造型中点一笔起线"
            );
            exercise(d, name);
            return Ok(Some((if name == "列阵" { 48 } else { 120 }, 0)));
        }
        "雁颈点朱" | "展翅滑翔" | "雁阵归途" | "独过汀洲" | "联动花期" | "迎风轻摆" =>
        {
            ensure!(offer(d).contains(&name), "请先完成上一步");
            let solo = d["emitters"][0]["source"]["settings"]["count"] == 8;
            match name {
                "雁颈点朱" => plumage(d, solo),
                "展翅滑翔" => beat(d, solo),
                "雁阵归途" | "独过汀洲" => travel(d, solo),
                "联动花期" => {
                    d["components"][0]["sequence"] =
                        json!({"kind":"wave","direction":[1,0,0],"step":8.4,"snap":3});
                    return Ok(Some((147, 0)));
                }
                _ => {
                    d["components"][0]["motion"] = json!({"keys":[
                        {"tick":0},{"tick":75,"rotation":[0.,0.,2.]},
                        {"tick":96,"rotation":[2.,3.,-4.]},
                        {"tick":147,"rotation":[-3.,-5.,7.]},
                        {"tick":183,"rotation":[4.,4.,-5.]},
                        {"tick":213,"rotation":[0.,-2.,2.5]},
                        {"tick":249},{"tick":291,"rotation":[2.,4.,-3.]}
                    ]});
                    return Ok(Some((147, 0)));
                }
            }
        }
        _ => return Ok(None),
    }
    Ok(Some((66, 0)))
}

#[test]
fn flock90_do_not_replace_artist_copies_when_offering_flight() -> Result<()> {
    let mut draft = json!({"emitters":[{"id":"empty_canvas"}]});
    for name in ["归雁双翼", "雁颈点朱", "展翅滑翔"] {
        apply(name, &mut draft)?;
    }
    assert_eq!(offer(&draft), &["雁阵归途"]);
    draft["components"][0]["instances"] = json!([{"id":"mine","offset":[1.,2.,3.]}]);
    let manual = draft.clone();
    assert!(offer(&draft).is_empty());
    assert!(apply("雁阵归途", &mut draft).is_err());
    assert_eq!(draft, manual);
    Ok(())
}
