//! The local-paint lesson builds ordinary editable geometry and brush layers.
//! All selections keep material addresses, including points absent at the playhead.
use super::*;

const JADE: V = [0.21, 0.87, 0.77];
const SUN: V = [1., 0.68, 0.18];
const VERMILION: V = [1., 0.072, 0.037];

type Choice = (&'static str, &'static [&'static str]);

pub(super) fn offer(doc: &Value) -> Option<Choice> {
    let layers = doc["emitters"].as_array()?;
    let first = layers.first()?["id"].as_str()?;
    let names = doc["vision"]["brushes"].as_array();
    let stage = names
        .and_then(|a| a.last())
        .and_then(|b| b["name"].as_str())
        .unwrap_or("");
    match (first, layers.len(), stage) {
        ("pool", 1, "") if doc.get("vision").is_none() => Some((
            "选游鱼、点睛或留白的起稿。",
            &["勾出白鲤", "聚墨成鲤", "略写鱼身"],
        )),
        ("pool", 2, "") if layers[1]["id"] == "silk" => {
            Some(("在背线上分三段染金，依次显色。", &["金线游背"]))
        }
        ("pool", 2, "背线 · 第三笔") => Some(("让眼睛在鳞光之后显现。", &["朱砂点睛"])),
        ("pool", 2, "眼 · 点睛") => Some(("保留末梢，将尾鳍染成水色。", &["绡尾随波"])),
        ("pool", 2, "") if layers[1]["id"] == "sketch" => {
            Some(("淡去腹线，中段留白，只亮眼与尾。", &["疏写留白"]))
        }
        ("pool", 3, "")
            if layers[1]["id"] == "ivory"
                && layers[2]["id"] == "wash"
                && doc["vision"]["avoid"] == true
                && names.is_none() =>
        {
            Some(("先保存原版。给每条鱼的眼睛单独收笔。", &["游鱼收笔"]))
        }
        ("pool", 3, "墨鲤 · 净额") => {
            Some(("保留尾叉、背线和鳍端的亮度与连贯性。", &["护住鳍线"]))
        }
        ("stand", 5, "")
            if doc["vision"]["avoid"] == true
                && names.is_none()
                && layers[2]["id"] == "moon"
                && doc
                    .pointer(
                        "/contacts/simulation/emitters/0/events/2/score/groups/0/guide/detours",
                    )?
                    .as_array()?
                    .len()
                    == 3 =>
        {
            Some(("只保护月环的八个点，保留灯影避让。", &["月满如初"]))
        }
        ("stroke", 1, "") if doc.get("vision").is_none() => Some((
            "选原有运笔、单点练习或长锋练习。",
            &["保留笔痕", "一点着红", "长锋入纸"],
        )),
        ("cinder", 1, "") if doc.get("vision").is_none() => {
            Some(("沿用火星，或拉开散点画一缕墨烟。", &["渐熄", "墨烟起势"]))
        }
        ("reed_tip", 1, "") => Some(("从笔尖到笔根，依次刷上朱、金、青。", &["蘸墨三色"])),
        ("smoke", 1, "") => Some(("缩小外圈，交错散开，保留内芯。", &["虚实晕染"])),
        _ => None,
    }
}

// Both versions share the same animated fish. The eye and gold line arrive
// later through masks. Nothing needs to be swapped out at the turning point.
fn portrait(sparse: bool) -> Value {
    let mut fish = draw_fish(true);
    swim(&mut fish, true);
    fish["id"] = json!(if sparse { "sketch" } else { "silk" });
    fish["label"] = json!(if sparse {
        "疏线 · 留白"
    } else {
        "绡尾 · 白鲤"
    });
    let shapes = fish["source"]["settings"]["points"].as_array_mut().unwrap();
    for (i, point) in shapes.iter_mut().enumerate() {
        let color = match i {
            10 | 29 => [0.3, 0.43, 0.51],
            14..=19 | 33..=38 => SILVER,
            39..=42 => PEARL,
            _ => [0.82, 0.92, 1.],
        };
        point["color"] = json!(color);
        if matches!(i,14..=19|33..=38) {
            let p = &mut point["at"];
            p[0] = json!(-1.23 + (p[0].as_f64().unwrap() + 1.23) * 1.35);
            p[1] = json!(p[1].as_f64().unwrap() * 1.3);
        }
    }
    fish["schedule"] =
        json!({"type":"repeating","start_tick":43,"end_tick":295,"interval_ticks":2});
    fish["density"] = keys(&[(40, 0.04), (59, 0.58), (78, 1.), (252, 1.), (296, 0.)]);
    let path = &mut fish["transform"];
    path["translation"] = keys(&[
        (40, [-0.25, 3.15, 0.]),
        (76, [-2.76, 2.86, 0.5]),
        (115, [-1.55, 3.55, 0.79]),
        (148, [1.3, 3.97, 0.08]),
        (170, [2.54, 3.4, -0.42]),
        (195, [1.28, 2.35, -0.94]),
        (231, [-1.8, 2.66, 0.13]),
        (254, [-2.36, 3.24, 0.57]),
        (292, [4.6, 5.07, -0.24]),
    ]);
    path["rotation_deg"] = keys(&[
        (40, [21., 0., 185.]),
        (68, [37., 6., 104.]),
        (85, [24., 5., 19.]),
        (117, [12., -4., -3.]),
        (148, [-15., -7., -8.]),
        (169, [-28., 2., -93.]),
        (191, [-12., 6., -173.]),
        (223, [26., -6., -184.]),
        (243, [39., 8., -239.]),
        (261, [15., 6., -335.]),
        (299, [-15., 0., -346.]),
    ]);
    path["scale"] = keys(&[
        (42, [0.17; 3]),
        (74, [1.05; 3]),
        (118, [1.53; 3]),
        (168, [1.08; 3]),
        (214, [1.33; 3]),
        (256, [1.06; 3]),
        (296, [1.32; 3]),
    ]);
    fish
}

fn study(smoke: bool) -> Value {
    let mut s = forms::empty();
    s.points.clear();
    for i in 0..27 {
        let t = i as f64 / 26.;
        let theta = t * std::f64::consts::TAU;
        let p = if smoke {
            let r = 0.13 + 1.48 * t;
            [
                r * libm::cos(theta * 2.6),
                2.13 * t - 0.92,
                r * libm::sin(theta * 2.6),
            ]
        } else {
            [
                4.1 - 8.2 * t,
                libm::sin(theta) * 0.89,
                0.57 * libm::cos(theta),
            ]
        };
        let idx = dot(&mut s, 0, p, PEARL, 0.87 - 0.39 * t);
        s.points[idx].pin = false;
    }
    let mut layer = rig(
        s,
        if smoke { "smoke" } else { "reed_tip" },
        if smoke { "墨烟" } else { "长锋" },
        240,
    );
    layer["schedule"] =
        json!({"type":"repeating","start_tick":0,"end_tick":223,"interval_ticks":3});
    if smoke {
        layer["transform"] = json!({
            "translation":keys(&[(0,[-1.65,1.5,0.]),(90,[-0.21,3.12,0.53]),(222,[1.9,5.6,0.])]),
            "scale":keys(&[(0,[0.035;3]),(140,[1.08;3]),(222,[1.48;3])]),
            "rotation_deg":keys(&[(0,[0.;3]),(222,[18.,490.,-39.])])});
        layer["density"] = keys(&[(0, 0.48), (61, 1.), (147, 1.), (223, 0.1)]);
    } else {
        layer["transform"]["rotation_deg"] = keys(&[
            (0, [0., -27., 33.]),
            (78, [13., 21., -15.]),
            (144, [-35., 3., 21.]),
            (222, [33., -18., -8.]),
        ]);
        layer["transform"]["scale"] = keys(&[
            (0, [0.03; 3]),
            (56, [1.; 3]),
            (191, [1.; 3]),
            (224, [0.24; 3]),
        ]);
    }
    layer
}

fn apply(doc: &mut Value, layer: Value) {
    if doc["vision"].get("brushes").is_none() {
        doc["vision"]["brushes"] = json!([]);
    }
    doc["vision"]["brushes"].as_array_mut().unwrap().push(layer);
}

fn outline(doc: &mut Value, id: &str) {
    let mut tail = json!({"name":"尾叉 · 保形","emitter":id,
        "spans":[{"first":14,"last":19},{"first":33,"last":38}],
        "locks":{"continuity":true,"intensity":true}});
    // Keep the B/C study a single-variable comparison. Only the portrait
    // reinterprets the protected tail with a blue-green trailing stroke.
    if id == "silk" {
        tail["name"] = json!("尾叉 · 水色");
        tail["color"] = json!(JADE);
        tail["opacity"] = json!(0.84);
        tail["glow"] = json!(1.14);
        tail["mode"] = json!("trail");
        tail["fade_out"] = json!(26);
    }
    apply(doc, tail);
    apply(
        doc,
        json!({"name":"背与鳍 · 提亮","emitter":id,
        "weights":{"21":0.68,"22":1.,"23":1.,"24":0.9,"25":0.74,"13":0.82,"32":0.82},
        "locks":{"continuity":true,"intensity":true}}),
    );
}

pub(super) fn step(doc: &mut Value, label: &str) -> u32 {
    match label {
        "聚墨成鲤" | "略写鱼身" => {
            let sparse = label == "略写鱼身";
            let mut fall = ripple();
            fall["transform"]["scale"] = keys(&[
                (1, [2.87; 3]),
                (34, [1.34; 3]),
                (61, [0.21; 3]),
                (79, [0.06; 3]),
            ]);
            fall["transform"]["rotation_deg"] = keys(&[(0, [24., 7., 0.]), (78, [38., 9., 226.])]);
            fall["transform"]["translation"] =
                keys(&[(0, [0., 3.66, 0.]), (57, [-1.53, 3.12, 0.29])]);
            fall["density"] = keys(&[(0, 0.49), (23, 0.86), (52, 0.8), (79, 0.)]);
            fall["output"]["config"]["scale"] = keys(&[(1, 0.64), (62, 0.96), (79, 0.19)]);
            fall["schedule"]["start_tick"] = json!(2); // pool and fish use opposite parities
            fall["schedule"]["interval_ticks"] = json!(2);
            doc["emitters"] = json!([fall, portrait(sparse)]);
            doc["vision"] = json!({"history":40,"mode":"crisp","strength":0.29,"budget":260});
            115
        }
        "金线游背" => {
            for (i, (first, last)) in [(20, 22), (23, 25), (26, 28)].into_iter().enumerate() {
                apply(
                    doc,
                    json!({"name":(["背线 · 第一笔","背线 · 第二笔","背线 · 第三笔"][i]),
                    "emitter":"silk","start":48+9*i,"fade_in":12,"fade_out":31,
                    "spans":[{"first":first,"last":last}],"color":SUN,"grain":1.22,
                    "locks":{"intensity":true,"continuity":true}}),
                );
            }
            79
        }
        "朱砂点睛" => {
            apply(
                doc,
                json!({"name":"眼 · 点睛","emitter":"silk","start":84,"fade_in":6,
                "weights":{"10":1.,"29":1.},"color":VERMILION,"grain":0.78,"glow":0.94,
                "locks":{"emission":true,"color":true,"position":true}}),
            );
            91
        }
        "绡尾随波" => {
            outline(doc, "silk");
            141
        }
        "疏写留白" => {
            apply(
                doc,
                json!({"name":"水隙 · 疏线","emitter":"sketch",
                "spans":[{"first":1,"last":9},{"first":11,"last":13},{"first":30,"last":32},{"first":39,"last":42}],
                "density":0.12,"grain":0.78,"glow":0.83}),
            );
            apply(
                doc,
                json!({"name":"一线 · 金","emitter":"sketch","spans":[{"first":20,"last":28}],
                "color":SUN,"locks":{"continuity":true}}),
            );
            apply(
                doc,
                json!({"name":"一眼 · 红","emitter":"sketch","start":68,"fade_in":8,
                "weights":{"10":1.,"29":1.},"color":VERMILION,"grain":0.79,
                "locks":{"emission":true,"color":true}}),
            );
            141
        }
        "游鱼收笔" => {
            for (name, id) in [("白鲤", "ivory"), ("墨鲤", "wash")] {
                apply(
                    doc,
                    json!({"name":format!("{name} · 收笔"),"emitter":id,"weights":{"10":1.,"29":1.},
                    "grain":0.72,"glow":0.86,"locks":{"emission":true,"position":true,"color":true}}),
                );
                apply(
                    doc,
                    json!({"name":format!("{name} · 净额"),"emitter":id,"weights":{"39":1.,"40":0.91},
                    "color":if id=="ivory"{SUN}else{SILVER},"grain":0.82,"glow":0.92}),
                );
            }
            151
        }
        "护住鳍线" => {
            for id in ["ivory", "wash"] {
                outline(doc, id);
            }
            151
        }
        "月满如初" => {
            apply(
                doc,
                json!({"name":"冷月 · 八点","emitter":"moon","spans":[{"first":0,"last":7}],
                "mode":"natural","locks":{"emission":true,"position":true,"grain":true,"color":true,"continuity":true,"intensity":true}}),
            );
            216
        }
        "一点着红" => {
            doc["vision"] = json!({"mode":"natural","history":36});
            apply(
                doc,
                json!({"name":"外晕 · 退青","emitter":"stroke","spans":[{"first":1,"last":6}],
                "grain":0.76,"color":WASH,"glow":0.8}),
            );
            apply(
                doc,
                json!({"name":"笔心 · 朱砂","emitter":"stroke","weights":{"0":1.},"color":VERMILION,
                "start":36,"fade_in":12,"grain":0.72,"locks":{"color":true,"emission":true}}),
            );
            122
        }
        "长锋入纸" | "墨烟起势" => {
            doc["emitters"] = json!([study(label == "墨烟起势")]);
            doc["vision"] = json!({"history":36,"mode":"natural"});
            93
        }
        "蘸墨三色" => {
            for (i, (a, b, color)) in [(0, 8, VERMILION), (9, 17, SUN), (18, 26, JADE)]
                .into_iter()
                .enumerate()
            {
                apply(
                    doc,
                    json!({"name":(["锋 · 朱","身 · 金","根 · 青"][i]),"emitter":"reed_tip","spans":[{"first":a,"last":b}],
                    "color":color,"start":i*11,"fade_in":12,"fade_out":22,"glow":([0.86,1.,1.3][i]),
                    "locks":{"continuity":true}}),
                );
            }
            123
        }
        "虚实晕染" => {
            for (i, (a, b, c)) in [(0, 6, PEARL), (7, 15, JADE), (16, 26, WASH)]
                .into_iter()
                .enumerate()
            {
                apply(
                    doc,
                    json!({"name":(["内芯","晕开","外烟"][i]),"emitter":"smoke","spans":[{"first":a,"last":b}],
                    "color":c,"density":1.-i as f64*0.18,"glow":1.28-i as f64*0.23,
                    "mode":"dissolve","start":i*10,"fade_in":17,"opacity":0.96}),
                );
            }
            129
        }
        _ => super::step(doc, label),
    }
}
