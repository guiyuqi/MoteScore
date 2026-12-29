//! The two kites share the same bent bamboo spars and flight. The two
//! streamers are articulated ribbons, with their roots tied to the keel.
use super::{GOLD, V, Value, json, line};

const IVORY: V = [1., 0.94, 0.74];
const TEAL: V = [0.05, 0.86, 0.87];
const INK: V = [0.09, 0.39, 0.58];
const RED: V = [1., 0.092, 0.038];
const TOP: V = [0., 1.63, 0.];
const KNOT: V = [0., 0.31, 0.16];
const FOOT: V = [0., -1.44, 0.];
const TIP: V = [2.52, 0.41, -0.53];

fn keyed(keys: &[(u32, V)]) -> Value {
    json!({"keyframes":keys.iter().map(|(tick,value)|json!({"tick":tick,"value":value})).collect::<Vec<_>>()})
}
fn mirror(path: &[V], side: f64) -> Vec<V> {
    path.iter().map(|&[x, y, z]| [side * x, y, z]).collect()
}

fn stroke(id: &str, name: &str, path: &[V], count: u32, times: [u32; 3], colors: [V; 3]) -> Value {
    let mut p = line(id, name, path, count, times, colors);
    let s = &mut p["source"]["settings"];
    s["write"]["tip"] = json!(0);
    s["style"]["width"] = json!([[0, 0], [0.5, 0.038], [1, 0]]);
    s["style"]["scatter"] = json!(0.002);
    s["style"]["grain"] = json!([[0, 0.84], [0.32, 1.03], [0.59, 0.95], [1, 0.63]]);
    s["temporal"] = json!({"mode":"smart","phases":4,"continuity":0.92,"compensation":0.95});
    p["cadence"] = json!({"mode":"contour","window":18,"minimum":2,"alive_limit":54,
      "sensitivity":0.91,"screen":{"profile":"repair","continuity":"contour","max_break_px":80.,"max_missing_ticks":2}});
    p["output"]["config"]["scale"]["const"] = json!(0.78);
    p
}

fn on_kite(mut p: Value, light: bool, priority: u32, direction: V) -> Value {
    p["group"] = json!("kite");
    p["schedule"]["interval_ticks"] = json!(if light { 3 } else { 2 });
    p["cadence"]["alive_limit"] = json!(if light { 114 } else { 488 });
    p["cadence"]["screen"]["group"] = json!("paper");
    p["cadence"]["screen"]["priority"] = json!(priority);
    p["cadence"]["screen"]["lend"] = json!(0.);
    // At the end the ink is lifted from the paper in distinct directions.
    p["transform"]["translation"] = keyed(&[(0, [0.; 3]), (236, [0.; 3]), (294, direction)]);
    p
}

fn frame(doc: &mut Value, light: bool) {
    doc["timeline"]["duration_ticks"] = json!(320);
    doc["groups"] =
        json!([{"id":"kite","label":"迎风","transform":{"translation":{"const":[0.,4.2,0.]}}}]);
    let mut keel = stroke(
        "keel",
        "朱砂 · 竖骨",
        &[TOP, KNOT, FOOT],
        if light { 4 } else { 9 },
        [4, 32, if light { 224 } else { 212 }],
        [IVORY, RED, GOLD],
    );
    keel["source"]["settings"]["protect"] = json!([0.43]);
    keel["source"]["settings"]["style"]["grain"] =
        json!([[0, 0.7], [0.39, 0.9], [0.43, 1.43], [0.47, 0.9], [1, 0.86]]);
    keel["source"]["settings"]["style"]["colors"] = json!([
        [0, IVORY],
        [0.37, GOLD],
        [0.43, RED],
        [0.49, GOLD],
        [1, RED]
    ]);
    let mut layers = vec![on_kite(keel, light, 60, [0., 2., 0.3])];
    if !light {
        let mut bar = stroke(
            "bow",
            "弓骨",
            &[
                [-TIP[0], TIP[1], TIP[2]],
                [-1.3, 0.39, -0.09],
                KNOT,
                [1.3, 0.39, -0.09],
                TIP,
            ],
            10,
            [13, 32, 216],
            [TEAL, IVORY, TEAL],
        );
        bar["source"]["settings"]["write"]["direction"] = json!("center");
        layers.push(on_kite(bar, false, 52, [0.65, 1.2, -1.]));
    }
    doc["emitters"] = json!(layers);
}

