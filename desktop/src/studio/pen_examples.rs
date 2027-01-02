//! Construction steps shared by the ribbon and the blank-canvas exercises.
//! Each step creates ordinary editable emitters. No sample files are read here.
use super::{
    Node, Studio,
    assembly::{button, hit},
};
use eframe::egui::Ui;
use serde_json::{Value, json};

mod autumn;
mod bell;
mod bloom;
mod cloud;
mod edge;
mod ferry;
mod flock;
mod frost;
mod hall;
mod kite;
mod lamp;
mod leap;
mod pearl;
mod puff;
mod rain;
mod reed;
mod skiff;
mod skim;
mod snow;
mod swallow;
mod swarm;
mod swift;
mod willow;

type V = [f64; 3];
const ROOT: V = [-0.52, 0.72, 0.04];
const JADE: V = [0.14, 0.86, 0.68];
const LIGHT: V = [0.69, 1., 0.87];
const GOLD: V = [1., 0.64, 0.12];
const PEARL: V = [0.98, 0.93, 1.];
const PLUM: V = [0.84, 0.41, 0.66];

fn line(id: &str, name: &str, points: &[V], count: u32, write: [u32; 3], colors: [V; 3]) -> Value {
    let [start, duration, vanish] = write;
    let end = vanish + 40;
    json!({
        "id":id,"label":name,
        "schedule":{"type":"repeating","start_tick":start,"end_tick":end,"interval_ticks":2},
        "transform":{},
        "source":{"type":"generator","kind":"ink_stroke","settings":{
            "points":points,"count":count,"smooth":0.92,"normal":[0,0,1],
            "style":{"name":name,"width":[[0,0],[0.28,0.14],[0.68,0.08],[1,0]],
                "grain":[[0,0.87],[0.28,1.18],[0.72,0.91],[1,0.48]],
                "colors":[[0,colors[0]],[0.53,colors[1]],[1,colors[2]]],"feather":0.17,"scatter":0.009,"twist":18},
            "write":{"start":start,"duration":duration,"hold":vanish-start-duration,"fade":40,"ease":0.66,"tip":1,"glow":0.58}
        }},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":0.72}}}
    })
}

