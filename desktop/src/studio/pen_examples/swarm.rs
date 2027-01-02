//! One drawing, five clocks. Hand-authored turns and the flock score can be
//! adjusted separately without moving a single emission to another tick.
use super::skiff::{curve, dots, schedule};
use super::{V, Value, json, swallow};
use anyhow::{Result, ensure};

const SKY: V = [0., 3.15, 0.];
const FLOCK: [&str; 5] = ["dusk", "jade", "swift", "peach", "gold"];

pub(super) fn draw(d: &mut Value, brief: bool) {
    swallow::wings(d, true);
    swallow::tail(d, true);
    if !brief {
        let layers = d["emitters"].as_array_mut().unwrap();
        let mut throat = layers.pop().unwrap();
        layers.pop();
        let sched = schedule(5, 87);
        for (i, l) in layers.iter_mut().enumerate() {
            l["cadence"]["alive_limit"] = 488.into();
            l["schedule"] = schedule(3 + i as u32, 88 - i as u32);
            l["source"]["settings"]["write"]["hold"] = if i == 0 { 224 } else { 221 }.into();
        }
        for (id, label, q) in [("fork_l", "剪尾 · 左", -1.), ("fork_r", "剪尾 · 右", 1.)] {
            layers.push(dots(
                id,
                label,
                &sched,
                &[
                    [0.07 * q, 0., -0.28],
                    [0.19 * q, 0.045, -0.62],
                    [0.41 * q, 0.16, -1.06],
                ],
                [0.39, 0.81, 1.],
                0.5,
            ));
        }
        layers.push(dots(
            "spine",
            "雪腹",
            &sched,
            &[[0., -0.03, -0.03]],
            [1., 0.98, 0.88],
            0.5,
        ));
        throat["schedule"] = sched;
        layers.push(throat);
        for (i, l) in layers.iter_mut().enumerate() {
            let s = [0.51, 0.51, 0.46, 0.46, 0.57, 0.56][i];
            l["transform"]["translation"] = json!({"const":SKY});
            l["output"]["config"]["scale"] = curve(&[
                (3, 0.12),
                (29, s),
                (110, s * 0.9),
                (186, s),
                (233, s * 0.83),
                (264, 0.11),
            ]);
        }
    }
    swallow::beat(d, brief);
    d["components"][0]["label"] = json!(if brief {
        "分飞 · 双翼"
    } else {
        "燕阵 · 五翼"
    });
}

pub(super) fn flight(d: &mut Value, brief: bool) {
    let c = &mut d["components"][0];
    if brief {
        c["motion"] = json!({"keys":[
            {"tick":0,"offset":[-1.6,0.,0.],"rotation":[-19.,7.,-5.]},
            {"tick":60,"offset":[-1.6,0.,0.],"rotation":[-21.,-9.,-2.]},
            {"tick":108,"offset":[-1.6,0.,0.],"rotation":[8.,-91.,-29.]},
            {"tick":174,"offset":[-1.6,0.,0.],"rotation":[21.,-168.,-5.]}
        ]});
        c["instances"] = json!([{"id":"peach","tint":[2.58,0.82,0.48],"timing":{"start":3},
            "motion":{"keys":[
              {"tick":0,"offset":[3.2,0.,0.],"rotation":[0.,-14.,10.]},
              {"tick":60,"offset":[3.2,0.,0.],"rotation":[0.,18.,4.]},
              {"tick":108,"offset":[3.2,0.,0.],"rotation":[0.,182.,58.]},
              {"tick":174,"offset":[3.2,0.,0.],"rotation":[0.,336.,10.]}
        ]}}]);
        return;
    }
    c["motion"] = json!({"keys":[
        {"tick":0,"rotation":[-15.,5.,-9.],"scale":0.74},
        {"tick":66,"rotation":[-25.,0.,2.],"scale":0.81},
        {"tick":105,"rotation":[-15.,24.,12.],"scale":0.85},
        {"tick":153,"rotation":[11.,111.,24.],"scale":0.8},
        {"tick":192,"rotation":[24.,193.,8.],"scale":0.79},
        {"tick":249,"rotation":[19.,174.,-6.],"scale":0.73},
        {"tick":300,"rotation":[16.,161.,-2.],"scale":0.56}
    ]});
    let mut copies = vec![];
    for (n, tint, delay, from) in [
        (0, [0.76, 0.93, 1.47], 21, 4),
        (1, [0.68, 1.28, 0.87], 9, 0),
        (3, [2.53, 0.84, 0.63], 15, 0),
        (4, [2.45, 1.08, 0.36], 30, 6),
    ] {
        let left = n < 2;
        let x = (n as f64 - 2.) * 2.85;
        let bank = if left { -1. } else { 1. };
        let keys=[
            (0,-bank*11.,bank*13.),
            (66,bank*10.,bank*4.),
            (105,if left {-73.}else{22.},if left {-34.}else{9.}),
            (153,if left {-243.}else{19.},if left {-47.}else{5.}),
            (192,if left {-358.}else{8.},-bank*8.),
            (249,if left {-366.}else{6.},bank*5.)
        ].map(|(t,yaw,roll)|json!({"tick":t,"offset":[x,0.,0.],"rotation":[0.,yaw,roll],"scale":0.9}));
        copies.push(json!({"id":FLOCK[n],"tint":tint,"timing":{"from":from,"start":delay+from},"motion":{"keys":keys}}));
    }
    c["instances"] = copies.into();
}

