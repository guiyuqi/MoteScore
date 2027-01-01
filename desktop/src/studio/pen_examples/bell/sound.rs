//! Keep the three sound colours in successive phases of the original 3 t grid.
//! Stretching one layer at a time preserves the other layers' landing times.
use super::*;

fn glow(start: u32, n: u32, count: usize) -> Value {
    // Local +X points out of the bell; the left-hand strike is mirrored
    // by the incoming velocity. The gilding follows the lip back to the crown.
    let arc = &[
        [0.07, 0., 0.05],
        [0., 0.11, 0.22],
        [-0.12, 0.22, 0.31],
        [-0.19, 0.37, 0.21],
        [-0.26, 0.53, 0.16],
    ][..count];
    let mut row = dots("foil", "描金 · 回锋", &schedule(start, n), arc, SUN, 0.52);
    let end = start + 3 * (n - 1);
    row["transform"]["translation"] = curve(&[
        (start, [0.; 3]),
        (start + 6, [-0.12, 0.25, 0.09]),
        (end, [-0.43, 1.11, 0.04]),
    ]);
    row["output"]["config"]["scale"] = curve(&[(start, 0.51), (start + 6, 0.55), (end, 0.15)]);
    row["output"]["config"]["color"] = curve(&[(start, GOLD), (start + 6, SUN), (end, GILT)]);
    row
}
fn sparks(start: u32, n: u32) -> Value {
    let mut row = dots(
        "sparks",
        "金屑 · 三点",
        &schedule(start, n),
        &[[0.62, 0.22, 0.16], [0.49, 0.53, -0.19], [0.34, -0.26, 0.33]],
        SUN,
        0.47,
    );
    let end = start + 3 * (n - 1);
    row["transform"]["scale"] = curve(&[(start, [0.19; 3]), (end, [1.47, 1.42, 1.27])]);
    row["output"]["config"]["scale"] = curve(&[(start, 0.52), (start + 3, 0.45), (end, 0.14)]);
    row["output"]["config"]["color"] = curve(&[(start, SUN), (end, GOLD)]);
    row
}

