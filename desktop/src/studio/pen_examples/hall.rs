//! One travelling gust reaches three pendulums. The lip crossings themselves,
//! not a second hand-placed sheet of note timings, generate the echoes.
use super::skiff::{blade, curve, dots, schedule};
use super::{V, Value, json, pearl, rain};
use anyhow::{Result, ensure};

mod score;
const INK: V = [0.036, 0.26, 0.27];
const JADE: V = [0.14, 0.77, 0.56];
const MINT: V = [0.47, 1., 0.87];
const RED: V = [1., 0.20, 0.10];
const GOLD: V = [1., 0.67, 0.19];
const SUN: V = [1., 0.95, 0.60];

#[derive(Clone, Copy)]
struct Bell {
    name: &'static str,
    lip: V,
    radius: f64,
    hit: u32,
}

const BUS: [Bell; 3] = [
    Bell {
        name: "west",
        lip: [-3.60, 2.86, -0.64],
        radius: 0.68,
        hit: 123,
    },
    Bell {
        name: "middle",
        lip: [0., 2.31, 0.30],
        radius: 0.78,
        hit: 183,
    },
    Bell {
        name: "east",
        lip: [2.52, 2.72, 0.90],
        radius: 0.68,
        hit: 225,
    },
];
const ONE: [Bell; 1] = [Bell {
    name: "middle",
    lip: [0., 2.35, 0.],
    radius: 1.02,
    hit: 183,
}];
fn bells(lite: bool) -> &'static [Bell] {
    if lite { &ONE } else { &BUS }
}

impl Bell {
    fn id(self, part: &str) -> String {
        format!("{}_{}", self.name, part)
    }
    fn outline(self, lite: bool) -> Value {
        // A returning stroke on the far half of the lip gives the side
        // camera a real ellipse even as the bell fades into the background.
        let [x, y, z] = self.lip;
        let r = self.radius;
        let at = |u: f64, v: f64, w: f64| [x + u * r, y + v * r, z + w * r];
        let shape = [
            at(-1., 0., 0.),
            at(-0.91, 0.37, 0.14),
            at(-0.67, 1.39, 0.17),
            at(-0.39, 1.76, 0.07),
            at(0., 1.88, 0.),
            at(0., 2.22, 0.),
            at(0., 1.88, 0.),
            at(0.39, 1.76, -0.07),
            at(0.67, 1.39, -0.17),
            at(0.91, 0.37, -0.14),
            at(1., 0., 0.),
            at(0.57, -0.03, 0.61),
            at(0., -0.08, 0.81),
            at(-0.57, -0.03, 0.61),
            at(-1., 0., 0.),
            at(-0.46, 0.05, -0.72),
            at(0.46, 0.05, -0.72),
            at(1., 0., 0.),
        ];
        let (start, count, colors, label) = match self.name {
            "west" => (4, 15, [GOLD, JADE, SUN], "西铃 · 翠釉"),
            "east" => (22, 15, [GOLD, MINT, GOLD], "东铃 · 青瓷"),
            _ if lite => (56, 12, [GOLD, MINT, SUN], "孤铃 · 金沿"),
            _ => (12, 17, [GOLD, SUN, [0.90, 0.37, 0.12]], "中铃 · 赤铜"),
        };
        let mut row = blade(
            &self.id("bell"),
            label,
            &shape,
            count,
            [start, if lite { 77 } else { 96 }],
            colors,
            if lite { 114 } else { 488 },
        );
        let s = &mut row["source"]["settings"];
        s.as_object_mut().unwrap().remove("wind");
        s["style"]["width"] = json!([[0, 0], [0.5, 0.034], [1, 0]]);
        s["smooth"] = 0.67.into();
        row
    }
}

