//! A twisted band and its one-stroke reduction. Construction only writes
//! ordinary ink strokes, transforms and schedules. Every strand stays editable.
use super::{GOLD, V, Value, json, line};

const INDIGO: V = [0.045, 0.21, 0.52];
const BLUE: V = [0.05, 0.54, 0.81];
const JADE: V = [0.11, 0.88, 0.79];
const PEARL: V = [0.82, 1., 0.95];
const HONEY: V = [1., 0.86, 0.41];

// Spine and signed half-width together define the fold. At the crossing
// the curl runs behind the descending stroke, then turns towards the viewer.
const RIBBON: &[(V, V)] = &[
    ([-4.55, -0.77, -0.78], [0., 0., 0.]),
    ([-3.97, 0.54, -0.28], [-0.25, 0.17, -0.14]),
    ([-3.18, 1.16, 0.39], [-0.12, 0.49, -0.09]),
    ([-2.32, 1.21, 0.85], [0.15, 0.47, 0.23]),
    ([-1.57, 0.71, 0.93], [0.18, 0.16, 0.43]),
    ([-0.62, -0.55, 0.58], [-0.05, -0.03, 0.23]),
    ([0.27, -1.32, 0.26], [-0.16, -0.31, 0.13]),
    ([1.24, -1.58, 0.08], [0.02, -0.43, 0.02]),
    ([2.31, -1.24, -0.25], [0.14, -0.28, -0.24]),
    ([3.09, -0.32, -0.66], [0.08, -0.01, -0.28]),
    ([3.16, 0.78, -0.88], [-0.19, -0.03, -0.16]),
    ([2.53, 1.66, -0.69], [-0.18, -0.32, 0.02]),
    ([1.62, 1.88, -0.27], [0.03, -0.31, 0.13]),
    ([0.91, 1.46, 0.13], [0.18, -0.12, 0.19]),
    ([0.84, 0.79, 0.49], [0.13, 0.05, 0.21]),
    ([1.49, 0.31, 0.85], [0.02, 0.13, 0.15]),
    ([2.72, 0.28, 1.08], [-0.02, -0.05, 0.04]),
    ([3.97, 0.94, 0.88], [-0.05, -0.09, -0.03]),
    ([4.49, 1.63, 0.52], [0., 0., 0.]),
];

fn track(keys: &[(u32, V)]) -> Value {
    json!({"keyframes":keys.iter().map(|&(tick,value)|json!({"tick":tick,"value":value,"easing":"smooth"})).collect::<Vec<_>>()})
}
fn ribbon(lane: f64) -> Vec<V> {
    RIBBON
        .iter()
        .map(|(p, w)| std::array::from_fn(|i| (1000. * (p[i] + lane * w[i])).round() / 1000.))
        .collect()
}

fn stroke(id: &str, label: &str, points: &[V], n: u32, time: [u32; 3], colors: [V; 3]) -> Value {
    let mut l = line(id, label, points, n, time, colors);
    let s = &mut l["source"]["settings"];
    s["write"]["tip"] = json!(0);
    s["write"]["glow"] = json!(0.8);
    s["style"]["scatter"] = json!(0.004);
    s["style"]["width"] = json!([
        [0, 0],
        [0.17, 0.092],
        [0.29, 0.02],
        [0.53, 0.12],
        [0.68, 0.04],
        [1, 0]
    ]);
    s["style"]["grain"] = json!([
        [0, 0.56],
        [0.15, 1.07],
        [0.31, 0.72],
        [0.51, 1.02],
        [0.67, 0.81],
        [0.9, 0.74],
        [1, 0.46]
    ]);
    s["temporal"] =
        json!({"mode":"smart","phases":4,"continuity":0.96,"compensation":0.96,"persistence":0.75});
    l["output"]["config"]["scale"]["const"] = json!(0.87);
    l["cadence"] = json!({"mode":"contour","sensitivity":0.82,"contour":0.39,"window":32,"minimum":3,"afterglow":0.8,
        "alive_limit":510,"boundaries":[84,136,175,222,264]});
    l["group"] = json!("scroll");
    l
}
fn fold(l: &mut Value, lane: f64) {
    let s = &mut l["source"]["settings"];
    s["wind"] = json!({"vector":[0.17,0.48+0.18*lane,0.36-0.21*lane],"period":74,"phase":0.11});
    s["style"]["twist"] = json!(420.);
}
fn begin(doc: &mut Value, light: bool) {
    doc["timeline"]["duration_ticks"] = json!(320);
    doc["groups"] =
        json!([{"id":"scroll","label":"回锋","transform":{"translation":{"const":[0,3.22,0]}}}]);
    let mut l = stroke(
        if light { "flying_ink" } else { "silk_spine" },
        "行笔",
        &ribbon(0.),
        if light { 15 } else { 31 },
        [4, 66, 267],
        [INDIGO, JADE, PEARL],
    );
    if light {
        l["output"]["config"]["scale"]["const"] = json!(1.17);
    } else {
        let s = &mut l["source"]["settings"];
        s["style"]["colors"] = json!([
            [0, BLUE],
            [0.15, JADE],
            [0.32, INDIGO],
            [0.45, BLUE],
            [0.66, JADE],
            [0.86, PEARL],
            [1, GOLD]
        ]);
        s["style"]["width"] = json!([
            [0, 0],
            [0.14, 0.59],
            [0.27, 0.18],
            [0.44, 0.52],
            [0.65, 0.45],
            [0.81, 0.16],
            [1, 0]
        ]);
        fold(&mut l, 0.);
    }
    doc["emitters"] = json!([l]);
}