fn keyed(keys: &[(u32, V)]) -> Value {
    json!({"keyframes":keys.iter().map(|(tick,value)|json!({"tick":tick,"value":value})).collect::<Vec<_>>()})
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

fn breeze(layer: &mut Value, amount: f64, phase: f64) {
    layer["source"]["settings"]["wind"] =
        json!({"vector":[amount,0.044,0.56*amount],"period":96,"phase":phase});
}

fn leaf(single: bool) -> Value {
    let (id, points, count, times) = if single {
        (
            "single_leaf",
            vec![
                [-2.84, 1.27, -0.67],
                [-1.75, 1.58, -0.07],
                [-0.72, 2.65, 0.55],
                [0.83, 4.32, 0.81],
                [2.13, 4.84, 0.38],
                [3.44, 4.24, -0.78],
            ],
            18,
            [6, 84, 274],
        )
    } else {
        (
            "reed_left",
            vec![
                ROOT,
                [-0.73, 1.36, 0.28],
                [-1.32, 2.77, 0.72],
                [-2.48, 3.82, 0.68],
                [-3.84, 3.99, 0.01],
                [-4.78, 3.24, -0.74],
            ],
            20,
            [30, 56, 262],
        )
    };
    let mut a = line(
        id,
        "长叶",
        &points,
        count,
        times,
        [[0.09, 0.38, 0.53], JADE, LIGHT],
    );
    let s = &mut a["source"]["settings"];
    s["style"]["width"] = json!([[0, 0.02], [0.22, 0.24], [0.45, 0.32], [0.76, 0.11], [1, 0]]);
    s["style"]["twist"] = json!(123);
    s["protect"] = json!([0.4, 0.81]);
    a
}

fn orchid(step: &str, doc: &mut Value) -> (Vec<Value>, u32) {
    match step {
        "幽兰起势" => {
            doc["timeline"]["duration_ticks"] = 320.into();
            let mut drop = line(
                "ink_drop",
                "墨落",
                &[[-0.94, 5.34, 0.14], [-0.58, 2.25, 0.08], ROOT],
                9,
                [0, 27, 29],
                [LIGHT, JADE, [0.11, 0.34, 0.59]],
            );
            let s = &mut drop["source"]["settings"];
            s["style"]["grain"] = json!([[0, 0.12], [0.85, 0.54], [1, 1.32]]);
            s["write"]["tip"] = json!(2);
            (vec![drop], 26)
        }
        "抽叶" => {
            let mut left = leaf(false);
            let mut right = line(
                "reed_right",
                "折叶",
                &[
                    ROOT,
                    [0.35, 1.17, -0.07],
                    [1.54, 2.15, -0.33],
                    [2.89, 2.61, -0.82],
                    [4.27, 2.26, -0.4],
                    [4.81, 1.44, 0.13],
                ],
                20,
                [43, 45, 268],
                [[0.16, 0.43, 0.41], [0.33, 0.94, 0.56], [0.86, 1., 0.55]],
            );
            let mut back = line(
                "reed_back",
                "远叶",
                &[
                    ROOT,
                    [-0.42, 1.66, -0.24],
                    [-0.73, 3.57, -1.01],
                    [-1.54, 4.97, -1.25],
                    [-2.54, 5.38, -0.49],
                ],
                14,
                [60, 42, 256],
                [[0.09, 0.28, 0.45], [0.16, 0.64, 0.77], LIGHT],
            );
            for (l, amt, phase) in [
                (&mut left, 0.23, 0.),
                (&mut right, 0.28, 0.14),
                (&mut back, 0.18, -0.12),
            ] {
                breeze(l, amt, phase);
            }
            (vec![left, right, back], 96)
        }
        "引茎" => {
            let stem = line(
                "stem",
                "花梗",
                &[
                    ROOT,
                    [-0.05, 2.08, 0.41],
                    [0.21, 3.56, 0.36],
                    [0.69, 4.31, 0.24],
                    [1.33, 4.58, 0.02],
                ],
                10,
                [90, 46, 278],
                [[0.24, 0.66, 0.44], [0.68, 0.87, 0.39], [1., 0.91, 0.58]],
            );
            (vec![stem], 136)
        }
        "兰花五瓣" => {
            let center = [1.33, 4.58, 0.02];
            let tips = [
                ([0.56, 6.52, 0.65], [0.38, 5.64, 0.31], [1.29, 5.77, 0.58]),
                (
                    [3.19, 5.92, -0.58],
                    [2.19, 5.74, -0.15],
                    [2.55, 4.77, -0.26],
                ),
                ([3.66, 4.01, 0.74], [2.71, 4.83, 0.53], [2.43, 3.85, 0.44]),
                (
                    [-0.25, 4.93, -0.92],
                    [0.41, 5.36, -0.53],
                    [0.52, 4.42, -0.45],
                ),
                ([1.09, 3.29, 1.13], [1.72, 3.76, 0.74], [0.65, 3.62, 0.92]),
            ];
            let mut layers = vec![];
            for (i, (end, high, low)) in tips.into_iter().enumerate() {
                let start = [135, 144, 153, 162, 173][i];
                let mut stroke = line(
                    &format!("petal_{i}"),
                    ["上萼", "右瓣", "侧萼", "左瓣", "唇瓣"][i],
                    &[center, high, end, low],
                    if i % 2 == 0 { 10 } else { 8 },
                    [start, 24, 264 + i as u32 * 3],
                    [if i == 4 { GOLD } else { PLUM }, PEARL, [0.95, 0.65, 0.87]],
                );
                let s = &mut stroke["source"]["settings"];
                s["closed"] = true.into();
                s["protect"] = json!([0.5]);
                s["write"]["tip"] = 0.into();
                s["style"]["grain"] = json!([[0, 0.72], [0.4, 1.06], [1, 0.83]]);
                breeze(&mut stroke, 0.084, 0.03 * i as f64);
                layers.push(stroke);
            }
            (layers, 192)
        }
        "花心点金" => {
            let mut a = line(
                "stamen",
                "花心",
                &[[1.16, 4.51, 0.13], [1.42, 4.49, 0.56], [1.66, 4.72, 0.91]],
                6,
                [185, 15, 275],
                [PLUM, GOLD, [1., 0.97, 0.41]],
            );
            a["source"]["settings"]["style"]["scatter"] = json!(0.087);
            a["output"]["config"]["scale"]["const"] = json!(0.93);
            (vec![a], 209)
        }
        _ => unreachable!(),
    }
}

fn study(step: &str, doc: &mut Value) -> u32 {
    match step {
        "一叶起势" => {
            doc["timeline"]["duration_ticks"] = 320.into();
            doc["emitters"] = json!([leaf(true)]);
            110
        }
        "清风拂叶" => {
            breeze(&mut doc["emitters"][0], 0.36, -0.18);
            132
        }
        "一笔起线" => {
            doc["timeline"]["duration_ticks"] = 240.into();
            let mut l = line(
                "practice",
                "一笔",
                &[
                    [-3.6, 2.1, 0.3],
                    [-2.35, 3.61, -0.32],
                    [-0.79, 3.56, -0.6],
                    [0.91, 2.8, 0.28],
                    [2.31, 2.89, 0.54],
                    [3.55, 4.26, 0.12],
                ],
                24,
                [4, 0, 200],
                [LIGHT, LIGHT, LIGHT],
            );
            let s = &mut l["source"]["settings"];
            s["style"] = json!({"name":"细线","colors":[[0,LIGHT]]});
            s["write"]["tip"] = 0.into();
            doc["emitters"] = json!([l]);
            90
        }
        "提按收锋" => {
            let s = &mut doc["emitters"][0]["source"]["settings"];
            s["style"] = json!({"name":"提按","grain":[[0,0.35],[0.23,1.36],[0.49,0.61],[0.75,1.45],[1,0.21]],"width":[[0,0],[0.2,0.28],[0.49,0.04],[0.75,0.33],[1,0]],"colors":[[0,JADE],[0.5,LIGHT],[1,GOLD]]});
            s["protect"] = json!([0.23, 0.49, 0.75]);
            100
        }
        "笔尖流光" => {
            doc["emitters"][0]["source"]["settings"]["write"] = json!({"start":4,"duration":134,"hold":56,"fade":40,"ease":0.74,"tip":2,"glow":1.0});
            98
        }
        _ => unreachable!(),
    }
}

// Trace the author's existing fish rather than maintaining a second motion path.
fn trace_fish(doc: &mut Value) {
    let body = doc["emitters"][1].clone();
    let rig = &body["source"]["settings"];
    let points = &rig["points"];
    let mut fins = body.clone();
    fins["source"]["settings"]["points"] = json!([
        points[10], points[11], points[12], points[13], points[29], points[30], points[31],
        points[32]
    ]);
    fins["label"] = "双眼与胸鳍".into();
    doc["vision"]["brushes"] = json!([{"name":"眼 · 点睛","emitter":"silk","start":84,"fade_in":6,"weights":{"0":1.,"4":1.},"color":[1.,0.072,0.037],"grain":0.78,"glow":0.94,"locks":{"emission":true}}]);
    let layers = doc["emitters"].as_array_mut().unwrap();
    layers[1] = fins;
    let blue = [0.34, 0.75, 0.95];
    type Section = (&'static str, &'static str, &'static [usize], u32, [V; 3]);
    let specs: [Section; 5] = [
        (
            "belly",
            "鱼腹",
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
            10,
            [PEARL, [0.75, 0.84, 1.], blue],
        ),
        (
            "back",
            "金背",
            &[0, 20, 21, 22, 23, 24, 25, 26, 27, 28],
            10,
            [[1., 0.95, 0.52], GOLD, [0.96, 0.46, 0.08]],
        ),
        (
            "tail_high",
            "上尾",
            &[28, 33, 34, 35, 36, 37],
            5,
            [LIGHT, JADE, blue],
        ),
        (
            "tail_low",
            "下尾",
            &[9, 14, 15, 16, 17, 18],
            5,
            [blue, JADE, LIGHT],
        ),
        (
            "scale_line",
            "鳞光",
            &[39, 40, 41, 42],
            4,
            [GOLD, [1., 0.85, 0.42], LIGHT],
        ),
    ];
    for (id, name, indices, count, colors) in specs {
        let path: Vec<&Value> = indices.iter().map(|&i| &points[i]["at"]).collect();
        let mut l = body.clone();
        l["id"] = id.into();
        l["label"] = name.into();
        let wide = id == "back";
        l["source"] = json!({"type":"generator","kind":"ink_stroke","settings":{
            "points":path,"count":count,"smooth":0.82,"rig":rig,"protect":[0.,1.],
            "style":{"name":name,"width":[[0,0],[0.32,0.08],[1,0]],
              "grain":[[0,0.61],[0.4,if wide {1.04}else{0.82}],[1,0.48]],
              "colors":[[0,colors[0]],[0.48,colors[1]],[1,colors[2]]]},
            "write":{"start":43,"duration":0}
        }});
        layers.push(l);
    }
}

fn animate_fish(doc: &mut Value) {
    for (layer, (start, duration)) in doc["emitters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .skip(2)
        .zip([(43, 32), (49, 38), (81, 26), (89, 27), (110, 19)])
    {
        layer["source"]["settings"]["write"] =
            json!({"start":start,"duration":duration,"ease":0.52,"glow":0.97});
    }
}

fn offer(doc: &Value) -> &'static [&'static str] {
    let Some(l) = doc["emitters"].as_array() else {
        return &[];
    };
    let Some(first) = l.first() else { return &[] };
    for next in [
        swarm::offer,
        skim::offer,
        swallow::offer,
        flock::offer,
        bloom::offer,
        puff::offer,
        hall::offer,
        bell::offer,
        rain::offer,
        pearl::offer,
    ] {
        let steps = next(doc);
        if !steps.is_empty() {
            return steps;
        }
    }
    let skiff = skiff::offer(doc);
    if skiff.contains(&"赤蜓同轨") && first["id"] == "reed" && l.len() == 5 {
        return &["赤蜓同轨", "赤蜓三落"];
    }
    if !skiff.is_empty() {
        return skiff;
    }
    let ferry = ferry::offer(doc);
    if !ferry.is_empty() {
        return ferry;
    }
    let lamp = lamp::offer(doc);
    if !lamp.is_empty() {
        return lamp;
    }
    let autumn = autumn::offer(doc, l);
    if !autumn.is_empty() {
        return autumn;
    }
    let frost = frost::offer(doc, l);
    if !frost.is_empty() {
        return frost;
    }
    let s = &first["source"]["settings"];
    match (first["id"].as_str().unwrap_or(""), l.len()) {
        ("empty_canvas", 1) => &[
            "一笔起线",
            "剪水青翼",
            "轻沾青翼",
            "燕阵剪翼",
            "分飞剪翼",
            "双燕弯翼",
            "擦肩弯翼",
            "归雁双翼",
            "孤鸿双翼",
            "花潮新芽",
            "初蕾新芽",
            "蒲风立茎",
            "一絮立茎",
            "勾檐悬铃",
            "一枝垂铃",
            "风铃悬竹",
            "一声勾铃",
            "听雨荷叶",
            "一响勾叶",
            "跳珠展叶",
            "三涟勾叶",
            "蜓戏立蒲",
            "轻点立蒲",
            "渡萤起枝",
            "一萤起枝",
            "染秋起枝",
            "初红起枝",
            "霜菊立茎",
            "一瓣起笔",
            "芦雪立苇",
            "一穗起笔",
            "风竹立竿",
            "一枝起笔",
            "风柳起枝",
            "柳梢起枝",
            "纸鸢立骨",
            "牵丝立骨",
            "跃鲤起笔",
            "一跃起笔",
            "回锋起笔",
            "一划起笔",
            "燕回起笔",
            "一掠起笔",
            "行云起势",
            "一缕起势",
            "一叶起势",
            "幽兰起势",
        ],
        ("bark", _) if doc["groups"][0]["id"] == "willow" => reed::willow_offer(l),
        ("culm", _) if doc["groups"][0]["id"] == "bamboo" => snow::offer(doc, l),
        ("rush", _) if doc["groups"][0]["id"] == "marsh" => snow::offer(doc, l),
        ("keel", n)
            if first["group"] == "kite"
                && doc["groups"][0]["id"] == "kite"
                && doc["groups"][0]["transform"]["translation"]
                    .get("const")
                    .is_some() =>
        {
            match n {
                1 => &["描金双翼"],
                2 if l[1]["id"] == "bow" => &["描金双翼"],
                3 if l[1]["id"] == "left_sail" && l[2]["id"] == "right_sail" => &["风中系绫"],
                6 if l[1]["id"] == "bow"
                    && l[2]["id"] == "left_sail"
                    && l[4]["id"] == "right_sail" =>
                {
                    &["风中系绫"]
                }
                4 if l[3]["id"] == "silk_red" => &["翻飞散墨"],
                8 if l[7]["id"] == "silk_blue" => &["翻飞散墨"],
                _ => &[],
            }
        }
        ("amber_back", n)
            if n >= 3
                && first["group"] == "carp"
                && doc["groups"][0]["id"] == "carp"
                && l[1]["id"] == "pearl_belly"
                && l[2]["id"] == "cinnabar" =>
        {
            let light = first["schedule"]["interval_ticks"] == 3;
            let motion = &doc["groups"][0]["transform"]["translation"];
            match (light, n, motion.get("const").is_some()) {
                (false, 3, true) => &["金尾双鳍"],
                (false, 9, true) | (true, 3, true) => &["鱼跃成弧"],
                (false, 9, false) => &["入水生波"],
                (true, 3, false) => &["落水余波"],
                _ => &[],
            }
        }
        ("silk_spine" | "flying_ink", n)
            if first["group"] == "scroll"
                && doc["groups"][0]["id"] == "scroll"
                && doc["groups"][0]["transform"]["translation"]
                    .get("const")
                    .is_some() =>
        {
            match (first["id"].as_str(), n) {
                (Some("silk_spine"), 1) => &["分墨成带"],
                (Some("silk_spine"), 4)
                    if l[1]["id"] == "pearl_edge"
                        && l[2]["id"] == "jade_edge"
                        && l[3]["id"] == "ink_wash" =>
                {
                    &["折锋点金"]
                }
                (Some("flying_ink"), 1) if s.get("wind").is_none() => &["提按飞白"],
                (Some("flying_ink"), 1) => &["折锋回旋"],
                _ => &[],
            }
        }
        ("breast", n)
            if first["group"] == "swallow"
                && doc["groups"][0]["id"] == "swallow"
                && doc["groups"][0]["transform"]["translation"]
                    .get("const")
                    .is_some() =>
        {
            match n {
                1 => &["舒展双翼"],
                3 => &["燕尾分岔"],
                5 if s["count"] == 15 => &["翎上描金"],
                5 | 8 => &["掠水回旋"],
                _ => &[],
            }
        }
        ("pool", 7)
            if l[4]["id"] == "tail_high"
                && l[5]["id"] == "tail_low"
                && l[4..=5].iter().all(|line| line.get("cadence").is_none())
                && l[4]["source"]["settings"]["temporal"]["mode"] == "smart" =>
        {
            &["鱼尾匀时", "鱼尾随势"]
        }
        ("pool", 7)
            if l[4]["id"] == "tail_high"
                && l[5]["id"] == "tail_low"
                && l[4..=5].iter().all(|line| {
                    line["cadence"]["mode"] == "smart"
                        && line["cadence"]["minimum"].as_u64().unwrap_or(2) < 4
                }) =>
        {
            &["四点保底", "鱼尾衡锋"]
        }
        ("pool", 7)
            if l[4]["id"] == "tail_high"
                && l[5]["id"] == "tail_low"
                && l[4..=5].iter().all(|line| {
                    line["cadence"]["mode"] == "contour" && line["cadence"].get("screen").is_none()
                }) =>
        {
            &["屏幕描尾", "鱼尾补笔"]
        }
        ("pool", 7)
            if l[4]["id"] == "tail_high"
                && l[5]["id"] == "tail_low"
                && l[4..=5].iter().all(|line| {
                    let s = &line["cadence"]["screen"];
                    line["cadence"]["mode"] == "contour"
                        && s["profile"] == "repair"
                        && s.get("continuity").is_none()
                        && s.get("max_break_px").is_none()
                }) =>
        {
            &["鱼尾连锋", "鱼尾守形"]
        }
        ("pool", 7)
            if l[4]["id"] == "tail_high"
                && l[5]["id"] == "tail_low"
                && l[4..=5].iter().all(|line| {
                    let s = &line["cadence"]["screen"];
                    line["cadence"]["mode"] == "contour"
                        && s["profile"] == "repair"
                        && s["continuity"] == "contour"
                        && s["max_break_px"] == 120.
                        && s.get("balance").is_none()
                        && s.get("segments").is_none()
                        && s.get("max_loss_px").is_none()
                }) =>
        {
            &["鱼尾匀锋", "鱼尾行笔"]
        }
        ("single_leaf", 1) if s.get("wind").is_none() => &["清风拂叶"],
        ("silk_sky", 1) if s["count"] == 30 => &["卷云头"],
        ("silk_sky", 3) => &["舒云尾"],
        ("silk_sky", 5) => &["描金"],
        ("practice", 1) if s["temporal"].is_object() => &[],
        ("practice", 1) if s["style"]["name"] == "细线" => &[
            "提按收锋",
            "折翼触水",
            "相遇",
            "齐鸣",
            "列弧",
            "分流",
            "合阵",
            "让行",
            "环绕",
            "交会",
            "行舟",
            "列阵",
            "风过",
            "逐灯",
            "花开",
            "风浪",
            "一源三色",
            "沿线悬灯",
            "风过草尖",
            "呼吸微光",
            "一触渐隐",
            "层层传递",
            "一参多用",
            "轻重缓急",
            "同源异形",
            "一触多响",
            "一式三用",
            "错落有致",
            "尾尖",
            "三触",
            "轻重",
            "同飞",
            "振翅",
            "触水",
            "借光",
            "余温",
            "点水",
            "一色多笔",
            "点染一叶",
            "逐枝入秋",
            "灯下",
            "冷暖",
            "移目",
            "锁点调锋",
            "淡墨点霜",
            "渐变收锋",
            "同起同落",
            "风过草低",
            "借风而去",
            "定根弯梢",
            "一枝三叶",
            "风过叶落",
            "徐行",
            "折返",
            "借墨有度",
            "一线不断",
            "双翼齐展",
            "断墨留白",
            "断线重连",
            "疾笔留形",
            "主次分明",
            "疏而不断",
            "急转留锋",
            "借墨还形",
            "一线疾行",
            "摆尾留锋",
            "缓急相济",
            "连点成线",
            "疏密有间",
        ],
        ("practice", 1) if s["style"]["name"] == "提按" && s["write"]["tip"] == 0 => {
            &["笔尖流光"]
        }
        ("practice", 1) if s["write"]["tip"] == 2 => &["动中留锋"],
        ("ink_drop", 11) if !s["temporal"].is_object() => &["幽兰连笔", "幽兰凝墨"],
        ("ink_drop", 1) => &["抽叶"],
        ("ink_drop", 4) => &["引茎"],
        ("ink_drop", 5) => &["兰花五瓣"],
        ("ink_drop", 10) => &["花心点金"],
        ("pool", 2)
            if l[1]["id"] == "silk"
                && l[1]["source"]["settings"]["points"]
                    .as_array()
                    .is_some_and(|p| p.len() == 43)
                && doc["vision"]["brushes"]
                    .as_array()
                    .is_some_and(|b| b.iter().any(|x| x["name"] == "眼 · 点睛")) =>
        {
            &["以笔写鲤"]
        }
        ("pool", 7)
            if l[1]["id"] == "silk"
                && l[2]["id"] == "belly"
                && l[2]["source"]["settings"]["write"]["duration"] == 0
                && l[2..].iter().all(|v| v["source"]["kind"] == "ink_stroke") =>
        {
            &["游笔成形"]
        }
        ("pool", 7)
            if l[2]["id"] == "belly"
                && l[2]["source"]["settings"]["write"]["duration"] == 32
                && !l[2]["source"]["settings"]["temporal"].is_object() =>
        {
            &["鱼尾交错", "运动补偿"]
        }
        _ => &[],
    }
}

#[test]
fn writing72_presets_never_replace_one_edited_tail() {
    let mut fish: Value =
        serde_json::from_slice(include_bytes!("../../../examples/swift_a.mcfx.json")).unwrap();
    assert!(offer(&fish).contains(&"鱼尾随势"));
    fish["emitters"][5]["cadence"] = json!({"pins":[[0.1,0.4]]});
    assert!(!offer(&fish).contains(&"鱼尾随势"));
    let mut smart: Value =
        serde_json::from_slice(include_bytes!("../../../examples/swift_c.mcfx.json")).unwrap();
    smart["emitters"][5]["cadence"]["minimum"] = json!(2);
    assert!(offer(&smart).contains(&"四点保底"));
    smart["emitters"][5]["cadence"]["minimum"] = json!(5);
    assert!(!offer(&smart).contains(&"四点保底"));
}

#[test]
fn leap74_presets_never_replace_an_edited_tail() {
    let mut fish: Value =
        serde_json::from_slice(include_bytes!("../../../examples/edge_c.mcfx.json")).unwrap();
    assert_eq!(offer(&fish), &["屏幕描尾", "鱼尾补笔"]);
    fish["emitters"][5]["cadence"]["screen"] = json!({"profile":"screen"});
    assert!(offer(&fish).is_empty());
}

fn choose_step(ui: &mut Ui, choices: &'static [&'static str]) -> Option<&'static str> {
    // The ribbon scrolls horizontally, so its layout width can grow without
    // bound. Reserve space for the camera and export tools using window width.
    let width = ui.ctx().content_rect().width();
    if choices.len() > 3 {
        ui.spacing_mut().button_padding.x = 4.;
        ui.spacing_mut().item_spacing.x = 3.;
    }
    if choices.len() > 9 && width >= 1800. {
        ui.spacing_mut().item_spacing.x = 2.;
        ui.spacing_mut().button_padding.x = 2.;
        ui.style_mut().override_font_id = Some(eframe::egui::FontId::proportional(11.5));
    }
    // Reserve the other groups (tools, properties, camera and export)
    // plus the overflow button. Four-character titles can be twice as
    // wide as older lessons, so counting buttons is not a reliable fit.
    let visible = if choices.len() <= 3 {
        choices.len()
    } else if width < 1220. {
        0
    } else {
        let font = eframe::egui::TextStyle::Button.resolve(ui.style());
        let mut space = width - 1140.;
        let gap = 2. * ui.spacing().button_padding.x + ui.spacing().item_spacing.x;
        choices
            .iter()
            .take_while(|name| {
                let text = ui.painter().layout_no_wrap(
                    (**name).into(),
                    font.clone(),
                    ui.visuals().text_color(),
                );
                space -= text.size().x.ceil() + gap;
                space >= 0.
            })
            .count()
    };
    let (inline, overflow) = choices.split_at(visible);
    let mut step = None;
    for &name in inline {
        if button(ui, name) {
            step = Some(name);
        }
    }
    if !overflow.is_empty() {
        let title = match (visible, choices.contains(&"一笔起线")) {
            (0, true) => "选择作品",
            (0, false) => "选择练习",
            (_, true) => "更多作品",
            (_, false) => "更多练习",
        };
        let menu = ui.menu_button(title, |ui| {
            // Keep the oldest exercises reachable in a 640 px window, too.
            let columns = overflow.len().div_ceil(14);
            eframe::egui::Grid::new(("pen_steps", title))
                .num_columns(columns)
                .show(ui, |ui| {
                    for row in overflow.chunks(columns) {
                        for &name in row {
                            if button(ui, name) {
                                step = Some(name);
                                ui.close();
                            }
                        }
                        ui.end_row();
                    }
                });
        });
        hit(menu.response, title);
    }
    step
}

