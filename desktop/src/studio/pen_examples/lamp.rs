//! Suspended paper lantern. Reassign the autumn work's existing three
//! exposure groups. The moving pools of colour carry no new particles.
use super::{V, Value, autumn, json};
use anyhow::{Context, Result, ensure};
use mcfx::effect::stroke::palette::{GradePatch, Score, Tone};
fn names(d: &Value, ids: &[&str]) -> bool {
    d["emitters"].as_array().is_some_and(|rows| {
        rows.iter()
            .filter_map(|r| r["id"].as_str())
            .eq(ids.iter().copied())
    })
}
const FULL: &[&str] = &[
    "wood",
    "high",
    "low",
    "north",
    "north_mid",
    "south",
    "south_mid",
    "east",
    "east_mid",
];
const LITE: &[&str] = &["spray", "dawn", "dusk", "light"];
pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    let s = &d["color_score"];
    if d["groups"][0]["id"] != "maples"
        || s["assets"][0]["id"] != "bark"
        || s["lighting"].is_object()
    {
        return &[];
    }
    let lite = names(d, LITE);
    if !lite && !names(d, FULL) {
        return &[];
    }
    if s["assets"]
        .as_array()
        .is_some_and(|a| a.iter().any(|v| v["id"] == "paper"))
    {
        return &["入暮移光"];
    }
    if lite {
        return &["一盏垂灯"];
    }
    if s["assets"][0]["grade"]["tone"]["lightness"].as_f64() == Some(0.) {
        &["悬灯结穗", "整枝提亮", "随枝映光"]
    } else {
        &[]
    }
}
fn title(row: &mut Value, name: &str) {
    row["label"] = json!(name);
    row["source"]["settings"]["style"]["name"] = json!(name);
}
fn path(row: &mut Value, points: &[V]) {
    let s = &mut row["source"]["settings"];
    s["points"] = json!(points);
    s["smooth"] = json!(0.3);
    s["style"]["width"] = json!([[0, 0.], [1, 0.]]);
    s["style"]["scatter"] = json!(0.);
}
// Start at the top collar. The two halves have slightly different depth.
// All three projections retain the visual separation of the ribs.
fn shell(side: f64) -> Vec<V> {
    [
        [0., 0., 0.],
        [0.26, 0., 0.],
        [0.27, -0.105, 0.015],
        [0.46, -0.19, 0.095],
        [0.62, -0.39, 0.14],
        [0.68, -0.64, 0.15],
        [0.63, -0.91, 0.12],
        [0.48, -1.115, 0.064],
        [0.26, -1.20, 0.],
        [0.255, -1.31, 0.],
        [0., -1.31, 0.],
    ]
    .into_iter()
    .map(|[x, y, z]| [x * side, y, z * side])
    .collect()
}
fn swing(lite: bool) -> Value {
    let amount = if lite { 0.11 } else { 0.076 };
    json!({"pin":0.06,"delay":4,"length":0.18,"rebound":0.06,
        "keys":[{"tick":0,"delta":[0.,0.,0.]},{"tick":81,"delta":[-amount,0.,0.041]},
        {"tick":122,"delta":[amount,0.03,-0.045]},{"tick":160,"delta":[-amount,0.012,0.028]},
        {"tick":190,"delta":[0.61*amount,0.008,-0.036]},
        {"tick":223,"delta":[-0.38*amount,0.004,0.023]},{"tick":260,"delta":[0.,0.,0.]}]})
}
fn paper(d: &mut Value, lite: bool) -> Result<()> {
    let (rim, wick) = if lite { (1, 3) } else { (5, 6) };
    let rows = d["emitters"].as_array_mut().context("缺少枝叶")?;
    let left = shell(-1.);
    let right = shell(1.);
    if lite {
        // A bare bent twig leaves a long empty lower right quadrant.
        title(&mut rows[0], "一枝 · 悬丝");
        path(
            &mut rows[0],
            &[
                [-1.98, 3.61, -0.4],
                [-1.21, 4.07, -0.09],
                [-0.37, 4.28, 0.15],
                [0.4, 4.25, 0.2],
                [0.42, 4.04, 0.2],
                [0.42, 3.56, 0.2],
            ],
        );
        rows[0]["source"]["settings"]["flex"] = swing(true);
        for (i, p, label) in [(1, left, "左弧 · 绯纱"), (2, right, "右弧 · 绯纱")] {
            title(&mut rows[i], label);
            path(&mut rows[i], &p);
            rows[i]["source"]["settings"]["bind"] =
                json!({"parent":"spray","arc":1.,"tangent":true});
            rows[i]["refine"]["color"] = json!({"style":"paper","reverse":i==2});
        }
        path(
            &mut rows[wick],
            &[
                [0.; 3],
                [0.085, -0.67, 0.42],
                [0., -1.32, 0.],
                [-0.03, -1.59, 0.06],
                [0.045, -1.95, 0.1],
            ],
        );
    } else {
        // Raise the tip of the branch and reclaim a leaf's entire allocation.
        path(
            &mut rows[0],
            &[
                [-3.45, 2.04, -0.66],
                [-2.7, 2.19, -0.5],
                [-2.19, 2.83, -0.07],
                [-1.53, 3.08, -0.3],
                [-0.66, 3.4, 0.02],
                [0.06, 3.95, 0.35],
                [0.91, 4.14, 0.54],
                [1.8, 4., 0.3],
                [2.48, 4.26, 0.1],
            ],
        );
        path(
            &mut rows[1],
            &[
                [0.; 3],
                [-0.075, 0.24, -0.17],
                [0.1, 0.63, -0.26],
                [0.04, 0.88, -0.09],
            ],
        );
        title(&mut rows[2], "悬绳 · 琥珀结");
        path(
            &mut rows[2],
            &[
                [0.; 3],
                [0., -0.35, 0.03],
                [-0.1, -0.49, 0.05],
                [0., -0.57, 0.09],
                [0.10, -0.49, 0.05],
                [0., -0.38, 0.03],
                [0., -0.85, 0.06],
            ],
        );
        rows[2]["source"]["settings"]["bind"] =
            json!({"parent":"wood","arc":0.657,"tangent":false});
        rows[2]["source"]["settings"]["flex"] = swing(false);
        rows[2]["refine"]["color"] = json!({"style":"filament"});
        title(&mut rows[rim], "灯笼 · 绯纱");
        let outline = left
            .into_iter()
            .chain(right.into_iter().rev().skip(1))
            .collect::<Vec<_>>();
        path(&mut rows[rim], &outline);
        let s = &mut rows[rim]["source"]["settings"];
        s["bind"] = json!({"parent":"low","arc":1.,"tangent":true});
        s["protect"] = json!([0.0, 0.49, 0.51, 1.0]);
        // Close the shorter paper outline one tick earlier. Keep the same
        // release time and give its missing five samples to the hold.
        s["write"]["duration"] = json!(42);
        s["write"]["hold"] = json!(121);
        rows[rim]["refine"]["color"] = json!({"style":"paper"});
        path(
            &mut rows[wick],
            &[
                [0.; 3],
                [-0.09, -0.22, 0.39],
                [-0.15, -0.58, 0.57],
                [-0.1, -1.02, 0.48],
                [0., -1.31, 0.],
                [0.05, -1.5, 0.06],
                [-0.09, -1.89, 0.01],
                [0., -1.55, 0.05],
                [0.1, -1.88, 0.06],
            ],
        );
    }
    title(&mut rows[wick], "灯芯 · 垂穗");
    rows[wick]["refine"]["color"] = json!({"style":"filament"});
    rows[wick]["source"]["settings"]["bind"] =
        json!({"parent":if lite{"dawn"}else{"south"},"arc":0.,"tangent":false});
    let assets = d["color_score"]["assets"]
        .as_array_mut()
        .context("缺少调色层")?;
    let mut stops = vec![];
    let n = if lite { 1 } else { 2 };
    for i in 0..n {
        for (x, rgb) in [
            (0., [1., 0.81, 0.27]),
            (0.12, [1., 0.56, 0.10]),
            (0.23, [0.99, 0.17, 0.08]),
            (0.50, [1., 0.31, 0.065]),
            (0.78, [0.99, 0.12, 0.045]),
            (0.90, [1., 0.53, 0.13]),
        ] {
            stops.push(json!({"at":(f64::from(i)+x)/f64::from(n),"color":rgb}));
        }
    }
    stops.push(json!({"at":1.,"color":[1.,0.81,0.27]}));
    assets.push(json!({"id":"paper","label":"朱砂 · 灯衣","ink":{"base":{"size":0.96}},"grade":{"stops":stops}}));
    assets.push(
        json!({"id":"filament","label":"流苏 · 暖白","ink":{"base":{"size":0.86}},
        "grade":{"stops":[{"at":0.,"color":[1.,0.46,0.12]},{"at":0.3,"color":[1.,0.97,0.65]},
          {"at":0.61,"color":[1.,0.63,0.12]},{"at":1.,"color":[0.95,0.07,0.04]}]}}),
    );
    if lite {
        assets.retain(|v| matches!(v["id"].as_str(), Some("bark" | "paper" | "filament")));
    }
    let score = Score::read(d)?;
    score.write(d)
}
fn key(t: u32, c: V, r: f64, w: f64) -> Value {
    json!({"tick":t,"smooth":true,"pose":{"center":c,"radius":r,"feather":0.85,"amount":w}})
}
fn put(doc: &mut Value, value: Value) -> Result<()> {
    doc["color_score"]["lighting"] = value;
    let score = Score::read(doc)?;
    score.write(doc)
}
fn night(doc: &mut Value, lite: bool) -> Result<()> {
    let rim = if lite { "dawn" } else { "south" };
    let silk = if lite {
        vec!["dawn", "dusk", "light"]
    } else {
        vec!["low", "south", "south_mid"]
    };
    let wood = if lite {
        vec!["spray"]
    } else {
        vec!["wood", "high"]
    };
    let center = [0., -0.65, 0.16];
    let mut layers = vec![
        json!({"id":"twilight","label":"暮色 · 远枝冷边","shape":"all","layers":wood,
            "grade":{"stops":[{"at":0.,"color":[0.25,0.52,0.72]},{"at":0.48,"color":[0.69,0.53,0.49]},
                {"at":0.76,"color":[1.,0.74,0.31]},{"at":1.,"color":[0.86,0.47,0.21]}],
                "keys":[{"tick":0,"tone":{"warmth":-0.24,"lightness":0.087,"mix":0.42},"smooth":true},
                {"tick":88,"tone":{"lightness":0.013,"warmth":-0.31,"saturation":0.83,"mix":0.52},"smooth":true},
                {"tick":202,"tone":{"lightness":0.08,"warmth":-0.13,"saturation":0.94,"mix":0.45}}]}}),
        json!({"id":"wick","label":"点灯 · 随灯芯呼吸","follow":{"layer":rim,"arc":0.},
            "pose":{"center":center,"amount":0.},"grade":{"tone":{"lightness":0.126,"warmth":0.37,"saturation":1.05}},
            "keys":[key(78,center,0.32,0.),key(99,center,1.17,0.75),key(115,center,1.5,0.48),
                key(142,center,2.36,1.),key(172,center,1.71,0.47),key(212,center,1.21,0.72),key(261,center,0.49,0.)]}),
    ];
    let mut focus = vec![
        json!({"tick":0,"subjects":wood,"amount":0.,"smooth":true}),
        json!({"tick":64,"subjects":wood,"amount":0.34,"smooth":true}),
        json!({"tick":115,"subjects":silk,"amount":1.,"smooth":true}),
        json!({"tick":148,"subjects":silk,"amount":0.79,"smooth":true}),
    ];
    if !lite {
        layers.push(json!({"id":"passing","label":"映枝 · 由灯至叶","layers":["wood","low","high","north","north_mid","east","east_mid"],
            "pose":{"amount":0.},"grade":{"tone":{"warmth":0.56,"lightness":0.17,"saturation":1.14}},
            "keys":[key(109,[0.25,2.49,0.36],1.,0.),key(132,[0.26,3.6,0.25],1.48,0.75),
                key(152,[-1.94,4.5,-0.11],1.9,1.),key(173,[0.58,4.08,0.31],1.6,0.74),
                key(192,[2.67,4.54,0.24],1.87,0.9),key(210,[2.4,4.25,0.24],0.53,0.)]}));
        layers.push(json!({"id":"ember","label":"余温 · 随落叶","follow":{"layer":"east","arc":0.4824},
            "layers":["east","east_mid"],"pose":{"amount":0.},"mask":[[0.,0.15],[0.5,1.],[1.,0.15]],
            "grade":{"tone":{"lightness":0.122,"warmth":0.49}},
            "keys":[key(182,[0.,0.,0.],0.65,0.),key(209,[0.,0.,0.],1.42,1.),key(261,[0.,0.,0.],0.48,0.)]}));
        for (t, ids, w) in [
            (155, ["north", "north_mid"], 0.52),
            (190, ["east", "east_mid"], 0.75),
            (229, ["east", "east_mid"], 1.),
        ] {
            focus.push(json!({"tick":t,"subjects":ids,"amount":w,"smooth":true}));
        }
    } else {
        focus.push(json!({"tick":189,"subjects":silk,"amount":0.89,"smooth":true}));
    }
    focus.push(json!({"tick":if lite{238}else{268},"subjects":silk,"amount":0.,"smooth":true}));
    put(
        doc,
        json!({"layers":layers,"attention":{"enabled":true,
        "subject":{"lightness":0.06,"warmth":0.18},"background":{"lightness":-0.058,"warmth":-0.16,"saturation":0.81},
        "keys":focus}}),
    )
}
fn local(doc: &mut Value) -> Result<()> {
    put(
        doc,
        json!({"layers":[{"id":"pool","label":"枝上光 · 局部","layers":["wood","high","low"],
        "pose":{"amount":0.},"follow":{"layer":"wood","arc":0.58},
        "mask":[[0.,0.13],[0.26,0.55],[0.7,1.],[1.,0.27]],
        "grade":{"tone":{"lightness":0.1264711569233811,"mix":0.74}},
        "keys":[key(53,[-2.,-0.5,0.],1.73,0.),key(95,[-1.79,0.2,0.],2.34,1.),
        key(134,[-0.91,0.57,0.],1.65,0.78),key(167,[0.,-0.25,0.2],2.62,1.),
        key(195,[1.79,0.15,0.08],2.27,0.96),key(232,[2.34,0.12,0.],1.6,0.55),key(251,[2.4,0.12,0.],0.8,0.)]}]}),
    )
}

