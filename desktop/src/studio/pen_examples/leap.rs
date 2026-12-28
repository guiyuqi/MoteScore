//! A shared jump, with a detailed koi and a reduction in two brushstrokes.
//! Every ingredient stays in ordinary editable layers. Coordinates are local
//! to the spine, except the water and drops which remain in world space.
use super::{GOLD, V, Value, json, line};

const CREAM: V = [1., 0.95, 0.78];
const SILVER: V = [0.77, 0.96, 1.];
const VERMILION: V = [1., 0.15, 0.052];
const AMBER: V = [1., 0.77, 0.23];
const TEAL: V = [0.07, 0.78, 0.81];
const BLUE: V = [0.05, 0.34, 0.62];

const BACK: &[V] = &[
    [1.68, 0., 0.],
    [1.51, 0.24, 0.03],
    [1.14, 0.42, 0.08],
    [0.69, 0.61, 0.08],
    [0.15, 0.63, 0.02],
    [-0.45, 0.54, 0.],
    [-0.88, 0.33, -0.03],
    [-1.48, 0.16, 0.],
];
const BELLY: &[V] = &[
    [1.63, -0.08, 0.],
    [1.39, -0.28, 0.05],
    [0.92, -0.51, 0.08],
    [0.32, -0.64, 0.07],
    [-0.28, -0.55, 0.03],
    [-0.96, -0.26, -0.02],
    [-1.48, -0.13, 0.],
];
const FIN_UP: &[V] = &[
    [-1.48, 0.16, 0.],
    [-1.95, 0.72, 0.17],
    [-2.52, 1.04, 0.26],
    [-3.02, 1.17, 0.28],
    [-2.66, 0.75, 0.17],
    [-2.49, 0.38, 0.08],
    [-2.18, 0.01, 0.],
];
const FIN_LOW: &[V] = &[
    [-1.48, -0.13, 0.],
    [-1.87, -0.56, -0.09],
    [-2.45, -0.96, -0.25],
    [-2.86, -1.05, -0.32],
    [-2.55, -0.69, -0.25],
    [-2.39, -0.31, -0.09],
    [-2.18, -0.01, 0.],
];

// A few weights along the lateral line bind both sides to exactly the same
// joints. The slow curl is keyed, the faster side-to-side tail beat travels
// down the chain with a delay. Allow the silhouette to settle at the apex.
fn spine() -> Value {
    let joints = [(1.09, 0.06), (0.41, 0.21), (-0.45, 0.46), (-1.36, 1.)];
    let bend = [
        (0, [0., 0., 0., 0.]),
        (63, [0., -5., -5., -12.]),
        (86, [0., -7., -16., -32.]),
        (105, [0., 8., 17., 29.]),
        (125, [0., 2., -7., -20.]),
        (148, [0., 14., 19., 8.]),
        (164, [0., 16., 14., -4.]),
        (177, [0., 14., 9., -13.]),
        (196, [0., 5., -12., -28.]),
        (211, [0., -10., 4., 24.]),
        (231, [0., 0., 0., 0.]),
    ];
    let knots: Vec<_> = joints
        .iter()
        .enumerate()
        .map(|(j, &(x, gain))| {
            let poses: Vec<_> = bend
                .iter()
                .map(|(t, a)| json!({"tick":t,"angle":[0.,0.,a[j]]}))
                .collect();
            json!({"pivot":[x,0.,0.],"parent":j.checked_sub(1),"gain":gain,"poses":poses})
        })
        .collect();
    let weights = [
        (1.1, 0, 1.),
        (0.51, 1, 0.35),
        (0.27, 1, 0.81),
        (-0.21, 1, 1.),
        (-0.44, 2, 0.42),
        (-0.7, 2, 1.),
        (-1.07, 2, 1.),
        (-1.33, 3, 0.21),
        (-1.56, 3, 0.69),
        (-1.85, 3, 1.),
    ];
    let points: Vec<_> = weights
        .iter()
        .map(|(x, j, w)| {
            json!({"at":[x,0.,0.],"joint":j,"weight":w,
        "color":CREAM,"grain":1.})
        })
        .collect();
    json!({"joints":knots,"points":points,"edges":[],"views":[false,false,false],"gap":0.2,
        "actions":[{"mode":"wave","period":48,"phase":0.03,"amplitude":[0.,21.,5.],"delay":0.137}]})
}

