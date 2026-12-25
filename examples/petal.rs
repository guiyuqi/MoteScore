//! Rebuild both editable studies with cargo run --locked --example petal.
use anyhow::Result;
use mcfx::effect::{
    Effect, LayerMap,
    morph::{Easing, Form, Key, Layout, Net, Settings},
};
use serde_json::{Value, json};
use std::array::from_fn;

const END: u32 = 152;
fn flower(lite: bool) -> Value {
    let mut layers = vec![];
    let tilt = LayerMap::rotation([51., 0., 0.]);
    for i in 0..13u32 {
        let inner = i >= 7;
        let pollen = i == 12;
        let step = if inner { i - 7 } else { i };
        let angle = if inner {
            36. + 72. * f64::from(step)
        } else {
            9. + 360. * f64::from(step) / 7.
        };
        let yaw = LayerMap::rotation([0., angle, 0.]);
        let open = if pollen {
            62
        } else if inner {
            52 + step * 4
        } else {
            32 + step * 4
        };
        let release = if pollen { 110 } else { 98 + ((i * 5) % 12) };
        let shape = |form: Form, stretch: f64| -> Net {
            let net = form.net();
            from_fn(|k| {
                let [mut x, mut y, mut z] = net[k];
                if pollen {
                    let u = (k % 4) as f64 / 1.5 - 1.;
                    let v = (k / 4) as f64 / 1.5 - 1.;
                    x = u * 0.44;
                    z = v * 0.44;
                    y = 0.86 - 0.36 * (u * u + v * v);
                } else if inner {
                    x *= 0.68;
                    y = 0.11 + 0.6 * y + 0.17 * z;
                    z *= 0.66;
                } else {
                    x *= 0.80;
                    z *= 1.12;
                    y *= 0.73;
                }
                let [x, y, z] = tilt.vector(yaw.vector([x * stretch, y * stretch, z * stretch]));
                [x, y + 3.32, z]
            })
        };
        let bud = shape(Form::Bud, 1.);
        let surface = shape(Form::Petal, 1.);
        let mut start = Key::new(0, shape(Form::Bud, 0.32));
        start.spread = [4.25, 2.39, 3.2];
        let mut lift = Key::new(release + 12, surface);
        lift.wind = [0.45, 0.38, -0.08];
        lift.spread = [0.36, 0.47, 0.28];
        lift.easing = Easing::EaseIn;
        let mut drift = Key::new(146, shape(Form::Petal, 0.72));
        drift.wind = [5.1, 2.3, -1.35];
        drift.spread = [2.4, 1.85, 1.85];
        let mut hold = Key::new(release, surface);
        hold.easing = Easing::EaseIn;
        let keys = vec![
            start,
            Key::new(28, bud),
            Key::new(open, bud),
            Key::new(open + 23, surface),
            hold,
            lift,
            drift,
        ];
        let (base, tip, name, count) = if pollen {
            (
                [1., 0.5, 0.04],
                [1., 0.96, 0.45],
                "金蕊",
                if lite { 11 } else { 20 },
            )
        } else if inner {
            (
                [1., 0.28, 0.13],
                [1., 0.93, 0.72],
                "内瓣",
                if lite { 13 } else { 23 },
            )
        } else {
            (
                [0.65, 0.07, 0.46],
                [1., 0.73, 0.86],
                "外瓣",
                if lite { 21 } else { 40 },
            )
        };
        let settings = Settings {
            weights: None,
            paint: vec![],
            count,
            seed: 3512 + 31 * i,
            layout: if pollen {
                Layout::Area
            } else if lite {
                Layout::Border
            } else {
                Layout::Mixed
            },
            keys,
            reference: surface,
            tip: Some(tip),
        };
        let size = if pollen {
            0.61
        } else if inner {
            0.43
        } else {
            0.52
        };
        layers.push(json!({
            "id":format!("silk_{i}"),"label":if pollen{name.into()}else{format!("{name}  {:02}",1+step)},
            "source":{"type":"generator","kind":"surface","settings":settings},
            "schedule":{"type":"repeating","start_tick":0,"end_tick":147,"interval_ticks":1},
            "output":{"particle":"minecraft:dust","config":{"color":{"const":base},"scale":{"keyframes":[
                {"tick":0,"value":0.36},{"tick":28,"value":0.19},{"tick":open+20,"value":size,"easing":"smooth"},
                {"tick":release,"value":size},{"tick":125,"value":0.29},{"tick":146,"value":0.06}]}}},
            "reveal":{"keyframes":[{"tick":0,"value":0.48},{"tick":28,"value":0.68},{"tick":open+12,"value":1.},
                {"tick":release+6,"value":1.,"easing":"smooth"},{"tick":146,"value":0.}]}
        }));
    }
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8",
        "id":if lite{"petal_s"}else{"petal"},"label":if lite{"花信 · 留白"}else{"花信 · 一瓣春风"},
        "description":"散点汇聚 · 两轮花瓣依次舒展 · 风起花散","timeline":{"duration_ticks":END,"loop":false},"emitters":layers})
}
fn main() -> Result<()> {
    for lite in [false, true] {
        let doc = flower(lite);
        let e = Effect::parse(&serde_json::to_vec(&doc)?)?;
        let mut out = doc.clone();
        out.as_object_mut().unwrap().remove("emitters");
        let mut text = serde_json::to_string_pretty(&out)?;
        text.truncate(text.len() - 2);
        text.push_str(",\n  \"emitters\": [\n    ");
        text.push_str(
            &doc["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join(",\n    "),
        );
        text.push_str("\n  ]\n}\n");
        std::fs::write(
            format!("examples/{}.mcfx.json", doc["id"].as_str().unwrap()),
            text,
        )?;
        println!("{} {:?}", doc["id"].as_str().unwrap(), e.counts);
    }
    Ok(())
}
