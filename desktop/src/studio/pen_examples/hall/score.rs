//! A ringing edge, ink-like mist and three flecks share one contact.
use super::*;

fn halo(b: Bell, lite: bool) -> Value {
    let at = b.hit + u32::from(lite);
    let (n, count) = if lite { (36, 9) } else { (25, 14) };
    let end = at + 3 * (n - 1);
    let mut wave = pearl::ripple(&b.id("wave"), at, n, count, [0.; 3], 0.44);
    wave["label"] = "回音 · 斜晕".into();
    wave["transform"]["translation"] = curve(&[
        (at, [0.; 3]),
        (at + 24, [0.44, -0.22, 0.21]),
        (end, [1.12, -0.76, 0.45]),
    ]);
    wave["transform"]["scale"] = curve(&[
        (at, [0.12, 1., 0.13]),
        (at + 24, [0.49, 1., 0.74]),
        (end, [0.88, 1., 1.34]),
    ]);
    wave["transform"]["rotation_deg"] = curve(&[(at, [51., 0., 0.]), (end, [67., -28., 13.])]);
    wave["output"]["config"]["color"] =
        curve(&[(at, SUN), (at + 24, MINT), (end, [0.13, 0.39, 0.61])]);
    wave
}
fn gilt(b: Bell, lite: bool) -> Value {
    let (dt, n, count) = if lite { (3, 12, 3) } else { (2, 9, 5) };
    let at = b.hit + dt;
    let end = at + 3 * (n - 1);
    let thread = [
        [0.02, 0.03, 0.02],
        [-0.04, 0.14, 0.18],
        [-0.08, 0.24, 0.09],
        [-0.11, 0.34, -0.08],
        [-0.10, 0.44, -0.02],
    ];
    let mut row = dots(
        &b.id("gilt"),
        "描金 · 逆锋",
        &schedule(at, n),
        &thread[..count],
        GOLD,
        0.45,
    );
    row["transform"]["translation"] = curve(&[
        (at, [0.; 3]),
        (at + 9, [-0.08, 0.44 * b.radius, 0.06]),
        (end, [-0.66 * b.radius, 1.52 * b.radius, 0.]),
    ]);
    row["output"]["config"]["scale"] = curve(&[(at, 0.39), (at + 6, 0.49), (end, 0.12)]);
    row["output"]["config"]["color"] = curve(&[(at, SUN), (end, GOLD)]);
    row
}
fn beads(b: Bell, lite: bool) -> Value {
    let at = b.hit + 1;
    let n = if lite { 6 } else { 5 };
    let end = at + 3 * (n - 1);
    let mut row = dots(
        &b.id("flecks"),
        "飞星 · 散珠",
        &schedule(at, n),
        &[[0.71, 0.13, 0.42], [0.43, 0.46, -0.16], [0.51, -0.39, 0.19]],
        SUN,
        0.46,
    );
    row["transform"]["scale"] = curve(&[(at, [0.17; 3]), (end, [1.74, 1.53, 1.56])]);
    row["output"]["config"]["scale"] = curve(&[(at, 0.45), (at + 3, 0.49), (end, 0.13)]);
    row["output"]["config"]["color"] = curve(&[(at, SUN), (end, JADE)]);
    row
}

pub(super) fn sound(d: &mut Value, lite: bool) {
    let mut events = Vec::new();
    let mut clips = Vec::new();
    let mut bindings = Vec::new();
    for &b in bells(lite) {
        let parts = if lite {
            [
                ("pulse", halo(b, lite), 1, 9, 324),
                ("climb", gilt(b, lite), 3, 3, 36),
                ("spark", beads(b, lite), 1, 3, 18),
            ]
        } else {
            [
                ("pulse", halo(b, lite), 0, 14, 350),
                ("climb", gilt(b, lite), 2, 5, 45),
                ("spark", beads(b, lite), 1, 3, 15),
            ]
        };
        let mut ids = Vec::new();
        for (part, row, dt, peak, total) in parts {
            ids.push(b.id(part));
            events.push(
                json!({"id":b.id(part),"source":b.id("swing"),"target":row["id"],"kind":"exit",
                "socket":{"layer":b.id("bead")},"center":b.lip,"radius":b.radius,
                "at":b.hit+dt,"delay":dt,"anchor":[0.,0.,0.],"cooldown":7,
                "repeat":{"max":1,"peak":peak,"total":total}}),
            );
            d["emitters"].as_array_mut().unwrap().push(row);
        }
        let id = b.id("chime");
        clips.push(json!({"id":id,"label":format!("风铃 · {}t",b.hit),"events":ids}));
        // The tail of the gust tips the ring into the depth of the hall.
        let gust = d["modulators"][0]["bindings"].as_array_mut().unwrap();
        gust.push(
            json!({"clip":id,"channel":"turn","delay":12,"position":b.lip,
              "curve":[[0.,-18.],[1.,14.]]}),
        );
        bindings.extend([
            json!({"clip":id,"channel":"light","curve":[[0.,0.54],[1.,1.16]]}),
            json!({"clip":id,"channel":"width","curve":[[0.,1.36],[1.,0.94]]}),
        ]);
    }
    d["responses"] = events.into();
    d["response_clips"] = clips.into();
    d["modulators"].as_array_mut().unwrap().push(json!({
        "id":"ring","label":"触铃余韵","clock":"local","shape":"envelope",
        "attack":6,"hold":4,"release":if lite {95}else{61},"bindings":bindings}));
    d["event_budget"] = if lite {
        json!({"peak":12,"total":378})
    } else {
        json!({"peak":28,"total":1230})
    };
}