fn score(d: &mut Value, brief: bool) {
    let c = &mut d["components"][0];
    if brief {
        let mut parts = vec![
            json!({"id":"pair","members":["swift","peach"],"matching":"fixed","start":0,"end":60,"keys":[
                {"tick":0,"form":"line","offset":[0.,4.4,-4.],"spacing":5.6},
                {"tick":60,"form":"line","offset":[0.,2.65,0.24],"spacing":3.24}
            ]}),
        ];
        for (name, s) in [("swift", -1.), ("peach", 1.)] {
            parts.push(json!({"id":format!("leave_{name}"),"members":[name],"matching":"fixed","start":61,"end":319,"keys":[
                {"tick":0,"form":"custom","points":[[s*1.62,2.65,0.24]]},
                {"tick":29,"form":"custom","points":[[s*2.1,2.88+s*0.57,0.67]]},
                {"tick":59,"form":"custom","points":[[s*3.69,3.44+s*0.92,0.09]]},
                {"tick":92,"form":"custom","points":[[s*4.16,4.11+s*0.63,-1.87]]},
                {"tick":113,"form":"custom","points":[[s*3.96,4.68+s*0.39,-3.1]]}
            ]}));
        }
        c["formation"] = json!({"clips":parts});
        return;
    }
    // Adjacent clips share exact shoulder coordinates. Place the two
    // near-side birds below their wingmates so the outlines stay legible.
    let a = [
        [-4.16, 3.54, -1.16],
        [-2.14, 2.59, 0.03],
        [0., 3.75, 0.68],
        [2.08, 2.55, 0.06],
        [4.15, 3.56, -1.18],
    ];
    let b = [
        [-4.26, 2.7, -0.21],
        [-2.15, 3.74, -1.55],
        [0., 4.6, -2.34],
        [2.14, 3.72, -1.55],
        [4.27, 2.67, -0.2],
    ];
    #[allow(
        clippy::approx_constant,
        reason = "3.14 is a measured height in blocks"
    )]
    let approach = json!({"id":"inlet","members":FLOCK,"start":0,"end":72,"matching":"fixed","keys":[
        {"tick":0,"form":"guide","points":[[-4.9,4.82,-4.6],[-0.31,3.87,-3.24],[4.14,2.52,-4.02]]},
        {"tick":48,"form":"guide","points":[[-4.68,3.23,-2.34],[0.,4.56,-0.96],[4.45,3.14,-1.91]]},
        {"tick":72,"form":"custom","points":a}
    ]});
    let west = json!({"id":"west","members":&FLOCK[..2],"start":73,"end":191,"matching":"fixed","keys":[
        {"tick":0,"form":"custom","points":&a[..2]},
        {"tick":32,"form":"custom","points":[[-4.4,4.55,-0.87],[-2.51,2.47,0.63]]},
        {"tick":59,"form":"custom","points":[[-4.51,4.02,-0.14],[-2.69,1.92,0.42]]},
        {"tick":80,"form":"custom","points":[[-4.72,2.99,-0.72],[-2.43,2.42,-0.98]]},
        {"tick":118,"form":"custom","points":&b[..2]}
    ]});
    let east = json!({"id":"east","members":&FLOCK[2..],"start":73,"end":191,"matching":"fixed","keys":[
        {"tick":0,"form":"custom","points":&a[2..]},
        {"tick":32,"form":"custom","points":[[0.76,4.59,0.25],[2.34,2.32,0.58],[4.55,3.92,-0.67]]},
        {"tick":59,"form":"custom","points":[[1.52,4.93,-0.86],[2.38,2.02,0.21],[4.72,3.38,0.03]]},
        {"tick":80,"form":"custom","points":[[1.32,4.78,-1.9],[2.25,2.69,-0.88],[4.43,2.25,-0.44]]},
        {"tick":118,"form":"custom","points":&b[2..]}
    ]});
    let exit = json!({"id":"horizon","members":FLOCK,"start":192,"end":319,"matching":"fixed","keys":[
        {"tick":0,"form":"custom","points":b},
        {"tick":36,"form":"guide","points":[[-4.2,2.55,-1.27],[-0.38,4.78,-3.52],[3.85,2.3,-1.07]]},
        {"tick":57,"form":"guide","points":[[-3.6,3.2,-2.26],[0.14,4.8,-4.14],[3.91,3.25,-2.44]]},
        {"tick":108,"form":"guide","points":[[-1.96,4.49,-4.03],[1.32,5.32,-5.72],[4.35,4.35,-4.38]]}
    ]});
    c["formation"] = json!({"clips":[approach,west,east,exit]});
}