fn wings(doc: &mut Value, light: bool) {
    let layers = doc["emitters"].as_array_mut().unwrap();
    for (id, label, side, start) in [
        ("left_sail", "左翼 · 金边", -1., 26),
        ("right_sail", "右翼 · 金边", 1., if light { 30 } else { 31 }),
    ] {
        let path = mirror(
            &[
                TOP,
                [0.74, 1.14, -0.19],
                [1.76, 0.86, -0.47],
                TIP,
                [1.6, -0.02, -0.25],
                [0.75, -0.48, -0.01],
                FOOT,
            ],
            side,
        );
        let mut l = stroke(
            id,
            label,
            &path,
            if light { 8 } else { 18 },
            [start, 50, 228],
            [IVORY, GOLD, RED],
        );
        let s = &mut l["source"]["settings"];
        s["smooth"] = json!(0.24);
        s["style"]["colors"] = json!([
            [0, IVORY],
            [0.18, RED],
            [0.4, GOLD],
            [0.47, IVORY],
            [0.61, GOLD],
            [0.86, RED],
            [1, IVORY]
        ]);
        l["cadence"]["screen"]["rules"] = json!([{"arc":[0.36,0.56],"action":"essential"}]);
        layers.push(on_kite(l, light, 95, [2.42 * side, 1.65, -0.57]));
        if !light {
            let looped = mirror(
                &[
                    [0.19, 0.82, 0.05],
                    [0.75, 0.92, -0.1],
                    [1.29, 0.67, -0.25],
                    [1.44, 0.34, -0.17],
                    [1.05, 0.01, 0.],
                    [0.64, 0.07, 0.08],
                    [0.51, 0.36, 0.1],
                    [0.78, 0.5, 0.12],
                    [0.94, 0.33, 0.08],
                ],
                side,
            );
            let mut curl = stroke(
                if side < 0. { "west" } else { "east" },
                if side < 0. { "左卷云" } else { "右卷云" },
                &looped,
                6,
                [start + 36, 28, 213],
                [INK, TEAL, IVORY],
            );
            curl["output"]["config"]["scale"]["const"] = json!(0.67);
            curl["cadence"]["screen"]["continuity"] = json!("balanced");
            layers.push(on_kite(curl, false, 40, [1.4 * side, 0.65, 1.15]));
        }
    }
}

// Each joint trails its parent. All pivots and skin guides are in the kite's
// bind space so rotation or translation won't disconnect the ribbons.
fn ribbon(path: &[V], phase: f64) -> Value {
    let joints: Vec<_> = [0_usize, 2, 4]
        .into_iter()
        .enumerate()
        .map(|(j, i)| {
            json!({
        "pivot":path[i],"parent":j.checked_sub(1),"gain":([0.52,0.85,1.][j])})
        })
        .collect();
    let points:Vec<_>=path.iter().enumerate().map(|(i,at)|json!({
        "at":at,"joint":(i/2).min(2),"weight":if i.is_multiple_of(2)&&i<6 {0.45}else{1.},"color":IVORY,"grain":1.})).collect();
    json!({"joints":joints,"points":points,"edges":[],"views":[false,false,false],"gap":0.2,
        "actions":[{"mode":"wave","period":62,"phase":phase,"amplitude":[15.,6.,31.],"delay":0.21}]})
}