fn track(keys: &[(u32, V)]) -> Value {
    json!({"keyframes":keys.iter().map(|(tick,value)|json!({"tick":tick,"value":value})).collect::<Vec<_>>()})
}

fn jump(doc: &mut Value) {
    doc["groups"][0]["transform"] = json!({
        "translation":track(&[
          (0,[-4.6,1.3,-1.3]), (43,[-3.28,1.52,-0.32]),(68,[-2.65,1.46,0.24]),(90,[-2.48,1.23,0.53]),
          (106,[-2.24,1.85,0.63]), (120,[-1.75,3.09,0.58]),(132,[-1.18,3.98,0.39]),
          (144,[-0.49,4.53,0.14]),(156,[0.22,4.71,0.]),(164,[0.52,4.74,-0.12]),
          (173,[0.84,4.63,-0.23]),(188,[1.57,3.98,-0.46]),(201,[2.09,2.87,-0.61]),
          (216,[2.7,1.58,-0.76]),(232,[3.35,1.25,-1.19])
        ]),
        "rotation_deg":track(&[
            (0,[-18.,-39.,6.]), (44,[9.,-16.,8.]), (71,[22.,-9.,-9.]), (87,[28.,-7.,3.]),
            (108,[16.,-5.,54.]), (119,[10.,-9.,59.]), (136,[-14.,-12.,38.]),
            (151,[-19.,-8.,-2.]),(164,[-9.,-5.,-13.]),(174,[-6.,-3.,-19.]),
            (189,[23.,5.,-37.]), (209,[28.,16.,-61.]),(227,[6.,33.,-22.])
        ]),
        "scale":track(&[(0,[0.3;3]),(54,[0.92;3]),(91,[0.94;3]),(117,[1.1;3]),
            (151,[1.46;3]),(170,[1.46;3]),(193,[1.21;3]),(207,[0.86;3]),(232,[0.4;3])])
    });
}

fn pen(id: &str, label: &str, path: &[V], count: u32, times: [u32; 3], colors: [V; 3]) -> Value {
    let mut layer = line(id, label, path, count, times, colors);
    let s = &mut layer["source"]["settings"];
    s["write"]["tip"] = json!(0);
    s["style"]["scatter"] = json!(0.002);
    s["style"]["grain"] = json!([[0, 0.8], [0.31, 1.14], [0.64, 0.82], [1, 0.65]]);
    s["style"]["width"] = json!([[0, 0], [0.36, 0.06], [0.85, 0.03], [1, 0]]);
    s["temporal"] = json!({"mode":"smart","phases":4,"continuity":0.9,"compensation":0.94});
    layer["cadence"] = json!({"mode":"contour","window":20,"alive_limit":54,"minimum":3,"contour":0.33,
        "sensitivity":0.86,"screen":{"profile":"repair","group":"fish"}});
    layer["output"]["config"]["scale"]["const"] = json!(0.88);
    layer
}

fn fish(id: &str, label: &str, path: &[V], count: u32, start: u32, colors: [V; 3]) -> Value {
    let mut layer = pen(id, label, path, count, [start, 32, 185], colors);
    layer["group"] = json!("carp");
    // A short borrowing window keeps the two high-motion beats distinct.
    layer["cadence"]["window"] = json!(11);
    layer["cadence"]["alive_limit"] = json!(488);
    layer["output"]["config"]["scale"]["const"] = json!(0.74);
    layer["source"]["settings"]["rig"] = spine();
    layer
}

fn share(layer: &mut Value, priority: u32) {
    let screen = &mut layer["cadence"]["screen"];
    screen["priority"] = json!(priority);
    screen["lend"] = json!(0.08);
}