pub(super) fn exercise(d: &mut Value, name: &str) {
    d["timeline"]["duration_ticks"] = 320.into();
    let path = [[-0.38, -0.2, 0.], [0., 0.18, 0.15], [0.38, -0.2, 0.]];
    let l = swallow::stroke(
        "chevron",
        "折翼",
        &path,
        3,
        [3, 79],
        [[0.21, 0.48, 0.92], [1., 0.92, 0.77], [0.23, 0.88, 1.]],
        54,
    );
    d["emitters"] = json!([l]);
    let all = ["blue", "green", "rose", "red"];
    let side = json!({"id":"left","members":&all[..2],"start":0,"end":126,"matching":"fixed","keys":[
        {"tick":0,"form":"line","spacing":1.6,"offset":[-1.6,3.15,0.]},
        {"tick":120,"form":"line","spacing":1.6,"offset":[-3.,4.38,-0.66]}
    ]});
    let other = json!({"id":"right","members":&all[2..],"start":0,"end":126,"matching":"fixed","keys":[
        {"tick":0,"form":"line","spacing":1.6,"offset":[1.6,3.15,0.]},
        {"tick":120,"form":"line","spacing":1.6,"offset":[3.,1.92,0.66]}
    ]});
    let mut clips = match name {
        "列弧" => vec![
            json!({"id":"arc","members":all,"start":0,"end":319,"matching":"fixed","keys":[
                 {"tick":0,"form":"line","spacing":1.6,"offset":SKY},
                 {"tick":120,"form":"guide","points":[[-3.8,2.1,-1.],[0.,4.85,0.6],[3.8,2.1,-1.]]},
                 {"tick":234,"form":"guide","points":[[-3.8,4.2,0.3],[0.,1.65,-0.8],[3.8,4.2,0.3]]}
            ]}),
        ],
        _ => vec![side, other],
    };
    if name == "合阵" {
        clips.push(json!({"id":"join","members":all,"start":127,"end":319,"matching":"fixed","keys":[
            {"tick":0,"form":"custom","points":[[-3.8,4.38,-0.66],[-2.2,4.38,-0.66],[2.2,1.92,0.66],[3.8,1.92,0.66]]},
            {"tick":65,"form":"line","spacing":1.65,"offset":SKY},
            {"tick":107,"form":"vee","offset":[0.,3.75,1.1],"spacing":1.6}
        ]}));
    } else if name == "分流" {
        for x in &mut clips {
            x["end"] = 319.into();
        }
    }
    d["components"] = json!([{"id":"blue","label":name,"pivot":SKY,"layers":["chevron"],"instances":[
       {"id":"green","tint":[0.5,1.23,0.72]},
       {"id":"rose","tint":[2.68,0.72,0.71]},
       {"id":"red","tint":[3.11,0.69,0.23]}
    ],"formation":{"clips":clips}}]);
}

fn pair(d: &mut Value, together: bool) {
    let mut clips = vec![];
    for (id, q) in [("swift", -1.), ("wingmate", 1.)] {
        clips.push(json!({"id":format!("fork_{id}"),"members":[id],"start":0,"end":222,"matching":"fixed","keys":[
            {"tick":0,"form":"offset"},
            {"tick":48,"form":"offset","offset":[q*0.66,q*0.41,0.]},
            {"tick":90,"form":"offset"},
            {"tick":150,"form":"offset"},
            {"tick":195,"form":"offset","offset":[-q*1.08,-q*0.38,q*0.27]},
            {"tick":222,"form":"offset"}
        ]}));
    }
    if together {
        for part in &mut clips {
            part["end"] = 153.into();
            part["keys"].as_array_mut().unwrap().truncate(4);
        }
        clips.push(json!({"id":"return","members":["swift","wingmate"],"start":154,"end":319,"matching":"fixed","keys":[
            {"tick":0,"form":"offset"},
            {"tick":41,"form":"custom","points":[[1.34,4.44,-1.31],[-1.52,2.39,0.36]]},
            {"tick":68,"form":"offset"},
            {"tick":98,"form":"offset","offset":[0.62,0.54,-0.37]},
            {"tick":144,"form":"offset"}
        ]}));
    }
    d["components"][0]["formation"] = json!({"clips":clips});
}

