//! One dandelion has a stem, a shell of seeds and two loose parachutes.
//! The spatial wind reaches the copies at different times. Their emission
//! windows stay on the same clock and occupy distinct tick residues.
use super::skiff::{blade, curve, dots, schedule};
use super::{V, Value, json};
use anyhow::{Context, Result, ensure};
use mcfx::effect::component;

const SAGE: V = [0.11, 0.57, 0.35];
const HONEY: V = [1., 0.73, 0.18];
const PEARL: V = [1., 0.96, 0.83];

fn flower(lite: bool) -> V {
    if lite {
        [-0.86, 2.65, 0.]
    } else {
        [-3.15, 2.85, -0.92]
    }
}

fn grow(d: &mut Value, lite: bool) {
    d["timeline"]["duration_ticks"] = 320.into();
    let [x, y, z] = flower(lite);
    let mut stem = blade(
        if lite { "single_stem" } else { "stem" },
        "弓茎 · 金心",
        &[
            [x - 1.09, y - 1.46, z + 0.26],
            [x - 0.61, y - 1.70, z + 0.15],
            [x - 0.32, y - 2.24, z + 0.07],
            [x - 0.48, y - 1.30, z - 0.09],
            [x - 0.45, y - 0.70, z - 0.12],
            [x - 0.23, y - 0.21, z - 0.09],
            [x, y, z],
        ],
        if lite { 9 } else { 10 },
        if lite { [37, 78] } else { [10, 93] },
        [[0.26, 0.87, 0.54], SAGE, HONEY],
        if lite { 114 } else { 488 },
    );
    stem["source"]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("wind");
    d["emitters"] = json!([stem]);
}

fn seed(
    id: &str,
    label: &str,
    points: &[V],
    start: u32,
    beats: u32,
    color: V,
    width: f64,
) -> Value {
    let mut row = dots(id, label, &schedule(start, beats), points, color, width);
    let end = start + 3 * beats;
    row["output"]["config"]["scale"] = curve(&[
        (start, 0.12),
        (start + 26, width),
        (end - 36, width * 0.96),
        (end - 1, 0.10),
    ]);
    row
}

fn bloom(d: &mut Value, lite: bool) {
    let [x, y, z] = flower(lite);
    let r = if lite { 0.97 } else { 0.80 };
    let at = |u: f64, v: f64, w: f64| [x + r * u, y + r * v, z + r * w];
    // Alternate near and far sites. The high right gap is occupied by the
    // two loose seeds until the wind exposes the broken edge of the head.
    let shell = [
        at(-0.39, 0.91, 0.09),
        at(-0.82, 0.55, 0.20),
        at(-1., 0.06, -0.06),
        at(-0.89, -0.37, -0.25),
        at(-0.54, -0.74, 0.39),
        at(-0.04, -0.95, 0.23),
        at(0.54, -0.80, -0.12),
        at(0.90, -0.37, 0.21),
        at(-0.48, 0.37, -0.77),
        at(0.26, -0.25, -0.91),
        at(-0.31, -0.20, 0.86),
        at(0.33, 0.28, 0.83),
        at(0.68, 0.12, -0.65),
        at(-0.27, -0.58, -0.69),
        at(-0.27, 0.62, 0.61),
    ];
    let early = [
        at(0.34, 0.46, 0.23),
        at(0.49, 0.74, 0.26),
        at(0.28, 0.84, 0.34),
        at(0.77, 0.62, 0.27),
        at(0.53, 0.76, 0.52),
        at(0.52, 0.79, 0.03),
    ];
    let late = [
        at(0.64, 0.01, -0.13),
        at(0.93, 0.14, -0.16),
        at(0.73, 0.35, -0.25),
        at(1.08, 0.25, -0.10),
        at(0.91, 0.26, -0.38),
    ];
    let (start, beats, n) = if lite { (56, 64, 12) } else { (38, 78, 15) };
    let (loose, duration) = if lite { (57, 69) } else { (39, 86) };
    let white = if lite { 0.42 } else { 0.50 };
    d["emitters"].as_array_mut().unwrap().extend([
        seed(
            "halo",
            "绒球 · 月白",
            &shell[..n],
            start,
            beats,
            [0.79, 0.96, 1.],
            white,
        ),
        seed(
            "sail",
            "飞絮 · 先行",
            &early[..if lite { 4 } else { 6 }],
            loose,
            duration,
            PEARL,
            white,
        ),
        seed(
            "wake",
            "飞絮 · 后发",
            &late[..if lite { 4 } else { 5 }],
            loose,
            duration,
            [1., 0.82, 0.43],
            white * 0.95,
        ),
    ]);
}

