//! Small, editable building blocks for a disc emitter, a second current,
//! a star and its afterglow. No example source is loaded by the tools.
use super::*;
use std::f64::consts::TAU;
const STAR: [f64; 3] = [1.32, 5.12, 0.];
fn glow(n: usize) -> Value {
    let mut points = vec![];
    for ray in 0..8 {
        let (s, c) = (ray as f64 * TAU / 8.).sin_cos();
        let length = if ray % 4 == 0 {
            1.
        } else if ray % 2 == 0 {
            0.8
        } else {
            0.42
        };
        for i in 1..=n {
            let r = i as f64 / n as f64;
            let x = length * r;
            let w = 0.165 * (1. - r).powi(2);
            for sign in [-1., 1.] {
                points.push(json!({"position":[x*s+sign*w*c,x*c-sign*w*s,0.13*(4.*r).sin()*sign]}));
            }
        }
    }
    let mut l = layers::layer("points", 184);
    l["label"] = json!("星芒");
    l["source"]["points"] = json!(points);
    l["schedule"] = json!({"type":"repeating","start_tick":68,"end_tick":160,"interval_ticks":1});
    l["transform"] = json!({"translation":{"const":STAR},"scale":{"keyframes":[
        {"tick":68,"value":[0.05,0.05,0.05],"easing":"ease_out"},
        {"tick":84,"value":[0.86,0.86,0.86],"easing":"smooth"},
        {"tick":112,"value":[0.66,0.66,0.66],"easing":"smooth"},
        {"tick":133,"value":[1.12,1.12,1.12],"easing":"ease_in"},
        {"tick":159,"value":[0.04,0.04,0.04]}]},
        "rotation_deg":{"keyframes":[{"tick":68,"value":[0.,-20.,-15.]},{"tick":159,"value":[0.,32.,18.]}]}});
    l["output"]["config"] = json!({"color":{"const":[1.,0.88,0.46]},"scale":{"const":0.39}});
    l
}
fn lantern(cool: bool, ash: bool) -> Value {
    let mut l = layers::layer("disc", 184);
    let mut p = emission_ui::defaults();
    let (label, offset, radius, color, scale, start, end, rate, life) = if ash {
        ("余烬", STAR, 0.15, [1., 0.75, 0.27], 0.49, 129, 151, 2, 32)
    } else if cool {
        (
            "月色",
            [1.65, 0.48, -0.4],
            1.41,
            [0.13, 0.48, 1.],
            0.46,
            9,
            80,
            1,
            76,
        )
    } else {
        (
            "灯岸",
            [-1.4, 0.52, 0.1],
            1.7,
            [1., 0.44, 0.055],
            0.47,
            1,
            88,
            2,
            72,
        )
    };
    l["label"] = json!(label);
    l["source"]["settings"]["radius"] = json!({"const":radius});
    l["transform"] = json!({"translation":{"const":offset}});
    l["output"]["config"] = json!({"color":{"const":color},"scale":{"const":scale}});
    l["schedule"] =
        json!({"type":"repeating","start_tick":start,"end_tick":end,"interval_ticks":1});
    p["mode"] = json!("trail");
    p["draw_source"] = json!(false);
    p["timing"] = json!("stream");
    p["interval"] = json!(1);
    p["rate"] = json!({"const":rate});
    p["trail_ticks"] = json!(life);
    p["cone_deg"] = json!({"const":if ash{139.}else{24.}});
    p["speed"] = json!({"const":if ash{0.13}else{0.068}});
    p["gravity"] = json!(0.);
    p["drag"] = json!(0.014);
    p["behaviors"] = if ash {
        json!([
        {"kind":"gravity","percent":true,"start":0,"end":100,"strength":0.008,"variation":0.45},
        {"kind":"float","percent":true,"start":6,"end":91,"strength":0.013,"variation":0.7},
        {"kind":"fade","percent":true,"start":40,"end":100,"strength":0.97}])
    } else {
        json!([
        {"kind":"float","strength":0.009,"percent":true,"start":0,"end":30,"variation":0.55},
        {"kind":"color","percent":true,"start":29,"end":93,"color":if cool{[0.39,0.96,1.]}else{[1.,0.95,0.56]}},
        {"kind":"fade","percent":true,"start":87,"end":100,"strength":0.92}])
    };
    l["emission"] = p;
    l
}
fn arc(blue: bool) -> Value {
    json!({"kind":"guide","strength":1.,"shared":true,"percent":true,"start":15,"end":100,
        "width":if blue {0.39}else{0.51},
        "curve":{"keyframes":[{"tick":0,"value":0.23,"easing":"smooth"},{"tick":19,"value":0.96},{"tick":100,"value":1.}]},
        "control":if blue{[1.65,1.72,-1.4]}else{[-2.86,1.62,1.]},
        "via":if blue {vec![[0.07,1.34,-1.42],[2.5,2.48,0.2],[1.65,3.17,1.4],[-2.92,2.8,0.55],[-2.32,4.45,-1.75],[0.54,4.62,-0.87],[2.7,4.3,1.1],[2.01,5.21,0.89]]}
        else{vec![[-0.38,1.5,1.65],[2.17,1.68,-0.35],[2.29,2.77,-1.37],[-2.31,3.07,-0.23],[-2.81,3.96,1.52],[-0.48,4.63,1.25],[2.51,4.31,-0.85],[2.52,5.32,-0.58]]},"target":STAR})
}
impl Studio {
    pub(in crate::studio) fn start_lantern(&mut self) {
        let mut l = Vec::new();
        layers::append(&mut l, lantern(false, false));
        self.doc["emitters"] = json!(l);
        self.finish_edit();
        self.open_source(0);
        self.channels.page = 1;
        self.channels.lesson = true;
        self.seek(80);
    }
    pub(super) fn arc_tools(&mut self, ui: &mut Ui) {
        let l = &mut self.doc["emitters"][self.selected];
        let blue = l["output"]["config"]["color"]["const"][2]
            .as_f64()
            .is_some_and(|b| b > 0.85);
        let p = &mut l["emission"];
        if !p.is_object() || p["mode"] == "native" {
            return;
        }
        let mut extra = None;
        ui.horizontal(|ui|{
            if button(ui,"汇入长河"){extra=Some(arc(blue))}
            if button(ui,"归心弧"){extra=Some(json!({"kind":"guide","percent":true,"shared":true,"start":18,"end":100,
                "strength":1.,"control":[0.05,5.94,1.75],"target":[0.,3.76,0.53],"width":0.19,
                "curve":{"keyframes":[{"tick":0,"value":0.18,"easing":"ease_in"},{"tick":38,"value":1.}]}}))}
        });
        if let Some(v) = extra {
            if !p["behaviors"].is_array() {
                p["behaviors"] = json!([])
            }
            let ops = p["behaviors"].as_array_mut().unwrap();
            self.channels.behavior = ops.len();
            ops.push(v);
            self.finish_edit();
        }
    }
    pub(super) fn lamp_parts(&mut self, ui: &mut Ui) {
        if self.doc["timeline"]["duration_ticks"] != 184 {
            return;
        }
        let mut add = None;
        let mut boost = false;
        ui.horizontal_wrapped(|ui| {
            if button(ui, "加密一档") {
                boost = true;
            }
            if button(ui, "月色") {
                add = Some(lantern(true, false))
            }
            if button(ui, "星芒") {
                add = Some(glow(4))
            }
            if button(ui, "小星芒") {
                add = Some(glow(2))
            }
            if button(ui, "余烬") {
                add = Some(lantern(false, true))
            }
        });
        if boost {
            let p = &mut self.doc["emitters"][self.selected]["emission"];
            let n = p["rate"]["const"].as_u64().unwrap_or(1);
            if p["rate"]["const"].is_number() {
                p["rate"] = json!({"const":n+1});
                self.finish_edit();
            }
        }
        if let Some(l) = add {
            let has = l["emission"].is_object();
            let row = layers::append(self.doc["emitters"].as_array_mut().unwrap(), l);
            self.finish_edit();
            if has && !self.doc["emitters"][row].is_null() {
                self.open_source(row);
                self.channels.behavior = 0;
                self.channels.page = 1;
                self.seek(80);
            }
        }
    }
}