fn ties(doc: &mut Value, light: bool) {
    let layers = doc["emitters"].as_array_mut().unwrap();

    let red: &[V] = &[
        FOOT,
        [-0.36, -1.85, 0.08],
        [-0.33, -2.17, 0.23],
        [0.02, -2.49, 0.3],
        [0.1, -2.86, 0.32],
        [-0.09, -3.23, 0.16],
        [-0.66, -3.66, 0.04],
        [-1.02, -3.94, -0.1],
    ];
    let blue: &[V] = &[
        FOOT,
        [0.23, -1.73, 0.14],
        [0.56, -1.94, 0.11],
        [0.97, -2.24, -0.06],
        [1.18, -2.63, -0.19],
        [1.19, -3.03, -0.24],
        [1.39, -3.31, -0.17],
    ];
    let ribbons = [
        (
            "silk_red",
            "朱绫",
            red,
            if light { 8 } else { 11 },
            [61, if light { 42 } else { 43 }, 252],
            [GOLD, RED, IVORY],
            0.12,
            -1.82,
        ),
        (
            "silk_blue",
            "青绫",
            blue,
            9,
            [66, 38, 246],
            [IVORY, TEAL, INK],
            0.32,
            2.82,
        ),
    ];
    for (id, name, path, count, span, colors, phase, drift) in
        ribbons.into_iter().take(if light { 1 } else { 2 })
    {
        let mut tape = stroke(id, name, path, count, span, colors);
        let s = &mut tape["source"]["settings"];
        s["rig"] = ribbon(path, phase);
        s["style"]["width"] = json!([[0, 0], [0.32, 0.089], [0.78, 0.11], [1, 0]]);
        s["style"]["grain"] = json!([[0, 0.78], [0.21, 1.12], [0.72, 0.95], [1, 0.68]]);
        tape["cadence"]["screen"]["rules"] = json!([{"start":168,"end":243,"action":"essential"}]);
        layers.push(on_kite(tape, light, 90, [drift, 0.32, 0.17]));
    }
}

fn fly(doc: &mut Value) {
    doc["groups"][0]["transform"] = json!({
        "translation":keyed(&[
            (0,[-2.2,2.5,-1.5]), (44,[-1.7,3.27,-0.82]), (80,[-0.64,3.95,-0.33]), (114,[1.43,4.48,0.09]),
            (137,[1.16,4.72,0.26]), (153,[-0.4,4.59,0.29]),(164,[-0.45,4.67,0.32]), (177,[-0.68,4.65,0.19]),
            (199,[-1.04,4.72,-0.38]), (222,[0.22,4.27,-0.6]),(239,[1.54,4.23,-0.49]), (268,[1.97,4.93,-1.17]),(305,[2.74,5.64,-2.05])]),
        "rotation_deg":keyed(&[
          (0,[-18.,-28.,21.]),(47,[-29.,11.,13.]), (80,[-16.,34.,-12.]),(109,[-18.,28.,-23.]),
          (130,[-30.,-9.,-8.]),(154,[-13.,-13.,11.]), (164,[-12.,-12.,12.]), (180,[-7.,9.,8.]),
          (191,[-5.,29.,-4.]),(201,[7.,75.,-21.]),(218,[23.,170.,-8.]),(230,[16.,203.,22.]),
          (247,[-2.,207.,6.]),(269,[-19.,165.,-11.]),(302,[-35.,135.,-33.])]),
        "scale":keyed(&[(0,[0.52;3]),(68,[0.75;3]),(133,[0.91;3]),(162,[1.;3]),(174,[1.;3]),(220,[0.89;3]),(301,[0.6;3])])
    });
}
pub(super) fn apply(step: &str, doc: &mut Value) -> Option<(u32, usize)> {
    match step {
        "纸鸢立骨" | "牵丝立骨" => {
            frame(doc, step == "牵丝立骨");
            Some((52, 0))
        }
        "描金双翼" => {
            let n = doc["emitters"].as_array()?.len();
            wings(doc, n == 1);
            Some((92, n))
        }
        "风中系绫" => {
            let n = doc["emitters"].as_array()?.len();
            ties(doc, n == 3);
            Some((163, n))
        }
        "翻飞散墨" => {
            fly(doc);
            Some((
                164,
                if doc["emitters"].as_array()?.len() == 4 {
                    1
                } else {
                    2
                },
            ))
        }
        "一线不断" | "双翼齐展" | "断墨留白" => {
            practice(doc, step);
            Some((96, 0))
        }
        "鱼尾连锋" | "鱼尾守形" => {
            for layer in doc["emitters"].as_array_mut()?.get_mut(4..=5)? {
                let s = &mut layer["cadence"]["screen"];
                s["continuity"] = json!(if step == "鱼尾连锋" {
                    "balanced"
                } else {
                    "contour"
                });
                s["max_break_px"] = json!(120.0);
            }
            Some((250, 4))
        }
        _ => None,
    }
}