fn blow(d: &mut Value, lite: bool) {
    let pos = flower(lite);
    d["modulators"] = json!([{
        "id":"breeze","label":"蒲风 · 东去","clock":"global","shape":"curve",
        "origin":pos,"direction":[1.,0.,0.],"speed":0.095,
        "curve":[[0,0.],[96,0.],[117,0.08],[150,0.45],[204,0.92],[222,1.]],
        "bindings":[
            {"layer":"sail","position":pos,"channel":"x","curve":[[0.,0.],[0.23,0.38],[0.54,1.23],[1.,2.26]]},
            {"layer":"sail","position":pos,"channel":"y","curve":[[0.,0.],[0.22,0.88],[0.55,1.26],[0.74,1.04],[1.,1.51]]},
            {"layer":"sail","position":pos,"channel":"z","curve":[[0.,0.],[0.36,0.52],[1.,-0.39]]},
            {"layer":"wake","position":pos,"channel":"x","delay":14,"curve":[[0.,0.],[0.38,0.55],[1.,1.64]]},
            {"layer":"wake","position":pos,"channel":"y","delay":14,"curve":[[0.,0.],[0.22,0.36],[0.59,0.19],[1.,0.74]]},
            {"layer":"wake","position":pos,"channel":"z","delay":14,"curve":[[0.,0.],[0.43,-0.36],[1.,0.49]]},
            {"layer":"halo","position":pos,"channel":"light","curve":[[0.,0.90],[0.16,1.11],[1.,0.53]]}
        ]
    }]);
    if !lite {
        d["components"] = json!([{
            "id":"flower","label":"一株蒲英","layers":["stem","halo","sail","wake"],"pivot":pos,
            "instances":[
                {"id":"mid","offset":[2.85,0.39,1.12],"scale":1.16,"yaw":8.,"tint":[1.,0.94,0.77]},
                {"id":"east","offset":[5.70,-0.42,1.80],"scale":0.88,"yaw":-13.,"tint":[0.76,0.93,1.]}
            ]
        }]);
    }
}

fn lesson(d: &mut Value, name: &str) -> Result<()> {
    d["timeline"]["duration_ticks"] = 240.into();
    let (path, colors) = match name {
        "沿线悬灯" => (
            [
                [-2., 3.94, 0.],
                [-2., 3.32, 0.],
                [-2.38, 2.86, 0.],
                [-2., 2.46, 0.],
                [-1.62, 2.86, 0.],
                [-2., 3.32, 0.],
            ],
            [SAGE, HONEY, [1., 0.25, 0.08]],
        ),
        "风过草尖" => (
            [
                [-2., 1.37, 0.],
                [-2., 1.69, 0.],
                [-1.94, 2.05, 0.],
                [-1.83, 2.53, 0.],
                [-1.64, 2.91, 0.],
                [-1.38, 3.28, 0.],
            ],
            [SAGE, [0.38, 0.91, 0.43], HONEY],
        ),
        _ => (
            [
                [-2., 1.84, 0.],
                [-2.23, 2.09, 0.06],
                [-2.28, 2.45, 0.09],
                [-2.07, 2.89, 0.10],
                [-1.63, 3.19, 0.08],
                [-1.19, 3.35, 0.],
            ],
            [[0.43, 0.49, 0.56], PEARL, [1., 1., 1.]],
        ),
    };
    let pivot = path[0];
    let mut row = blade("mark", name, &path, 4, [3, 79], colors, 54);
    // Every mark needs both endpoints and both interior samples on each beat.
    row["cadence"]["minimum"] = 4.into();
    row["source"]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("wind");
    d["emitters"] = json!([row]);
    d["components"] = json!([{
        "id":"motif","label":name,"layers":["mark"],"pivot":pivot,
        "instances":[{"id":"mid","offset":[2.,0.,0.]},{"id":"east","offset":[4.,0.,0.]}]
    }]);
    match name {
        "一源三色" => {
            let copies = &mut d["components"][0]["instances"];
            copies[0]["tint"] = json!([1., 0.39, 0.12]);
            copies[1]["tint"] = json!([0.16, 0.96, 0.71]);
        }
        "沿线悬灯" => {
            component::arrange(
                d,
                "motif",
                &json!({
                    "kind":"path","count":3,"points":[[0.,0.,0.],[2.,-0.93,0.60],[4.,0.,1.20]]
                }),
            )?;
        }
        _ => {
            d["modulators"] = json!([{
                "id":"gust","label":"过草风","clock":"global","shape":"curve",
                "origin":pivot,"direction":[1.,0.,0.],"speed":0.05,
                "curve":[[0,0.],[53,0.],[95,1.],[122,0.],[144,0.22],[156,0.]],
                "bindings":[
                    {"layer":"mark","channel":"width","position":pivot,"pivot":pivot,"curve":[[0.,1.],[1.,2.49]]},
                    {"layer":"mark","channel":"height","position":pivot,"pivot":pivot,"curve":[[0.,1.],[1.,0.64]]}
                ]
            }]);
        }
    }
    Ok(())
}

