//! Single-patch primitives and reusable pose operations. No document presets.
use super::sculpt;
use mcfx::effect::{
    LayerMap,
    morph::{Form, Key, Layout, Net, Settings},
};
use serde_json::{Value, json};
use std::array::from_fn;
type V = [f64; 3];

pub(super) const FORMS: [&str; 10] = [
    "方片", "上翅", "尾翅", "纺锤", "弧须", "眼斑", "翅脉", "长瓣", "短瓣", "花蕊",
];

fn net(name: &str) -> Net {
    let petal = Form::Petal.net();
    from_fn(|i| {
        let j = i % 4;
        let row = i / 4;
        let u = j as f64 / 3.;
        let v = row as f64 / 3.;
        let a = u * 2. - 1.;
        let b = v * 2. - 1.;
        let [x, y, z] = petal[i];
        let strip = |edges: [[f64; 4]; 4]| {
            let [x, y, xx, yy] = edges[row];
            [
                x + (xx - x) * u,
                3.15 + y + (yy - y) * u,
                0.24 * (1. - a * a) * v - 0.13 * b * b,
            ]
        };
        match name {
            "上翅" => strip([
                [0.05, 0.05, 0.10, 0.35],
                [1.45, -0.36, 0.95, 1.53],
                [3.15, 0.24, 2.31, 2.60],
                [3.47, 1.97, 3.35, 2.01],
            ]),
            "尾翅" => strip([
                [0.08, -0.38, 0.08, -0.04],
                [0.35, -0.99, 1.36, -0.09],
                [1.49, -2.65, 3.49, 0.49],
                [1.95, -1.80, 2.21, -1.38],
            ]),
            "纺锤" => [
                a * [0.02, 0.105, 0.18, 0.08][row],
                2.02 + 2.08 * v,
                0.12 * (1. - a * a),
            ],
            "弧须" => [
                [0.06, 0.15, 0.63, 0.87][row] + 0.018 * a,
                [3.98, 4.32, 4.77, 4.63][row],
                0.1 + 0.19 * v,
            ],
            "眼斑" => [
                2.43 + a * [0., 0.48, 0.48, 0.][row] + 0.20 * b,
                4.21 + 0.366 * b - 0.16 * a,
                0.13,
            ],
            "翅脉" => [
                [0.16, 1., 2.01, 3.27][row] + a * 0.019,
                [3.36, 3.91, 4.47, 5.08][row],
                0.05,
            ],
            "长瓣" => [x * 0.80, y * 0.73, z * 1.12],
            "短瓣" => LayerMap::rotation([0., 32., 0.]).vector([
                x * 0.67,
                0.13 + 0.60 * y + 0.19 * z,
                z * 0.66,
            ]),
            "花蕊" => [a * 0.44, 0.86 - 0.36 * (a * a + b * b), b * 0.44],
            _ => [a * 1.6, 3.15 + b * 1.6, 0.],
        }
    })
}
pub(super) fn piece(name: &str, duration: u32, serial: usize) -> Value {
    let mut l = sculpt::layer(Form::Plane, duration);
    let shape = net(name);
    let (count, base, tip, size, layout) = match name {
        "上翅" => (
            95,
            [0.095, 0.055, 0.9],
            [0.14, 1., 0.96],
            0.47,
            Layout::Mixed,
        ),
        "尾翅" => (
            68,
            [0.07, 0.45, 1.],
            [0.91, 0.27, 0.96],
            0.45,
            Layout::Mixed,
        ),
        "纺锤" => (31, [0.97, 0.25, 0.04], [1., 0.91, 0.31], 0.55, Layout::Area),
        "弧须" => (12, [1., 0.56, 0.04], [1., 0.90, 0.48], 0.41, Layout::Area),
        "眼斑" => (17, [1., 0.35, 0.05], [1., 0.91, 0.52], 0.44, Layout::Border),
        "翅脉" => (17, [0.42, 0.23, 0.9], [0.79, 1., 1.], 0.31, Layout::Area),
        "长瓣" => (
            39,
            [0.62, 0.035, 0.38],
            [1., 0.78, 0.93],
            0.50,
            Layout::Mixed,
        ),
        "短瓣" => (24, [1., 0.19, 0.11], [1., 0.89, 0.62], 0.48, Layout::Mixed),
        "花蕊" => (22, [1., 0.42, 0.018], [1., 0.98, 0.39], 0.53, Layout::Area),
        _ => (88, [0.04, 0.3, 1.], [0.35, 1., 0.84], 0.45, Layout::Mixed),
    };
    let s = Settings {
        count,
        layout,
        reference: shape,
        keys: vec![Key::new(0, shape)],
        seed: 3610 + serial as u32 * 37,
        tip: Some(tip),
        weights: None,
        paint: vec![],
    };
    l["label"] = json!(name);
    l["source"]["settings"] = json!(s);
    l["output"]["config"] = json!({"color":{"const":base},"scale":{"const":size}});
    l
}
fn rotate(p: V, origin: V, angle: f64, f: f64) -> V {
    let q = LayerMap::rotation([0., angle, 0.]).vector(from_fn(|j| (p[j] - origin[j]) * f));
    from_fn(|j| origin[j] + q[j])
}
/// Stamp editable keys relative to this patch's rest pose. Scale the score to the project.
pub(super) fn motion(l: &mut Value, name: &str, duration: u32) {
    let mut s = sculpt::settings(l);
    let rest = s.reference;
    let t = |a: u32| ((u64::from(a) * u64::from(duration - 1) + 91) / 183) as u32;
    let origin: V = from_fn(|j| (rest[0][j] + rest[3][j]) * 0.5);
    let fold = |angle, f| rest.map(|p| rotate(p, [0., origin[1], 0.], angle, f));
    match name {
        "汇聚" => {
            let mut k = Key::new(0, rest.map(|p| rotate(p, origin, 0., 0.26)));
            k.spread = [3.25, 2.1, 2.5];
            s.set(k);
            s.set(Key::new(t(28), rest));
        }
        "展翼" => {
            let mut k = Key::new(0, fold(78., 0.085));
            k.spread = [3.6, 2.35, 2.4];
            s.set(k);
            for (a, angle, f) in [(29, 78., 0.12), (44, 63., 0.67), (62, 0., 1.)] {
                s.set(Key::new(t(a), fold(angle, f)));
            }
        }
        "振翅" | "迟拍" => {
            let offset = if name == "迟拍" { 3 } else { 0 };
            for (a, angle) in [
                (62, 0.),
                (72, -14.),
                (84, 62.),
                (95, -5.),
                (105, 48.),
                (116, -13.),
                (127, 56.),
                (139, 0.),
            ] {
                let mut k = Key::new(t(a + offset), fold(angle, 1.));
                for (i, p) in k.net.iter_mut().enumerate() {
                    p[2] += angle * 0.0015 * (i / 4) as f64;
                }
                s.set(k);
            }
        }
        "含苞" => {
            let bud = rest.map(|[x, y, z]| [0.26 * x, 0.52 * z.hypot(x) + 0.33 * y, 0.26 * z]);
            let mut k = Key::new(0, bud.map(|p| p.map(|x| x * 0.32)));
            k.spread = [4.1, 2.2, 3.1];
            s.set(k);
            for (a, pose) in [(27, bud), (38, bud), (70, rest)] {
                s.set(Key::new(t(a), pose));
            }
        }
        "飘散" => {
            let delayed = l["copies"]
                .as_array()
                .is_some_and(|c| c.iter().any(|v| v["delay"].as_i64().unwrap_or(0) > 0));
            let (hold, end) = if delayed { (116, 158) } else { (143, 179) };
            let last = s.pose(t(hold)).net;
            s.set(Key::new(t(hold), last));
            let mut k = Key::new(t(hold + 11), last);
            k.wind = [0.46, 0.26, -0.09];
            k.spread = [0.31, 0.35, 0.25];
            s.set(k);
            let mut k = Key::new(t(end), last.map(|p| rotate(p, origin, 0., 0.78)));
            k.wind = [4.7, 2.3, -1.3];
            k.spread = [2.7, 1.87, 1.85];
            s.set(k);
            if duration >= 12 {
                l["reveal"] = json!({"keyframes":[{"tick":0,"value":0.45},{"tick":t(29),"value":0.38},{"tick":t(61),"value":1.0},{"tick":t(144),"value":1.0,"easing":"smooth"},{"tick":t(180),"value":0.0}]});
            }
        }
        _ => return,
    }
    l["source"]["settings"] = json!(s);
}
