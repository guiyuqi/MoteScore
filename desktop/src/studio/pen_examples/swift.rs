//! A swallow in a single moving group. The wings open around their roots;
//! independent tail strokes turn a few beats after the head. All positions,
//! keyframes and protected arcs remain ordinary editable Studio properties.
use super::*;

const INK: V = [0.10, 0.47, 0.84];
const LAKE: V = [0.07, 0.72, 0.94];
const JADE_BLUE: V = [0.16, 0.92, 0.82];
const MIST: V = [0.82, 0.99, 1.];
const SUN: V = [1., 0.69, 0.18];

fn track(keys: &[(u32, V)]) -> Value {
    json!({"keyframes":keys.iter().map(|(tick,value)|json!({"tick":tick,"value":value,"easing":"smooth"})).collect::<Vec<_>>()})
}
fn size(keys: &[(u32, f64)]) -> Value {
    track(&keys.iter().map(|&(t, v)| (t, [v; 3])).collect::<Vec<_>>())
}
fn rhythm(mode: &str) -> Value {
    json!({"mode":mode,"sensitivity":0.78,"contour":0.34,"window":24,"minimum":2,"afterglow":0.85,
        "boundaries":[80,126,161,191,244],"alive_limit":510})
}
fn bird(id: &str, label: &str, points: &[V], n: u32, time: [u32; 3], colors: [V; 3]) -> Value {
    let mut l = line(id, label, points, n, time, colors);
    l["group"] = "swallow".into();
    l["output"]["config"]["scale"]["const"] = json!(0.84);
    let s = &mut l["source"]["settings"];
    s["write"]["tip"] = json!(0);
    s["write"]["glow"] = json!(0.88);
    s["style"]["width"] = json!([[0, 0], [0.32, 0.08], [0.76, 0.025], [1, 0]]);
    s["style"]["scatter"] = json!(0.006);
    s["style"]["grain"] = json!([[0, 0.59], [0.26, 0.92], [0.72, 0.76], [1, 0.53]]);
    s["temporal"] =
        json!({"mode":"smart","phases":4,"continuity":0.94,"compensation":0.96,"persistence":0.79});
    l["cadence"] = rhythm("smart");
    l
}
fn body(light: bool) -> Value {
    let mut l = bird(
        "breast",
        "燕首与胸腹",
        &[
            [0., 1.48, 0.54],
            [-0.10, 1.18, 0.44],
            [-0.29, 0.99, 0.36],
            [-0.32, 0.61, 0.19],
            [-0.44, 0.09, 0.10],
            [-0.32, -0.47, -0.10],
            [0., -1.32, -0.30],
            [0.34, -0.50, -0.10],
            [0.45, 0.19, 0.12],
            [0.29, 0.57, 0.20],
            [0.29, 0.97, 0.31],
            [0.11, 1.17, 0.44],
            [0., 1.48, 0.54],
        ],
        if light { 9 } else { 15 },
        [6, 34, 270],
        [MIST, INK, JADE_BLUE],
    );
    let s = &mut l["source"]["settings"];
    s["points"].as_array_mut().unwrap().pop();
    s["closed"] = json!(true);
    s["protect"] = json!([0., 0.50]);
    s["style"]["colors"] = json!([
        [0, SUN],
        [0.1, MIST],
        [0.42, INK],
        [0.64, LAKE],
        [0.85, JADE_BLUE],
        [1, SUN]
    ]);
    s["style"]["grain"] = json!([[0, 1.42], [0.14, 0.85], [0.57, 0.79], [1, 1.42]]);
    if light {
        l["schedule"]["interval_ticks"] = json!(4);
        l["output"]["config"]["scale"]["const"] = json!(1.22);
    }
    l
}