pub(super) fn echo() -> Value {
    json!({"id":"echo","label":"浅金余音","clock":"local","shape":"envelope","attack":5,"hold":8,"release":58,
    "bindings":[
        {"clip":"chime","channel":"light","curve":[[0.,0.47],[1.,1.04]]},
        {"clip":"chime","channel":"blue","curve":[[0.,0.45],[1.,0.86]]},
        {"layer":"wave","channel":"width","curve":[[0.,1.31],[1.,0.85]]},
        {"layer":"foil","channel":"height","curve":[[0.,0.60],[1.,1.21]]}
    ]})
}

pub(super) fn chorus() -> Value {
    // Every live ring sees this downbeat together, including the older
    // ring that still hangs in the air when the next one is born.
    json!({"id":"chorus","label":"廊下共鸣","clock":"global","shape":"curve","smooth":2,
    "curve":[[0,0.],[118,0.],[124,0.62],[151,0.],[170,0.],[183,1.],[194,0.73],
             [207,0.],[216,0.],[225,0.84],[237,0.65],[269,0.]],
    "bindings":[
        {"clip":"chime","channel":"turn","curve":[[0.,-17.],[1.,24.]]},
        {"clip":"chime","channel":"blue","curve":[[0.,0.89],[1.,1.83]]},
        {"clip":"chime","channel":"light","curve":[[0.,0.95],[1.,1.34]]},
        {"layer":"wave","channel":"height","curve":[[0.,0.79],[1.,1.29]]}
    ]})
}

pub(super) fn lesson(d: &mut Value, name: &str) {
    rain::lesson(d, "一式三用");
    d["response_clips"][0]
        .as_object_mut()
        .unwrap()
        .remove("edits");
    d["emitters"][1]["output"]["config"]["scale"]["const"] = json!(0.34);
    let m = match name {
        "呼吸微光" => {
            json!({"id":"breathe","label":"呼吸","clock":"global","shape":"sine","period":45,"phase":0.20,
            "bindings":[
                {"layer":"needle","channel":"light","curve":[[0.,0.36],[1.,1.14]]},
                {"clip":"pool","channel":"light","curve":[[0.,0.55],[1.,1.19]]},
                {"layer":"water","channel":"width","curve":[[0.,0.91],[1.,1.27]]}
            ]})
        }
        "一触渐隐" => json!({"id":"fade","label":"触后渐隐","clock":"local","shape":"envelope",
        "attack":3,"hold":3,"release":18,
        "bindings":[
            {"clip":"pool","channel":"light","curve":[[0.,0.26],[1.,1.13]]},
            {"clip":"pool","channel":"blue","curve":[[0.,0.89],[1.,0.51]]},
            {"layer":"spray","channel":"height","curve":[[0.,0.53],[1.,1.36]]}
        ]}),
        _ => json!({"id":"relay","label":"接力","clock":"local","shape":"envelope",
        "attack":4,"hold":1,"release":11,"origin":[0.,0.,0.],"direction":[1.,0.,0.],"speed":0.1,
        "bindings":[
            {"layer":"water","channel":"light","position":[0.,0.,0.],"curve":[[0.,0.40],[1.,1.18]]},
            {"layer":"spray","channel":"light","position":[0.6,0.,0.],"curve":[[0.,0.37],[1.,1.24]]},
            {"layer":"spray","channel":"height","position":[0.6,0.,0.],"curve":[[0.,0.53],[1.,1.41]]}
        ]}),
    };
    d["modulators"] = json!([m]);
}