fn begin(doc: &mut Value, light: bool) {
    doc["timeline"]["duration_ticks"] = json!(320);
    doc["groups"] =
        json!([{"id":"carp","label":"出水","transform":{"translation":{"const":[0,3.2,0]}}}]);
    let mut sides = vec![];
    for (id, label, body, tail, start, colors) in [
        (
            "amber_back",
            "金背",
            BACK,
            FIN_UP,
            4,
            [CREAM, AMBER, VERMILION],
        ),
        (
            "pearl_belly",
            "银腹",
            BELLY,
            FIN_LOW,
            if light { 8 } else { 7 },
            [CREAM, SILVER, TEAL],
        ),
    ] {
        let mut path = body.to_vec();
        if light {
            path.extend_from_slice(&tail[1..]);
        }
        let mut l = fish(id, label, &path, if light { 12 } else { 16 }, start, colors);
        if light {
            l["schedule"]["interval_ticks"] = json!(3);
            l["output"]["config"]["scale"]["const"] = json!(0.87);
            l["cadence"]["window"] = json!(32);
            l["cadence"]["alive_limit"] = json!(114);
            let s = &mut l["source"]["settings"];
            s["protect"] = json!([0.49, 0.8]);
            s["style"]["colors"] = json!([
                [0, CREAM],
                [0.37, colors[1]],
                [0.57, VERMILION],
                [0.8, AMBER],
                [1, CREAM]
            ]);
        } else {
            share(&mut l, if id == "amber_back" { 60 } else { 55 });
        }
        sides.push(l);
    }
    let mut eyes = fish(
        "cinnabar",
        "点朱",
        &[[1.19, 0.096, 0.31], [1.19, 0.096, -0.31]],
        2,
        if light { 30 } else { 28 },
        [VERMILION; 3],
    );
    eyes.as_object_mut().unwrap().remove("cadence");
    eyes["output"]["config"]["scale"]["const"] = json!(0.88);
    eyes["source"]["settings"]["style"]["grain"] = json!([[0, 1.24]]);
    eyes["source"]["settings"]["write"] =
        json!({"start":if light {30} else {28},"duration":0,"hold":167,"fade":14});
    eyes["schedule"]["interval_ticks"] = json!(if light { 6 } else { 1 });
    sides.push(eyes);
    doc["emitters"] = json!(sides);
}

fn fins(doc: &mut Value) {
    let layers = doc["emitters"].as_array_mut().unwrap();
    for (id, name, path, start, colors) in [
        (
            "tail_sun",
            "金线长尾",
            FIN_UP,
            24,
            [VERMILION, AMBER, CREAM],
        ),
        ("tail_moon", "银线短尾", FIN_LOW, 29, [TEAL, CREAM, GOLD]),
    ] {
        let mut l = fish(id, name, path, 10, start, colors);
        let s = &mut l["source"]["settings"];
        s["smooth"] = json!(0.53);
        s["protect"] = json!([0.57]);
        share(&mut l, if id == "tail_sun" { 90 } else { 85 });
        layers.push(l);
    }
    for (id, name, side, start) in [
        ("near_fin", "胸鳍 · 近", 1., 36),
        ("far_fin", "胸鳍 · 远", -1., 39),
    ] {
        let mut fin = fish(
            id,
            name,
            &[
                [0.62, -0.11, 0.38 * side],
                [0.45, -0.38, 0.68 * side],
                [-0.39, -0.9, 1.02 * side],
                [-0.21, -0.49, 0.61 * side],
                [0.1, -0.24, 0.48 * side],
            ],
            7,
            start,
            [GOLD, CREAM, VERMILION],
        );
        fin["source"]["settings"]["wind"] = json!({"period":46,"vector":[0.09,0.03,0.25*side]});
        fin["output"]["config"]["scale"]["const"] = json!(0.64);
        share(&mut fin, if id == "near_fin" { 75 } else { 70 });
        layers.push(fin);
    }
    let ridge = fish(
        "crest",
        "背鳍",
        &[
            [0.11, 0.59, 0.],
            [-0.55, 0.96, 0.],
            [-0.67, 0.51, 0.],
            [-1.1, 0.31, 0.],
        ],
        5,
        44,
        [VERMILION, AMBER, CREAM],
    );
    let gills = fish(
        "gills",
        "腮红",
        &[
            [0.67, 0.52, 0.18],
            [0.91, 0.25, 0.35],
            [0.89, -0.04, 0.39],
            [0.69, -0.21, 0.34],
        ],
        5,
        49,
        [AMBER, VERMILION, GOLD],
    );
    for mut accent in [ridge, gills] {
        let priority = if accent["id"] == "crest" { 45 } else { 40 };
        share(&mut accent, priority);
        accent["cadence"]["minimum"] = json!(2);
        accent["output"]["config"]["scale"]["const"] = json!(0.57);
        layers.push(accent)
    }
}