fn wing(left: bool, light: bool, inner: bool) -> Value {
    let side = if left { -1. } else { 1. };
    let (id, name, mut path, n, from) = if inner {
        (
            if left { "quill_l" } else { "quill_r" },
            if left { "左翼金线" } else { "右翼金线" },
            vec![
                [0.44, 0.38, 0.02],
                [1.12, 0.78, 0.18],
                [1.97, 0.95, 0.25],
                [2.68, 0.88, 0.12],
                [3.42, 0.53, -0.13],
            ],
            8,
            60,
        )
    } else {
        (
            if left { "wing_l" } else { "wing_r" },
            if left { "左翼回锋" } else { "右翼回锋" },
            vec![
                [0.25, 0.62, 0.19],
                [0.94, 1.23, 0.32],
                [1.78, 1.51, 0.43],
                [2.73, 1.45, 0.36],
                [3.57, 0.97, 0.07],
                [4.36, -0.04, -0.61],
                [3.30, 0.40, -0.21],
                [2.72, 0.43, -0.18],
                [2.03, 0.06, -0.32],
                [1.61, -0.42, -0.51],
                [1.25, -0.23, -0.29],
                [0.78, -0.38, -0.27],
                [0.36, -0.21, -0.06],
            ],
            if light { 10 } else { 19 },
            20,
        )
    };
    if light {
        path.truncate(6);
    }
    for p in &mut path {
        p[0] *= side;
    }
    let mut l = bird(
        id,
        name,
        &path,
        n,
        [
            from + u32::from(!left),
            if inner { 25 } else { 48 },
            if inner { 246 } else { 266 },
        ],
        if inner {
            [INK, SUN, MIST]
        } else {
            [JADE_BLUE, MIST, INK]
        },
    );
    l["transform"]["rotation_deg"] = track(&[
        (16, [0., 66. * side, 22. * side]),
        (60, [0., -8. * side, 0.]),
        (76, [0., 31. * side, -8. * side]),
        (92, [0., -19. * side, 4. * side]),
        (111, [0., 13. * side, -3. * side]),
        (130, [0., -8. * side, 2. * side]),
        (148, [0., 52. * side, -13. * side]),
        (161, [0., 71. * side, -17. * side]),
        (175, [0., 27. * side, 7. * side]),
        (191, [0., -28. * side, 11. * side]),
        (205, [0., 27. * side, -8. * side]),
        (220, [0., -9. * side, 3. * side]),
        (249, [0., -3. * side, 1. * side]),
        (270, [0., 34. * side, -6. * side]),
        (302, [0., 74. * side, -18. * side]),
    ]);
    if !inner {
        let s = &mut l["source"]["settings"];
        s["style"]["colors"] = json!([
            [0, INK],
            [0.25, JADE_BLUE],
            [0.48, MIST],
            [0.55, LAKE],
            [0.83, INK],
            [1, JADE_BLUE]
        ]);
        s["style"]["grain"] = json!([
            [0, 0.62],
            [0.23, 1.08],
            [0.47, 0.78],
            [0.79, 0.97],
            [1, 0.66]
        ]);
        if light {
            s["style"]["colors"] = json!([[0, JADE_BLUE], [0.5, MIST], [1, LAKE]]);
            s["style"]["grain"] = json!([[0, 0.79], [0.4, 1.00], [1, 0.72]]);
        } else {
            l["cadence"]["pins"] = json!([[0.44, 0.51]]);
        }
    } else {
        l["schedule"]["interval_ticks"] = json!(4);
        l["output"]["config"]["scale"]["const"] = json!(0.67);
    }
    if light {
        l["schedule"]["interval_ticks"] = json!(4);
        l["output"]["config"]["scale"]["const"] = json!(1.22);
    }
    l
}

fn tail(left: bool, light: bool) -> Value {
    let s = if left { -1. } else { 1. };
    let mut l = bird(
        if left { "fork_l" } else { "fork_r" },
        if left { "左尾长锋" } else { "右尾长锋" },
        &[
            [0.18 * s, -0.72, -0.14],
            [0.43 * s, -1.42, -0.35],
            [0.71 * s, -2.14, -0.49],
            [1.15 * s, -2.78, -0.74],
            [0.54 * s, -2.11, -0.37],
            [0., -1.27, -0.20],
        ],
        if light { 5 } else { 9 },
        [40 + u32::from(left), 36, 272],
        [INK, JADE_BLUE, MIST],
    );
    l["transform"]["rotation_deg"] = track(&[
        (50, [0., 0., -12. * s]),
        (93, [0., 0., 6. * s]),
        (134, [0., 0., -4. * s]),
        (166, [0., 12., -15. * s]),
        (176, [0., 9., 13. * s + 10.]),
        (197, [0., -12., -3. * s - 8.]),
        (227, [0., 0., 7. * s]),
        (280, [0., 0., -9. * s]),
    ]);
    l["source"]["settings"]["wind"] =
        json!({"vector":[0.12,0.06,0.14],"period":41,"phase":if left{0.2}else{0.31}});
    l["cadence"]["pins"] = json!([[0.46, 0.56]]);
    if light {
        l["schedule"]["interval_ticks"] = json!(4);
        l["output"]["config"]["scale"]["const"] = json!(1.22);
    }
    l
}