// UI steps

// Never overwrite an existing score, a hand-added member or a manual clock.
pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    let c = &d["components"][0];
    if c["id"] != "swift"
        || c.get("formation").is_some()
        || !d["components"].as_array().is_some_and(|v| v.len() == 1)
    {
        return &[];
    }
    let Some(copies) = c["instances"].as_array() else {
        return &[];
    };
    if c["label"] == "剪尾燕"
        && c["encounter"].is_object()
        && copies.len() == 1
        && copies[0]["id"] == "wingmate"
        && d["emitters"][0]["source"]["settings"]["count"] == 14
    {
        return &["双燕分路", "双燕相随"];
    }
    let brief = match c["label"].as_str() {
        Some("燕阵 · 五翼") => false,
        Some("分飞 · 双翼") => true,
        _ => return &[],
    };
    if c.get("encounter").is_some() {
        return &[];
    }
    if copies.is_empty() && c.get("motion").is_none() {
        return if brief {
            &["两翼并飞"]
        } else {
            &["五燕错拍"]
        };
    }
    if c["motion"].is_object() {
        let names: &[&str] = if brief {
            &["peach"]
        } else {
            &["dusk", "jade", "peach", "gold"]
        };
        if copies
            .iter()
            .map(|v| v["id"].as_str().unwrap_or(""))
            .eq(names.iter().copied())
        {
            return if brief {
                &["左右分飞"]
            } else {
                &["双路合阵"]
            };
        }
    }
    &[]
}

pub(super) fn apply(name: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    let tick = match name {
        "燕阵剪翼" | "分飞剪翼" => {
            ensure!(
                d["emitters"][0]["id"] == "empty_canvas"
                    && d["emitters"].as_array().is_some_and(|v| v.len() == 1)
                    && d.get("components").is_none(),
                "请从空白造型开始"
            );
            draw(d, name == "分飞剪翼");
            60
        }
        "列弧" | "分流" | "合阵" => {
            let mut blank = json!({});
            super::study("一笔起线", &mut blank);
            ensure!(
                d["emitters"] == blank["emitters"] && d.get("components").is_none(),
                "请从空白造型点「一笔起线」"
            );
            exercise(d, name);
            if name == "合阵" { 192 } else { 120 }
        }
        "五燕错拍" | "两翼并飞" | "左右分飞" | "双路合阵" | "双燕分路" | "双燕相随" =>
        {
            ensure!(
                offer(d).contains(&name),
                "请先完成前一步，已有手工编排会保留"
            );
            match name {
                "五燕错拍" | "两翼并飞" => {
                    flight(d, name == "两翼并飞");
                    60
                }
                "左右分飞" | "双路合阵" => {
                    let brief = name == "左右分飞";
                    score(d, brief);
                    if brief { 153 } else { 105 }
                }
                _ => {
                    pair(d, name == "双燕相随");
                    195
                }
            }
        }
        _ => return Ok(None),
    };
    Ok(Some((tick, 0)))
}

#[test]
fn wing92_does_not_replace_a_manual_score_or_a_copy() -> Result<()> {
    let mut doc = json!({"emitters":[{"id":"empty_canvas"}]});
    apply("燕阵剪翼", &mut doc)?;
    doc["components"][0]["instances"] = json!([{"id":"mine"}]);
    let manual = doc.clone();
    assert!(apply("五燕错拍", &mut doc).is_err());
    assert_eq!(manual, doc);
    doc["components"][0]["instances"] = json!([]);
    apply("五燕错拍", &mut doc)?;
    apply("双路合阵", &mut doc)?;
    doc["components"][0]["formation"]["clips"][0]["keys"][0]["offset"] = json!([1., 1., 1.]);
    let revised = doc.clone();
    assert!(offer(&doc).is_empty());
    assert!(apply("双路合阵", &mut doc).is_err());
    assert_eq!(revised, doc);
    Ok(())
}