fn canopy(d: &mut Value, lite: bool) {
    d["timeline"]["duration_ticks"] = 320.into();
    let mut body = Vec::new();
    if !lite {
        // 12 points for a single sweeping eave. A separate, shorter sprig
        // catches the front of the gust before the first bronze bell.
        let mut rail = blade(
            "eave",
            "飞檐 · 回挑",
            &[
                [-5.20, 5.22, -1.08],
                [-4.51, 4.69, -0.89],
                [-3.60, 4.37, -0.64],
                [-2.49, 4.14, -0.35],
                [-0.78, 4.02, 0.11],
                [0., 4.04, 0.30],
                [1.74, 4.12, 0.68],
                [2.52, 4.23, 0.90],
                [3.65, 4.52, 1.17],
                [4.49, 5.11, 1.42],
            ],
            12,
            [2, 96],
            [INK, [0.14, 0.51, 0.45], GOLD],
            488,
        );
        rail["source"]["settings"]
            .as_object_mut()
            .unwrap()
            .remove("wind");
        body.push(rail);
    }
    let (branch, points, when, limit) = if lite {
        (
            vec![
                [-2.25, 5.11, 0.45],
                [-1.29, 4.78, 0.14],
                [0., 4.61, 0.],
                [-1.29, 4.78, 0.14],
                [-1.42, 4.15, 0.06],
                [-1.83, 3.52, -0.04],
            ],
            4,
            [30, 90],
            114,
        )
    } else {
        (
            vec![
                [-2.64, 4.92, -0.46],
                [-2.49, 4.14, -0.35],
                [-2.26, 3.54, -0.07],
                [-2.52, 2.90, 0.02],
                [-2.48, 3.44, 0.07],
                [-2.49, 4.14, -0.35],
                [-1.93, 3.54, -0.15],
                [-1.22, 3.23, -0.09],
                [-1.69, 3.62, -0.15],
            ],
            8,
            [10, 90],
            488,
        )
    };
    let mut leaf = blade(
        "leaves",
        "风信 · 两笔",
        &branch,
        points,
        when,
        [INK, JADE, MINT],
        limit,
    );
    leaf["source"]["settings"]["wind"] = json!({"vector":[0.065,0.025,0.13],"period":96,"phase":8});
    body.push(leaf);
    body.extend(bells(lite).iter().map(|b| b.outline(lite)));
    d["emitters"] = body.into();
}

fn hang(d: &mut Value, lite: bool) {
    let mut rides = vec![];
    let mut bindings = vec![
        json!({"layer":"leaves","channel":"x","position":[-3.6,4.,0.],"delay":-13,
     "curve":[[0.,-0.02],[1.,0.30]]}),
        json!({"layer":"leaves","channel":"light","position":[-3.6,4.,0.],"delay":-10,
     "curve":[[0.,0.62],[1.,1.18]]}),
    ];
    for b in bells(lite) {
        let [x, y, z] = b.lip;
        let (start, n) = match b.name {
            "west" => (14, 84),
            "east" => (47, 84),
            _ if lite => (72, 72),
            _ => (26, 86),
        };
        let when = schedule(start, n);
        let release = start + 3 * n - 1;
        let mut bead = dots(&b.id("bead"), "铃舌 · 玉珠", &when, &[[0.; 3]], SUN, 0.53);
        let strip = [
            [0., -0.14, 0.],
            [-0.08, -0.38, -0.08],
            [-0.06, -0.69, -0.12],
            [0.05, -0.96, -0.05],
            [0.08, -0.53, -0.02],
        ];
        let mut tag = dots(
            &b.id("paper"),
            "朱笺 · 垂穗",
            &when,
            &strip[..if lite { 4 } else { 5 }],
            RED,
            0.43,
        );
        for (row, scale) in [(&mut bead, 0.56), (&mut tag, 0.44)] {
            row["output"]["config"]["scale"] = curve(&[
                (start, 0.16),
                (start + 30, scale),
                (release - 28, scale),
                (release, 0.12),
            ]);
        }
        tag["transform"]["rotation_deg"] = curve(&[
            (b.hit - 38, [7., 4., -7.]),
            (b.hit - 14, [-5., -14., 22.]),
            (b.hit + 3, [8., -28., 32.]),
            (b.hit + 18, [-5., 11., -14.]),
            (b.hit + 38, [0., 6., 3.]),
            (b.hit + 57, [0.; 3]),
        ]);
        d["emitters"].as_array_mut().unwrap().extend([bead, tag]);
        let base = [x, y - 0.22, z];
        let mut ride =
            pearl::flight(&[(2, base), (318, base)], &[&b.id("bead"), &b.id("paper")])[0].take();
        ride["id"] = b.id("swing").into();
        ride["label"] = format!("摆幅 · {}t", b.hit).into();
        rides.push(ride);
        // Horizontal displacement and the rise at the far end of the
        // pendulum are two readings of one wave. At its crest the bead
        // passes 2 mm through the lip, reliably crossing on an integer tick.
        bindings.extend([
            json!({"ride":b.id("swing"),"channel":"x","position":b.lip,
           "curve":[[0.,0.],[0.5,b.radius*0.56],[1.,b.radius+0.002]]}),
            json!({"ride":b.id("swing"),"channel":"y","position":b.lip,
           "curve":[[0.,0.],[0.3,0.018],[0.69,0.107],[1.,0.22]]}),
            json!({"layer":b.id("bell"),"channel":"light","position":b.lip,"delay":4,
           "curve":[[0.,0.78],[0.5,0.91],[1.,1.18]]}),
        ]);
    }
    d["rides"] = rides.into();
    d["modulators"] = json!([{"id":"wind","label":"过廊风","clock":"global","shape":"curve",
       "origin":[-3.60,0.,0.],"direction":[1.,0.,0.],"speed":0.06,
       "curve":[[0,0.],[44,0.15],[61,0.],[94,0.11],[117,0.55],[123,1.],[132,0.43],[143,0.],
                [155,0.22],[173,0.],[187,0.10],[202,0.]],
       "bindings":bindings}]);
}