fn guided_step(name: &str, doc: &mut Value) -> anyhow::Result<Option<(u32, usize)>> {
    for apply in [
        swarm::apply,
        skim::apply,
        swallow::apply,
        flock::apply,
        bloom::apply,
        puff::apply,
        hall::apply,
        bell::apply,
        rain::apply,
        pearl::apply,
        skiff::apply,
        ferry::apply,
        lamp::apply,
        autumn::apply,
        frost::apply,
        snow::apply,
    ] {
        if let Some(step) = apply(name, doc)? {
            return Ok(Some(step));
        }
    }
    Ok(None)
}

impl Studio {
    pub(super) fn pen_examples(&mut self, ui: &mut Ui) {
        let choices = offer(&self.doc);
        if choices.is_empty() {
            ui.small("自由修线")
                .on_hover_text("在空白造型中开始练习，或为「墨境 · 点睛」重绘笔触。");
            return;
        }
        if let Some(name) = choose_step(ui, choices) {
            let action = match guided_step(name, &mut self.doc) {
                Ok(step) => step,
                Err(e) => {
                    self.message = format!("无法继续步骤 · {e:#}");
                    return;
                }
            };
            let (tick, index) = action
                .or_else(|| reed::apply(name, &mut self.doc))
                .or_else(|| willow::apply(name, &mut self.doc))
                .or_else(|| kite::apply(name, &mut self.doc))
                .or_else(|| leap::apply(name, &mut self.doc))
                .or_else(|| edge::apply(name, &mut self.doc))
                .or_else(|| swift::apply(name, &mut self.doc))
                .or_else(|| cloud::apply(name, &mut self.doc))
                .unwrap_or_else(|| match name {
                    "一笔起线" | "提按收锋" | "笔尖流光" | "一叶起势" | "清风拂叶" => {
                        (study(name, &mut self.doc), 0)
                    }
                    "以笔写鲤" => {
                        trace_fish(&mut self.doc);
                        (141, 3)
                    }
                    "游笔成形" => {
                        animate_fish(&mut self.doc);
                        (95, 4)
                    }
                    _ => {
                        let (add, t) = orchid(name, &mut self.doc);
                        let layers = self.doc["emitters"].as_array_mut().unwrap();
                        if name == "幽兰起势" {
                            layers.clear();
                        }
                        let i = layers.len();
                        layers.extend(add);
                        (t, i)
                    }
                });
            if let Ok(Some(before)) = self.validate_edit() {
                self.remember(before);
                self.focus_node(Node::Layer(index));
                self.open_pen();
                self.jump(tick);
                let s = &self.doc["emitters"][index]["source"]["settings"];
                if self.doc["color_score"]["lighting"].is_object() {
                    self.pen.lights(&self.doc);
                } else if self.doc["color_score"].is_object() {
                    self.pen.colors();
                } else if self.doc["emitters"][index]["refine"].is_object() {
                    self.pen.looks();
                } else if s["drives"].is_array() {
                    self.pen.motions();
                } else if s["flex"].is_object() || s["bind"].is_object() {
                    self.pen.links();
                } else if self.doc["emitters"][index]["cadence"]["screen"]["balance"].is_string()
                    || (name == "鱼尾守形" && self.doc["id"] == "liu_a")
                {
                    self.pen.segments();
                } else if self.doc["emitters"][index]["cadence"]["screen"]["continuity"].is_string()
                {
                    self.pen.continuity();
                } else if self.doc["emitters"][index]["cadence"]["screen"].is_object() {
                    self.pen.screen();
                } else if self.doc["emitters"][index].get("cadence").is_some() {
                    self.pen.rhythm();
                }
                self.camera = self.mirror_camera();
                let tip = if self.doc["components"][0]["wakes"].is_array() {
                    "空格播放 · 运动 → 共享轨迹 → 组件 → 运动事件"
                } else if !skim::offer(&self.doc).is_empty() {
                    "继续点击「练习和作品」下的下一步，或在「组件」中编辑动作"
                } else if self.doc["components"][0]["formation"].is_object() {
                    "空格播放 · 运动 → 共享轨迹 → 组件 → 分合与转场"
                } else if self.doc["components"][0]["encounter"].is_object() {
                    "空格播放 · 运动 → 共享轨迹 → 组件 → 交会与避让"
                } else if matches!(name, "雁阵归途" | "独过汀洲" | "行舟" | "列阵" | "迎风轻摆")
                {
                    "空格播放 · 运动 → 共享轨迹 → 组件 → 编辑航线"
                } else if name == "风过" {
                    "运动 → 共享轨迹 → 组件，改变间距查看起演时间"
                } else if offer(&self.doc).is_empty() {
                    "空格播放 · 在右侧调整笔形与书写"
                } else {
                    "继续点击「练习和作品」下的下一步"
                };
                self.message = format!("{name} · {tip} · Ctrl+Z 撤销");
            }
        }
    }
}

#[test]
fn kite75_presets_preserve_hand_edited_tail_limits() {
    let mut doc: Value =
        serde_json::from_slice(include_bytes!("../../../examples/fish_c.mcfx.json")).unwrap();
    assert_eq!(offer(&doc), &["鱼尾连锋", "鱼尾守形"]);
    doc["emitters"][5]["cadence"]["screen"]["max_break_px"] = json!(82.);
    assert!(offer(&doc).is_empty());
}