fn flight(doc: &mut Value) {
    doc["groups"][0]["transform"] = json!({
        "translation":track(&[
            (0,[-1.85,3.22,-0.6]),(70,[-0.47,3.48,-0.12]),(113,[0.36,3.42,0.25]),
            (139,[1.17,3.02,0.42]),(159,[1.56,1.25,0.28]),(165,[1.03,1.09,0.38]),
            (178,[-0.99,2.48,0.73]),(198,[-0.58,3.33,0.19]),(232,[0.03,3.35,-0.2]),
            (270,[0.62,3.6,-0.46]),(312,[1.91,4.25,-1.33])]),
        "rotation_deg":track(&[
            (4,[-6.,-31.,-28.]),(79,[-11.,6.,-13.]),(117,[4.,-11.,-29.]),
            (145,[12.,-26.,-66.]),(159,[8.,-18.,-119.]),(165,[2.,12.,-201.]),
            (178,[-5.,12.,-310.]),(203,[-12.,-9.,-344.]),(223,[2.,1.,-373.]),(248,[4.,5.,-376.]),
            (280,[8.,-18.,-396.]),(312,[16.,-31.,-410.])]),
        "scale":size(&[(0,0.27),(65,0.89),(114,0.83),(144,0.55),(161,0.44),(181,0.68),(213,0.88),(248,0.93),(312,0.34)])
    });
}
fn ink_drops() -> Value {
    let points = [
        [-1.25, 0.47, 0.1],
        [-0.68, 1.07, 0.6],
        [-0.42, -0.18, 0.21],
        [0.12, -0.54, 0.38],
        [0.20, 0.53, -0.66],
        [0.76, 0.78, -0.5],
        [1.2, 0.93, -0.20],
        [0.32, -1.23, 0.17],
        [-0.44, -0.87, -0.38],
        [0.41, -0.14, -0.36],
    ];
    json!({"id":"ink_seed","label":"散墨入画","group":"swallow",
        "source":{"type":"points","points":points.iter().map(|p|json!({"position":p})).collect::<Vec<_>>()},
        "schedule":{"type":"repeating","start_tick":1,"end_tick":26,"interval_ticks":3},
        "transform":{"scale":size(&[(0,6.1),(25,0.46)]),"rotation_deg":track(&[(0,[6.,3.,-40.]),(25,[0.,0.,0.])])},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":LAKE},"scale":{"const":0.52}}}})
}
fn ripple() -> Value {
    let points: Vec<_> = (0..16)
        .map(|i| {
            let (y, x) = (std::f64::consts::TAU * i as f64 / 16.).sin_cos();
            [x, 0.04 * y, y]
        })
        .collect();
    let mut l = line(
        "ripple",
        "点水一痕",
        &points,
        12,
        [163, 11, 190],
        [INK, LAKE, MIST],
    );
    l["schedule"]["interval_ticks"] = json!(4);
    l["transform"] = json!({"translation":{"const":[1.19,0.17,0.58]},
        "scale":size(&[(160,0.06),(173,0.85),(225,2.25)])});
    let s = &mut l["source"]["settings"];
    s["closed"] = json!(true);
    s["temporal"] = json!({"mode":"progressive"});
    l["output"]["config"]["scale"]["const"] = json!(0.5);
    l
}

fn start(doc: &mut Value, light: bool) {
    doc["timeline"]["duration_ticks"] = json!(320);
    doc["groups"] =
        json!([{"id":"swallow","label":"燕回","transform":{"translation":{"const":[0,3.25,0]}}}]);
    doc["emitters"] = json!([body(light)]);
}
fn practice(doc: &mut Value, name: &str) -> u32 {
    doc["timeline"]["duration_ticks"] = json!(240);
    let mut l = line(
        "dash",
        "行笔",
        &[
            [-2.9, 0., 0.],
            [-1.4, 0.28, 0.],
            [0.8, 0.03, 0.],
            [2.9, 0., 0.],
        ],
        12,
        [2, 25, 194],
        [INK, LAKE, MIST],
    );
    let s = &mut l["source"]["settings"];
    s["write"]["tip"] = json!(0);
    s["temporal"] = json!({"mode":"smart"});
    let t = match name {
        "一线疾行" => {
            l["transform"]["translation"] = track(&[
                (22, [0., 1.2, 0.]),
                (58, [0., 4.9, 0.]),
                (89, [0., 4.7, 0.]),
                (111, [0., 0.9, 0.]),
                (170, [0., 3.7, 0.]),
            ]);
            l["schedule"]["interval_ticks"] = json!(3);
            l["cadence"] = json!({"mode":"uniform","contour":0.28,"window":36,"alive_limit":120});
            101
        }
        "摆尾留锋" => {
            s["points"] = json!([
                [-2.45, 0.62, 0],
                [-0.4, -0.56, 0.1],
                [2.96, 0.17, 0],
                [0.3, 0.29, 0],
                [2.55, 1.34, 0.4]
            ]);
            s["smooth"] = json!(0.35);
            s["wind"] = json!({"vector":[0.22,1.21,0.25],"period":25});
            l["transform"]["translation"] = json!({"const":[0.,2.7,0.]});
            l["cadence"] =
                json!({"mode":"motion","pins":[[0.44,0.54]],"sensitivity":0.93,"alive_limit":100});
            108
        }
        _ => {
            s["count"] = json!(5);
            l["transform"]["translation"] = track(&[
                (26, [0., 1., 0.]),
                (78, [0., 1.66, 0.]),
                (90, [0., 4.85, 0.]),
                (120, [0., 4.2, 0.]),
                (136, [0., 1.21, 0.]),
                (192, [0., 3., 0.]),
            ]);
            l["cadence"] = json!({"mode":"smart","sensitivity":0.7,"minimum":3,"window":40,"alive_limit":50,"boundaries":[58,100,150]});
            85
        }
    };
    doc["emitters"] = json!([l]);
    t
}
pub(super) fn apply(name: &str, doc: &mut Value) -> Option<(u32, usize)> {
    match name {
        "燕回起笔" => {
            start(doc, false);
            Some((50, 0))
        }
        "一掠起笔" => {
            start(doc, true);
            Some((50, 0))
        }
        "舒展双翼" => {
            let light = doc["emitters"][0]["source"]["settings"]["count"] == 9;
            doc["emitters"]
                .as_array_mut()?
                .extend([wing(true, light, false), wing(false, light, false)]);
            Some((94, 1))
        }
        "燕尾分岔" => {
            let light = doc["emitters"][0]["source"]["settings"]["count"] == 9;
            doc["emitters"]
                .as_array_mut()?
                .extend([tail(true, light), tail(false, light)]);
            Some((119, 3))
        }
        "翎上描金" => {
            let throat = bird(
                "throat",
                "燕颔衔霞",
                &[[-0.31, 0.83, 0.52], [0., 0.58, 0.55], [0.31, 0.83, 0.52]],
                5,
                [37, 17, 259],
                [SUN, [1., 0.19, 0.05], SUN],
            );
            doc["emitters"].as_array_mut()?.extend([
                wing(true, false, true),
                wing(false, false, true),
                throat,
            ]);
            Some((108, 5))
        }
        "掠水回旋" => {
            flight(doc);
            if doc["emitters"].as_array()?.len() == 8 {
                doc["emitters"]
                    .as_array_mut()?
                    .extend([ripple(), ink_drops()]);
            }
            Some((232, 1))
        }
        "一线疾行" | "摆尾留锋" | "缓急相济" => Some((practice(doc, name), 0)),
        "四点保底" => {
            for l in doc["emitters"].as_array_mut()? {
                if l["id"] == "tail_high" || l["id"] == "tail_low" {
                    l["cadence"]["minimum"] = json!(4);
                }
            }
            Some((254, 4))
        }
        "鱼尾匀时" | "鱼尾随势" => {
            for l in doc["emitters"].as_array_mut()? {
                if l["id"] == "tail_high" || l["id"] == "tail_low" {
                    l["cadence"] = json!({"mode":if name=="鱼尾随势"{"smart"}else{"uniform"},
                        "start":133,"end":259,"window":32,"sensitivity":0.34,"contour":0.38});
                }
            }
            Some((254, 4))
        }
        _ => None,
    }
}