fn link_hall(d: &mut Value, shift: bool) -> Result<()> {
    let lip = |id: &str| -> Result<V> {
        let pulse = d["responses"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["id"] == id))
            .with_context(|| format!("缺少碰撞事件 {id}"))?;
        Ok(serde_json::from_value(pulse["center"].clone())?)
    };
    let (west, middle, east) = (lip("west_pulse")?, lip("middle_pulse")?, lip("east_pulse")?);
    component::capture(d, "bells", &["west_bell".into(), "west_bead".into()], west)?;
    d["components"][0]["label"] = "檐下风铃".into();
    ensure!(
        d["components"][0]["layers"]
            .as_array()
            .is_some_and(|v| v.len() == 6
                && v.iter()
                    .all(|id| id.as_str().is_some_and(|s| s.starts_with("west_")))),
        "请检查西铃的六个关联图层"
    );
    component::associate(d, "bells", "west", &[("middle", middle), ("east", east)])?;
    if shift {
        d["components"][0]["instances"][1]["offset"] = json!([0.36, 0., 0.]);
    }
    Ok(())
}

pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    if d.get("components").is_some() {
        return &[];
    }
    let rows = &d["emitters"];
    let n = rows.as_array().map_or(0, Vec::len);
    match rows[0]["id"].as_str() {
        Some("stem" | "single_stem")
            if d.get("modulators").is_none() && d["timeline"]["duration_ticks"] == 320 =>
        {
            if n == 1 {
                &["绒球结籽"]
            } else if n == 4 && rows[3]["id"] == "wake" {
                if rows[0]["id"] == "stem" {
                    &["三株迎风"]
                } else {
                    &["单絮离茎"]
                }
            } else {
                &[]
            }
        }
        Some("eave")
            if d["response_clips"].as_array().is_some_and(|v| v.len() == 3)
                && d["modulators"][0]["id"] == "wind" =>
        {
            &["三铃同源", "东铃逐风"]
        }
        _ => &[],
    }
}

pub(super) fn apply(name: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    match name {
        "蒲风立茎" | "一絮立茎" => {
            ensure!(
                d["emitters"][0]["id"] == "empty_canvas" && d.get("components").is_none(),
                "请从空白造型开始"
            );
            grow(d, name == "一絮立茎");
            return Ok(Some((93, 0)));
        }
        "一源三色" | "沿线悬灯" | "风过草尖" => {
            let mut empty = json!({});
            super::study("一笔起线", &mut empty);
            ensure!(
                d["emitters"] == empty["emitters"] && d.get("components").is_none(),
                "请在空白造型中点一笔起线"
            );
            lesson(d, name)?;
            return Ok(Some((135, 0)));
        }
        "绒球结籽" | "三株迎风" | "单絮离茎" | "三铃同源" | "东铃逐风" => {
            ensure!(offer(d).contains(&name), "请先完成上一步");
            let lite = d["emitters"][0]["id"] == "single_stem";
            match name {
                "绒球结籽" => {
                    bloom(d, lite);
                    return Ok(Some((93, 0)));
                }
                "三株迎风" | "单絮离茎" => blow(d, lite),
                _ => link_hall(d, name == "东铃逐风")?,
            }
        }
        _ => return Ok(None),
    }
    Ok(Some((183, 0)))
}