// A fixed waterline. Expansion around the contact, never around the fish.
fn ring(id: &str, label: &str, origin: V, span: [u32; 3], n: u32, radius: f64) -> Value {
    use std::f64::consts::FRAC_1_SQRT_2 as DIAGONAL;
    let [start, end, step] = span;
    let path = [
        [1., 0., 0.],
        [DIAGONAL, 0., DIAGONAL],
        [0., 0., 1.],
        [-DIAGONAL, 0., DIAGONAL],
        [-1., 0., 0.],
        [-DIAGONAL, 0., -DIAGONAL],
        [0., 0., -1.],
        [DIAGONAL, 0., -DIAGONAL],
    ];
    let mut wave = line(
        id,
        label,
        &path,
        n,
        [start, 0, end - 40],
        [BLUE, TEAL, SILVER],
    );
    wave["schedule"]["interval_ticks"] = json!(step);
    wave["transform"] = json!({
        "translation":{"const":origin},
        "rotation_deg":track(&[(start,[0.;3]),(end,[0.,48.,0.])]),
        "scale":{"keyframes":[{"tick":start,"value":[0.15,0.15,0.15],"easing":"ease_out"},{"tick":end,"value":[radius,radius,radius]}]}
    });
    let s = &mut wave["source"]["settings"];
    s["closed"] = json!(true);
    s["normal"] = json!([0., 1., 0.]);
    s["write"]["tip"] = json!(0);
    s["style"] = json!({"name":"水纹","colors":[[0,BLUE],[0.23,TEAL],[0.39,SILVER],[0.5,BLUE],[0.83,TEAL],[1,BLUE]],
        "grain":[[0,0.48],[0.3,1.04],[0.61,0.74],[1,0.48]]});
    s["temporal"] = json!({"mode":"interleave","phases":6});
    wave
}

// Each point is a velocity. The animated scale multiplies it by elapsed
// time, and the common downward translation contributes -g*t²/2.
fn splash(id: &str, label: &str, origin: V, start: u32) -> [Value; 3] {
    // Split by time of flight so every droplet stops at the waterline.
    [
        (16,"近",[[1.61,0.93],[-1.69,0.36],[0.16,1.35]]),
        (24,"中",[[1.19,-0.57],[-0.54,1.35],[-1.22,-0.83]]),
        (32,"远",[[0.47,-0.72],[-0.74,-0.47],[0.25,0.88]]),
    ].map(|(duration,suffix,kicks)|{
        let flight=f64::from(duration)/16.;
        let points:Vec<_>=kicks.into_iter().map(|[x,z]|json!({"position":[x,1.32*flight,z]})).collect();
        let mut move_keys=vec![];
        for dt in (0..=duration).step_by(4){
            let u = f64::from(dt) / 16.;
            move_keys.push((start+dt,[origin[0],origin[1]-1.32*u*u,origin[2]]));
        }
        let end=start+duration;
        json!({
            "id":format!("{id}_{duration}"),"label":format!("{label} · {suffix}"),
            "source":{"type":"points","points":points},
            "schedule":{"type":"repeating","start_tick":start,"end_tick":end,"interval_ticks":2},
            "transform":{"translation":track(&move_keys),"scale":track(&[(start,[0.01;3]),(end,[flight;3])])},
            "output":{"particle":"minecraft:dust","config":{"color":{"const":SILVER},"scale":{"keyframes":[
                {"tick":start,"value":0.68},{"tick":start+duration/2,"value":0.47},{"tick":end-1,"value":0.15}
            ]}}}
        })
    })
}

fn water(doc: &mut Value, light: bool) {
    let takeoff = [-2.54, 1.86, 0.47];
    let landing = [2.97, 1.86, -0.73];
    let layers = doc["emitters"].as_array_mut().unwrap();
    if light {
        layers.push(ring(
            "last_wave",
            "落水余波",
            landing,
            [216, 300, 3],
            12,
            2.84,
        ));
    } else {
        layers.extend([
            ring("wake", "破水", takeoff, [103, 164, 2], 11, 1.72),
            ring("impact", "入水", landing, [201, 266, 2], 11, 1.86),
            ring("last_wave", "远涟", landing, [236, 303, 2], 23, 3.34),
        ]);
        layers.extend(splash("mist", "离水珠", takeoff, 112));
        layers.extend(splash("drops", "落水珠", landing, 202));
    }
}