#[allow(clippy::approx_constant)] // 3.14 is an authored height in blocks.
fn frame(doc: &mut Value) {
    doc["groups"][0]["transform"] = json!({
        "translation":track(&[
            (0,[-0.9,2.54,-0.7]),(73,[-0.28,3.14,0.33]),(110,[0.2,3.34,0.06]),
            (142,[0.52,3.68,-0.27]),(155,[0.93,3.18,-0.32]),(164,[0.39,3.12,0.22]),
            (178,[-0.88,3.22,0.41]),(205,[-0.29,3.47,-0.13]),(232,[0.,3.18,0.]),
            (261,[0.22,3.36,-0.17]),(310,[2.66,4.55,-1.4])]),
        "rotation_deg":track(&[
            (0,[23.,-32.,15.]),(72,[8.,8.,4.]),(109,[-19.,17.,-11.]),(140,[21.,-14.,-18.]),
            (155,[18.,-12.,-20.]),(164,[-19.,19.,-34.]),(175,[-34.,19.,4.]),
            (194,[-22.,26.,15.]),(215,[-12.,8.,6.]),(232,[-3.,-2.,-3.]),(257,[14.,-13.,-7.]),
            (310,[64.,-50.,26.])]),
        "scale":track(&[
            (0,[0.47;3]),(71,[0.95;3]),(116,[0.99;3]),(142,[0.81;3]),(164,[0.65;3]),
            (186,[0.79;3]),(224,[1.;3]),(268,[0.96;3]),(310,[0.25;3])])
    });
}
fn separate(doc: &mut Value) {
    let mut front = stroke(
        "pearl_edge",
        "银白起伏",
        &ribbon(1.),
        27,
        [17, 70, 251],
        [BLUE, PEARL, HONEY],
    );
    let mut back = stroke(
        "jade_edge",
        "背光青锋",
        &ribbon(-1.),
        15,
        [39, 57, 239],
        [INDIGO, JADE, BLUE],
    );
    let mut wash = stroke(
        "ink_wash",
        "水墨飞白",
        &ribbon(-0.49)[..=13],
        14,
        [48, 63, 248],
        [INDIGO, BLUE, JADE],
    );
    fold(&mut front, 1.);
    fold(&mut back, -1.);
    fold(&mut wash, -0.49);
    front["source"]["settings"]["style"]["colors"] = json!([
        [0, INDIGO],
        [0.17, PEARL],
        [0.29, JADE],
        [0.46, PEARL],
        [0.72, BLUE],
        [0.86, HONEY],
        [1, GOLD]
    ]);
    wash["source"]["settings"]["style"]["scatter"] = json!(0.079);
    wash["source"]["settings"]["style"]["width"] =
        json!([[0, 0], [0.18, 0.32], [0.59, 0.16], [1, 0.02]]);
    wash["output"]["config"]["scale"]["const"] = json!(0.64);
    doc["emitters"]
        .as_array_mut()
        .unwrap()
        .extend([front, back, wash]);
}
fn gild(doc: &mut Value) {
    let mut gold = stroke(
        "gold_hook",
        "金丝回钩",
        &ribbon(-1.44)[10..],
        9,
        [69, 49, 246],
        [GOLD, HONEY, GOLD],
    );
    gold["schedule"]["interval_ticks"] = json!(4);
    gold["source"]["settings"]["wind"] =
        json!({"vector":[0.17,0.53,0.52],"period":74,"phase":0.05});
    gold["output"]["config"]["scale"]["const"] = json!(0.76);
    let points = [
        [-3.93, 1.71, 0.25],
        [-3.48, 2.14, 0.39],
        [-2.94, 2.05, 0.71],
        [3.59, -0.64, -0.68],
        [3.86, -0.91, -0.44],
        [4.12, -0.68, -0.17],
    ];
    let drops = json!({"id":"gold_ink","label":"碎金","group":"scroll",
        "source":{"type":"points","points":points.iter().map(|p|json!({"position":p})).collect::<Vec<_>>()},
        "schedule":{"type":"repeating","start_tick":82,"end_tick":256,"interval_ticks":4},
        "transform":{"scale":track(&[(80,[0.75;3]),(101,[1.;3]),(145,[1.12;3]),(164,[0.63;3]),(188,[1.09;3]),(230,[1.;3]),(265,[1.22;3])])},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":GOLD},"scale":{"const":0.66}}}});
    doc["emitters"]
        .as_array_mut()
        .unwrap()
        .extend([gold, drops]);
}
fn practice(doc: &mut Value, name: &str) -> u32 {
    let l = &mut doc["emitters"][0];
    let s = &mut l["source"]["settings"];
    s["temporal"] = json!({"mode":"smart","phases":4,"continuity":0.94,"compensation":0.94});
    s["style"] = json!({"name":name,"colors":[[0,BLUE],[0.4,JADE],[0.72,PEARL],[1,GOLD]],
        "grain":[[0,0.76],[0.4,1.14],[0.87,0.82],[1,0.54]]});
    match name {
        "疏而不断" => {
            s["count"] = json!(12);
            s["wind"] = json!({"vector":[0.17,0.64,0.28],"period":78});
            l["schedule"]["interval_ticks"] = json!(3);
            l["transform"]["translation"] = track(&[
                (4, [0., 0., 0.]),
                (50, [0., -1.44, 0.]),
                (81, [0., -1.44, 0.]),
                (111, [0., 1.44, 0.]),
                (146, [0., 1.44, 0.]),
                (175, [0., -0.6, -0.2]),
                (206, [0., 0., 0.]),
            ]);
            l["cadence"] = json!({"mode":"contour","window":36,"minimum":3,"contour":0.3,"sensitivity":0.94,"alive_limit":98});
            96
        }
        "急转留锋" => {
            s["count"] = json!(10);
            s["points"] = json!([
                [-3.6, 0.7, 0.03],
                [-1.8, 0.22, -0.2],
                [0.25, -0.52, 0.1],
                [2.62, -0.49, 0.28],
                [0.74, 0.19, 0.12],
                [1.5, 0.64, 0.31],
                [3.06, 1.28, 0.46]
            ]);
            s["smooth"] = json!(0.24);
            s["wind"] = json!({"vector":[0.48,0.97,0.4],"period":29,"phase":0.1});
            l["transform"]["translation"] = json!({"const":[0,3.,0]});
            l["transform"]["rotation_deg"] = track(&[
                (18, [0., 0., 0.]),
                (66, [0., 0., -17.]),
                (112, [0., 0., -17.]),
                (131, [0., 0., 17.]),
                (159, [0., 0., 17.]),
                (193, [0., 0., 0.]),
            ]);
            l["cadence"] = json!({"mode":"contour","window":32,"minimum":3,"contour":0.4,"sensitivity":0.92,"pins":[[0.51,0.6]],"alive_limit":108});
            122
        }
        _ => {
            s["count"] = json!(6);
            l["transform"]["translation"] = track(&[
                (16, [0., -0.45, 0.]),
                (67, [0., 0.41, 0.]),
                (89, [0., -1.41, -0.42]),
                (137, [0., -1.12, -0.2]),
                (152, [0., 1.53, 0.2]),
                (189, [0., 0., 0.]),
            ]);
            l["cadence"] = json!({"mode":"contour","window":40,"minimum":2,"contour":0.36,"sensitivity":0.93,"boundaries":[60,112,173],"alive_limit":54});
            145
        }
    }
}
pub(super) fn apply(name: &str, doc: &mut Value) -> Option<(u32, usize)> {
    match name {
        "回锋起笔" | "一划起笔" => {
            begin(doc, name == "一划起笔");
            Some((74, 0))
        }
        "分墨成带" => {
            separate(doc);
            Some((104, 1))
        }
        "折锋点金" => {
            gild(doc);
            frame(doc);
            Some((232, 0))
        }
        "提按飞白" => {
            let l = &mut doc["emitters"][0];
            fold(l, 0.);
            let s = &mut l["source"]["settings"];
            s["style"]["width"] = json!([
                [0, 0],
                [0.14, 0.32],
                [0.27, 0.05],
                [0.44, 0.43],
                [0.65, 0.25],
                [0.81, 0.1],
                [1, 0]
            ]);
            s["style"]["colors"] = json!([
                [0, INDIGO],
                [0.14, JADE],
                [0.3, BLUE],
                [0.47, PEARL],
                [0.68, JADE],
                [0.86, HONEY],
                [1, GOLD]
            ]);
            Some((104, 0))
        }
        "折锋回旋" => {
            frame(doc);
            Some((232, 0))
        }
        "疏而不断" | "急转留锋" | "借墨还形" => Some((practice(doc, name), 0)),
        "鱼尾衡锋" => {
            for l in &mut doc["emitters"].as_array_mut()?[4..=5] {
                l["cadence"]["mode"] = json!("contour");
            }
            Some((254, 4))
        }
        _ => None,
    }
}