fn exercise(d: &mut Value, step: &str) -> Result<()> {
    autumn::lesson(d, "一色多笔");
    let next = &mut d["emitters"][1];
    match step {
        "灯下" => {
            title(next, "相邻的第二笔");
            put(
                d,
                json!({"layers":[{"id":"moving","label":"提灯横过双线",
                "grade":{"tone":{"lightness":0.23,"warmth":0.48}},
                "keys":[key(0,[-1.97,2.29,0.],0.7,0.08),key(57,[-1.,3.,0.],1.05,1.),
                key(133,[0.44,3.72,0.27],1.21,1.),key(213,[1.65,3.42,-0.17],0.82,0.)]}]}),
            )
        }
        "冷暖" => {
            title(next, "下弦 · 暖金");
            next["source"]["settings"]["points"] =
                json!([[-1.58, 2.24, 0], [0., 2.15, 0.38], [1.58, 3.33, -0.26]]);
            put(
                d,
                json!({"layers":[{"id":"cool","label":"迎风 · 冷缘","shape":"all","layers":["start"],
                    "mask":[[0,0.],[0.31,1.],[0.67,1.],[1.,0.07]],"grade":{"stops":[{"at":0,"color":[0.15,0.37,0.85]},{"at":1,"color":[0.38,0.91,1.]}]}},
                {"id":"warm","label":"背风 · 暖缘","shape":"path","layers":["end"],
                    "route":[[-1.58,-0.76,0.],[0.,-0.85,0.38],[1.58,0.33,-0.26]],"pose":{"radius":0.7},
                    "mask":[[0.,0.12],[0.58,1.],[1.,0.]],"grade":{"tone":{"warmth":0.78,"saturation":1.6}}}]}),
            )
        }
        _ => {
            title(next, "第二弧 · 接替");
            next["source"]["settings"]["points"] = json!([
                [-1.85, 3.54, 0.19],
                [-0.25, 2.16, 0.31],
                [1.75, 2.96, -0.18]
            ]);
            put(
                d,
                json!({"attention":{"enabled":true,"subject":{"lightness":0.14,"warmth":0.38},
                "background":{"lightness":-0.21,"warmth":-0.62,"saturation":0.33},
                "keys":[{"tick":0,"amount":1.,"subjects":["start"],"smooth":true},
                    {"tick":68,"amount":1.,"subjects":["start"],"smooth":true},
                    {"tick":137,"amount":1.,"subjects":["end"],"smooth":true},
                    {"tick":182,"amount":1.,"subjects":["end"],"smooth":true},
                    {"tick":218,"amount":0.,"subjects":["end"]}]}}),
            )
        }
    }
}
pub(super) fn apply(step: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    let lite = names(d, LITE);
    let at = match step {
        "悬灯结穗" | "一盏垂灯" => {
            ensure!(offer(d).contains(&step), "请先完成循枝染秋");
            paper(d, lite)?;
            (119, if lite { 1 } else { 5 })
        }
        "入暮移光" => {
            ensure!(offer(d).contains(&step), "请先悬灯");
            night(d, lite)?;
            (142, if lite { 1 } else { 5 })
        }
        "整枝提亮" => {
            ensure!(offer(d).contains(&step), "需要原色枝干");
            *d = GradePatch::balanced(
                d,
                Some("bark"),
                Tone {
                    lightness: 0.1264711569233811,
                    ..Default::default()
                },
            )?;
            (167, 0)
        }
        "随枝映光" => {
            ensure!(offer(d).contains(&step), "需要原色枝干");
            local(d)?;
            (167, 0)
        }
        "灯下" | "冷暖" | "移目" => {
            exercise(d, step)?;
            (if step == "灯下" { 85 } else { 132 }, 1)
        }
        _ => return Ok(None),
    };
    Ok(Some(at))
}