fn practice(doc: &mut Value, name: &str) -> usize {
    let mut stroke = pen(
        "practice",
        name,
        &[
            [-3.86, -0.36, 1.18],
            [-3.12, 0.52, 1.43],
            [-1.54, 0.75, 0.8],
            [-0.53, 0., 0.02],
            [1.08, -0.79, -0.76],
            [2.8, -0.33, -1.64],
            [3.89, 0.68, -2.1],
        ],
        12,
        [3, 0, 200],
        [TEAL, CREAM, GOLD],
    );
    stroke["schedule"]["interval_ticks"] = json!(3);
    stroke["transform"]["translation"] = json!({"const":[0.,3.2,0.]});
    stroke["cadence"]["screen"] = json!({"profile":"repair","gap_px":12});
    if name == "断线重连" {
        stroke["transform"]["rotation_deg"] = track(&[
            (4, [0., -40., 0.]),
            (74, [2., -16., -12.]),
            (115, [0., 21., 15.]),
            (228, [0., 42., 5.]),
        ]);
    } else {
        stroke["transform"]["translation"] = track(&[
            (4, [0., 2.1, 0.]),
            (84, [0., 1.85, 0.]),
            (107, [0., 4.59, 0.]),
            (146, [0., 4.68, 0.]),
            (171, [0., 2.08, 0.]),
            (231, [0., 2.24, 0.]),
        ]);
        stroke["source"]["settings"]["points"] = json!([
            [-2.57, 0., -0.07],
            [-1.25, 0.77, -0.03],
            [-0.46, 0.51, 0.31],
            [0.68, -0.49, 0.14],
            [2.33, 0.29, -0.07]
        ]);
        stroke["cadence"]["sensitivity"] = json!(0.97);
    }
    if name == "疾笔留形" {
        // Only the rising stroke is marked. The descent is left to the
        // automatic pass, allowing both motions to be inspected in one clip.
        stroke["cadence"]["screen"]["rules"] = json!([
            {"start":84,"end":108,"arc":[0.28,0.7],"action":"retime"}
        ]);
    }
    if name == "主次分明" {
        stroke["source"]["settings"]["count"] = json!(5);
        stroke["cadence"]["screen"] =
            json!({"profile":"repair","group":"pair","priority":95,"lend":0.});
        let mut spare = pen(
            "shadow",
            "静水",
            &[
                [-1.3, 0.08, 0.],
                [-0.49, 0., 0.06],
                [0.34, -0.09, 0.],
                [1.17, -0.06, 0.],
            ],
            7,
            [3, 0, 200],
            [BLUE, TEAL, BLUE],
        );
        spare["schedule"]["interval_ticks"] = json!(3);
        spare["transform"]["translation"] = json!({"const":[0.,1.04,0.]});
        spare["cadence"]["minimum"] = json!(2);
        spare["cadence"]["screen"] =
            json!({"profile":"repair","group":"pair","priority":12,"lend":0.56});
        doc["emitters"] = json!([stroke, spare]);
    } else {
        doc["emitters"] = json!([stroke]);
    }
    0
}

pub(super) fn apply(step: &str, doc: &mut Value) -> Option<(u32, usize)> {
    match step {
        "跃鲤起笔" | "一跃起笔" => {
            begin(doc, step == "一跃起笔");
            Some((76, 0))
        }
        "金尾双鳍" => {
            fins(doc);
            Some((126, 3))
        }
        "鱼跃成弧" => {
            jump(doc);
            Some((164, 0))
        }
        "入水生波" | "落水余波" => {
            water(doc, step == "落水余波");
            Some((164, 0))
        }
        "断线重连" | "疾笔留形" | "主次分明" => Some((96, practice(doc, step))),
        "屏幕描尾" | "鱼尾补笔" => {
            for tail in doc["emitters"].as_array_mut()?.get_mut(4..=5)? {
                tail["cadence"]["screen"] = if step == "屏幕描尾" {
                    json!({"profile":"screen","spacing_px":11})
                } else {
                    json!({"profile":"repair","group":"fish","lend":0.1})
                };
            }
            Some((254, 4))
        }
        _ => None,
    }
}