fn bare(d: &Value) -> bool {
    d.get("rides").is_none()
        && d.get("responses").is_none()
        && d.get("response_clips").is_none()
        && d.get("event_budget").is_none()
        && d.get("modulators").is_none()
}
pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    let first = d["emitters"][0]["id"].as_str().unwrap_or("");
    if matches!(first, "eave" | "leaves")
        && d["timeline"]["duration_ticks"] == 320
        && d.get("responses").is_none()
    {
        let count = d["emitters"].as_array().map_or(0, Vec::len);
        let n = if first == "leaves" { 1 } else { 3 };
        let shapes = if n == 1 { 2 } else { 5 };
        if count == shapes
            && bare(d)
            && d["emitters"][shapes - 1]["id"]
                .as_str()
                .is_some_and(|x| x.ends_with("_bell"))
        {
            return &["系笺引风"];
        }
        if count == shapes + n * 2
            && d["rides"].as_array().is_some_and(|v| v.len() == n)
            && d["modulators"][0]["id"] == "wind"
            && d.get("response_clips").is_none()
            && d.get("event_budget").is_none()
        {
            return &["风至铃响"];
        }
    }
    if first == "bronze"
        && d["response_clips"][0]["id"] == "chime"
        && d["emitters"].as_array().is_some_and(|v| v.len() == 10)
    {
        if d.get("modulators").is_none() {
            return &["浅金余音"];
        }
        if d["modulators"] == json!([score::echo()]) {
            return &["廊下共鸣"];
        }
    }
    &[]
}

pub(super) fn apply(name: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    match name {
        "勾檐悬铃" | "一枝垂铃" => {
            ensure!(
                d["emitters"][0]["id"] == "empty_canvas" && bare(d),
                "请从空白造型开始"
            );
            canopy(d, name == "一枝垂铃");
            return Ok(Some((94, 0)));
        }
        "系笺引风" | "风至铃响" | "浅金余音" | "廊下共鸣" => {
            ensure!(offer(d).contains(&name), "请检查上一步的铃身、轨迹和调制");
            let lite = d["emitters"][0]["id"] == "leaves";
            match name {
                "系笺引风" => hang(d, lite),
                "风至铃响" => score::sound(d, lite),
                "浅金余音" => d["modulators"] = json!([score::echo()]),
                _ => d["modulators"]
                    .as_array_mut()
                    .unwrap()
                    .push(score::chorus()),
            }
        }
        "呼吸微光" | "一触渐隐" | "层层传递" => {
            let mut empty = json!({});
            super::study("一笔起线", &mut empty);
            ensure!(
                bare(d) && d["emitters"] == empty["emitters"],
                "请在空白造型中点一笔起线"
            );
            score::lesson(d, name);
            return Ok(Some((135, 0)));
        }
        _ => return Ok(None),
    }
    Ok(Some((183, 0)))
}