pub(super) fn strike(d: &mut Value, lite: bool) {
    let t = if lite { 183 } else { 123 };
    let delay = if lite { 1 } else { 0 };
    let at = t + delay;
    let n = if lite { 36 } else { 25 };
    let count = if lite { 9 } else { 14 };
    let mut wave = pearl::ripple("wave", at, n, count, [0.; 3], 0.49);
    wave["label"] = "声纹 · 迢递".into();
    let end = at + 3 * (n - 1);
    wave["transform"]["translation"] = curve(&[
        (at, [0.; 3]),
        (at + 24, [0.95, 0.07, 0.04]),
        (end, [2.21, 0.22, 0.25]),
    ]);
    wave["transform"]["scale"] = curve(&[
        (at, [0.1, 1., 0.16]),
        (at + 24, [0.38, 1., 0.82]),
        (end, [0.71, 1., 1.46]),
    ]);
    wave["transform"]["rotation_deg"] = curve(&[(at, [51., 0., 0.]), (end, [66., -27., 6.])]);
    wave["output"]["config"]["color"] =
        curve(&[(at, SUN), (at + 24, SKY), (end, [0.09, 0.31, 0.6])]);
    let mut rules = vec![];
    let rows = if lite {
        [
            ("pulse", wave, delay, 9, 324),
            ("rimflash", glow(t + 3, 12, 3), 3, 3, 36),
            ("gleam", sparks(t + 1, 6), 1, 3, 18),
        ]
    } else {
        [
            ("pulse", wave, delay, 28, 1050),
            ("rimflash", glow(t + 2, 9, 5), 2, 5, 135),
            ("gleam", sparks(t + 1, 5), 1, 3, 45),
        ]
    };
    for (id, row, dt, peak, total) in rows {
        rules.push(
            json!({"id":id,"source":"flight","target":row["id"],"kind":"exit",
            "socket":{"layer":"tongue"},"center":[0.,LIP,0.],"radius":REACH,
            "at":t+dt,"delay":dt,"anchor":[0.,0.,0.],"cooldown":7,
            "repeat":{"heading":true,"max":3,"peak":peak,"total":total}}),
        );
        d["emitters"].as_array_mut().unwrap().push(row);
    }
    d["responses"] = rules.into();
    let mut params = vec![json!({
        "id":"impact","handle":true,"label":"击钟力度","source":"horizontal","value":1.,"min":0.,"max":2.,
        "curve":[[0.,0.3],[0.055,0.55],[0.071,0.9],[0.111,1.48],[0.2,1.8]],
        "bindings":[
            {"event":"pulse","channel":"scale","curve":[[0.,0.65],[2.,1.26]]},
            {"event":"rimflash","channel":"light","curve":[[0.,0.64],[2.,1.18]]},
            {"event":"gleam","channel":"height","curve":[[0.,0.57],[2.,1.65]]}
        ]
    })];
    if !lite {
        params.push(order("gleam"));
    }
    d["response_clips"] = json!([{"id":"chime","label":"回声","events":["pulse","rimflash","gleam"],"params":params}]);
    d["event_budget"] = if lite {
        json!({"peak":12,"total":378})
    } else {
        json!({"peak":28,"total":1230})
    };
}
fn order(event: &str) -> Value {
    json!({"id":"tempo","label":"重拍延音","source":"order","value":1.,"min":0.,"max":2.,
        "curve":[[1,0.],[2,2.],[3,0.]],
        "bindings":[{"event":event,"channel":"duration","curve":[[0.,1.],[2.,2.]]}]})
}
pub(super) fn rain_force() -> Value {
    // The vertical components are approximately .0805, .1245 and .0959.
    json!([{"id":"rainfall","handle":true,"label":"雨势","source":"vertical","value":1.,"min":0.,"max":2.,
        "curve":[[0.,0.24],[0.08,0.64],[0.096,0.94],[0.125,1.48],[0.18,1.74]],
        "bindings":[
            {"event":"splash","channel":"scale","curve":[[0.,0.67],[2.,1.35]]},
            {"event":"foam","channel":"height","curve":[[0.,0.54],[2.,1.61]]},
            {"event":"glint","channel":"grain","curve":[[0.,0.58],[2.,1.41]]},
            {"event":"glint","channel":"blue","curve":[[0.,1.],[2.,0.45]]}
        ]
    }])
}
pub(super) fn rain_time() -> Value {
    let mut beat = order("glint");
    // Light impacts sustain the spray, the middle impact sustains the glint.
    beat["bindings"].as_array_mut().unwrap().push(json!({
        "event":"foam","channel":"duration","curve":[[0.,2.],[2.,1.]]
    }));
    beat
}
pub(super) fn exercise(name: &str) -> Value {
    match name {
        "一参多用" => {
            json!([{"id":"impact","handle":true,"label":"力度","source":"manual","value":1.27,
            "min":0.,"max":2.,"curve":[[0.,0.],[2.,2.]],
            "bindings":[
                {"event":"splash","channel":"scale","curve":[[0.,0.45],[2.,1.7]]},
                {"event":"foam","channel":"height","curve":[[0.,0.3],[2.,1.92]]}
            ]}])
        }
        "轻重缓急" => {
            let mut beat = order("foam");
            beat["bindings"].as_array_mut().unwrap().extend([
                json!({"event":"splash","channel":"scale","curve":[[0.,0.8],[2.,1.3]]}),
                json!({"event":"foam","channel":"light","curve":[[0.,0.77],[2.,1.06]]}),
            ]);
            json!([beat])
        }
        _ => {
            json!([{"id":"temper","handle":true,"label":"开合","source":"order","value":1.,"min":0.,"max":2.,
            "curve":[[1.,0.12],[2.,1.91],[3.,0.94]],
            "bindings":[
                {"event":"splash","channel":"width","curve":[[0.,0.52],[2.,1.65]]},
                {"event":"foam","channel":"height","curve":[[0.,1.6],[2.,0.56]]},
                {"channel":"turn","curve":[[0.,-45.],[2.,41.]]},
                {"channel":"blue","curve":[[0.,1.],[2.,0.51]]},
                {"channel":"red","curve":[[0.,0.52],[2.,1.]]}
            ]}])
        }
    }
}