fn practice(doc: &mut Value, lesson: &str) {
    // One burst budget, split equally between the two wings of the second study.
    let span = [3, 0, 200];
    let mut layers = Vec::new();
    if lesson == "双翼齐展" {
        for (id, label, side, colors) in [
            ("wing_left", "左翼", -1., [IVORY, RED, GOLD]),
            ("wing_right", "右翼", 1., [IVORY, TEAL, INK]),
        ] {
            let path = mirror(
                &[
                    [0., -0.25, 0.],
                    [0.93, 0.63, 0.16],
                    [1.86, 0.82, 0.25],
                    [2.56, 0.51, 0.18],
                    [3.35, 1.4, 0.02],
                ],
                side,
            );
            let mut wing = stroke(id, label, &path, 6, span, colors);
            wing["transform"]["rotation_deg"] = keyed(&[
                (3, [0., -54. * side, 25. * side]),
                (49, [0., -11. * side, 5. * side]),
                (80, [0., 41. * side, -24. * side]),
                (112, [0., side, 8. * side]),
                (145, [0., -43. * side, 28. * side]),
                (193, [0., 31. * side, -21. * side]),
                (239, [0., 0., 3. * side]),
            ]);
            wing["cadence"]["screen"] = json!({"profile":"repair","group":"wings","spacing_px":9.,"priority":85,"lend":0.2,
                "continuity":"balanced","max_break_px":90.,"rules":[{"arc":[0.68,1.],"action":"essential"}]});
            layers.push(wing);
        }
    } else if lesson == "一线不断" {
        let mut thread = stroke(
            "filament",
            lesson,
            &[
                [-3.21, -1.14, 0.18],
                [-2.59, -0.1, 0.27],
                [-1.42, 1.18, 0.04],
                [-0.27, 0.86, -0.28],
                [1.24, -0.87, -0.18],
                [2.28, -0.73, 0.14],
                [3.24, 0.95, 0.48],
            ],
            12,
            span,
            [IVORY, TEAL, GOLD],
        );
        thread["transform"]["rotation_deg"] = keyed(&[
            (3, [0., -18., 4.]),
            (73, [4., 12., 18.]),
            (106, [-14., -25., -25.]),
            (152, [3., 11., 32.]),
            (226, [0., 6., -8.]),
        ]);
        thread["cadence"]["screen"]["rules"] =
            json!([{"start":73,"end":107,"action":"essential","arc":[0.28,0.76]}]);
        layers.push(thread);
    } else {
        let mut circle = stroke(
            "dry_circle",
            lesson,
            &[
                [0.14, -1.86, 0.04],
                [-1.38, -1.3, -0.12],
                [-1.92, 0.1, -0.18],
                [-1.32, 1.48, 0.],
                [0.17, 1.95, 0.18],
                [1.29, 1.48, 0.33],
                [1.94, -0.06, 0.27],
                [1.52, -1.33, 0.19],
                [0.17, -1.83, 0.12],
            ],
            14,
            span,
            [RED, IVORY, GOLD],
        );
        let split = json!([0.4, 0.57]);
        circle["source"]["settings"]["temporal"]["gaps"] = json!([split]);
        circle["transform"]["rotation_deg"] = keyed(&[
            (3, [0., 0., 0.]),
            (56, [12., -21., 18.]),
            (112, [-4., 12., -15.]),
            (173, [21., 32., 32.]),
            (226, [0., 19., 3.]),
        ]);
        circle["cadence"]["screen"] = json!({"profile":"repair","continuity":"expressive","max_break_px":90.,
            "rules":[{"arc":split,"action":"blank"},{"arc":[0.07,0.3],"action":"essential"}]});
        layers.push(circle);
    }
    for p in &mut layers {
        p["schedule"]["interval_ticks"] = json!(3);
        p["transform"]["translation"] = json!({"const":[0.,3.23,0.]});
        p["output"]["config"]["scale"]["const"] = json!(0.83);
    }
    doc["emitters"] = json!(layers);
}
