//! Build editable tracks on the active impact. No example files are loaded.
//! Outer and inner petals use separate clocks, even on the same pool.
use super::*;

fn wave() -> Value {
    json!({"name":"青环","shape":"ring","count":8,"priority":3,"duration":6,"keys":[
        {"tick":0,"scale":0.43,"size":0.85,"width":0.91,"color":[0.42,0.99,0.97],"ease":"ease_out"},
        {"tick":5,"scale":1.48,"size":0.52,"angle":17.0,"color":[0.19,0.63,0.81]}
    ]})
}

fn crown() -> Value {
    // Five tips and five troughs. The crown settles as its radius grows.
    json!({"name":"外瓣","shape":"lotus","count":10,"petals":5,"priority":9,"keys":[
        {"tick":0,"scale":0.59,"open":0.15,"height":0.04,"size":0.87,"color":[0.45,1.0,0.79],"ease":"smooth"},
        {"tick":5,"scale":0.88,"open":0.39,"height":0.29,"size":0.96,"color":[1.0,0.92,0.79],"angle":8.0,"ease":"ease_out"},
        {"tick":10,"scale":1.17,"open":0.84,"height":0.38,"size":1.04,"color":[1.0,0.56,0.72],"angle":14.0,"ease":"smooth"},
        {"tick":15,"scale":1.48,"open":1.0,"height":0.21,"size":0.82,"color":[1.0,0.27,0.46],"angle":18.0},
        {"tick":20,"scale":1.69,"open":1.0,"height":0.09,"size":0.49,"color":[0.88,0.24,0.62],"angle":22.0}
    ]})
}

fn heart() -> Value {
    // Both editions keep these accents at 8, 12 and 16. Only the sampling changes.
    json!({"name":"内瓣","shape":"lotus","count":6,"petals":3,"priority":7,"start":5,"duration":16,"keys":[
        {"tick":5,"scale":0.5,"open":0.12,"height":0.45,"color":[0.79,0.53,1.0],"size":0.61,"angle":32.0,"ease":"smooth"},
        {"tick":8,"scale":0.68,"open":0.28,"height":0.77,"color":[0.97,0.73,1.0],"size":0.79,"angle":30.0,"ease":"step"},
        {"tick":12,"scale":0.8,"open":0.68,"height":0.66,"color":[1.0,1.0,0.95],"size":1.09,"angle":22.0,"ease":"step"},
        {"tick":16,"scale":0.95,"open":0.93,"height":0.51,"color":[1.0,0.73,0.87],"size":0.91,"angle":18.0},
        {"tick":20,"scale":1.04,"open":1.0,"height":0.31,"color":[1.0,0.51,0.68],"size":0.66,"angle":15.0}
    ]})
}

fn glints() -> Value {
    json!({"name":"金蕊","shape":"ring","count":4,"priority":4,"keys":[
        {"tick":0,"scale":0.09,"offset":[0.0,0.36,0.0],"angle":27.0,"color":[1.0,0.41,0.1],"size":0.37,"ease":"ease_in"},
        {"tick":10,"scale":0.23,"offset":[0.0,0.74,0.0],"angle":57.0,"color":[1.0,0.92,0.37],"size":0.69,"ease":"ease_out"},
        {"tick":20,"scale":0.39,"offset":[0.0,1.12,0.0],"angle":103.0,"color":[1.0,0.52,0.11],"size":0.43}
    ]})
}

fn seeds() -> Value {
    // The high point stays in the middle while the two outside points part.
    json!({"name":"飞蕊","shape":"draw","count":3,"priority":5,"start":10,"duration":11,"keys":[
        {"tick":10,"size":0.63,"color":[1.0,0.49,0.12],"ease":"ease_out","points":[[-0.06,0.5,0.1],[0.0,0.58,-0.11],[0.1,0.42,0.04]]},
        {"tick":15,"size":0.94,"color":[1.0,0.96,0.61],"points":[[-0.21,0.97,0.11],[0.04,1.23,-0.14],[0.29,0.98,0.13]]},
        {"tick":20,"size":0.58,"color":[1.0,0.68,0.13],"points":[[-0.29,1.3,0.17],[0.19,1.82,-0.28],[0.62,1.44,0.31]]}
    ]})
}

fn bud() -> Value {
    // One drop gives a whole beat to watch a pale bud unfurl.
    json!({"name":"初绽","shape":"lotus","count":10,"petals":5,"priority":9,"duration":25,"interval":2,"keys":[
        {"tick":0,"scale":0.57,"open":0.12,"height":0.05,"size":0.63,"color":[0.32,0.89,0.66],"ease":"smooth"},
        {"tick":8,"scale":0.89,"open":0.27,"height":0.67,"size":0.84,"color":[1.0,0.95,0.74],"angle":-12.0,"ease":"ease_out"},
        {"tick":16,"scale":1.44,"open":0.97,"height":0.42,"size":1.02,"color":[1.0,0.58,0.79],"angle":-23.0,"ease":"smooth"},
        {"tick":24,"scale":1.65,"open":1.0,"height":0.11,"size":0.58,"color":[1.0,0.35,0.5],"angle":-28.0}
    ]})
}

fn ripple() -> Value {
    json!({"name":"月色外圈","shape":"ring","count":12,"duration":25,"interval":3,"keys":[
        {"tick":0,"scale":0.36,"size":0.92,"width":0.78,"color":[0.72,0.98,1.0],"ease":"ease_out"},
        {"tick":9,"scale":1.35,"size":0.7,"width":0.94,"color":[0.33,0.98,0.87],"ease":"smooth"},
        {"tick":24,"scale":2.08,"size":0.33,"color":[0.24,0.42,0.78]}
    ]})
}

fn star() -> Value {
    json!({"name":"盾上星","shape":"star","count":8,"petals":4,"duration":17,"interval":4,"keys":[
        {"tick":0,"scale":0.22,"width":0.83,"color":[1.0,0.31,0.08],"size":0.74,"ease":"ease_out"},
        {"tick":4,"scale":0.74,"angle":36.0,"color":[1.0,1.0,0.89],"size":1.07,"ease":"smooth"},
        {"tick":16,"scale":0.67,"width":0.88,"angle":77.0,"color":[1.0,0.51,0.07],"size":0.4}
    ]})
}

fn petal() -> Value {
    // Point 0 stays in the water. Point 4 moves through the apex to the rim.
    json!({"name":"弯起再舒展","shape":"draw","count":9,"duration":25,"interval":2,"keys":[
        {"tick":0,"size":0.67,"color":[0.32,1.0,0.7],"ease":"smooth","points":[
            [0.0,0.0,0.0],[0.01,0.16,0.13],[0.04,0.34,0.18],[0.06,0.53,0.14],[0.08,0.68,0.0],
            [0.06,0.53,-0.14],[0.04,0.34,-0.18],[0.01,0.16,-0.13],[0.1,0.36,0.0]]},
        {"tick":10,"size":0.93,"color":[1.0,0.88,0.95],"ease":"ease_out","points":[
            [0.0,0.0,0.0],[0.08,0.24,0.3],[0.26,0.62,0.43],[0.49,1.1,0.31],[0.92,1.56,0.0],
            [0.49,1.1,-0.31],[0.26,0.62,-0.43],[0.08,0.24,-0.3],[0.43,0.66,0.0]]},
        {"tick":24,"size":0.53,"color":[1.0,0.36,0.61],"points":[
            [0.0,0.0,0.0],[0.39,0.06,0.41],[0.94,0.14,0.72],[1.57,0.29,0.46],[2.16,0.5,0.0],
            [1.57,0.29,-0.46],[0.94,0.14,-0.72],[0.39,0.06,-0.41],[1.08,0.37,0.0]]}
    ]})
}

// Keep the trigger, cooldown, attachment and surface from the current work.
// Only the old, single-pose mark and its style give way to the new clip.
fn begin(mark: &mut Value, name: &str, life: u32, smart: bool, layer: Value) {
    for key in [
        "shape",
        "points",
        "count",
        "ink",
        "angle",
        "spin",
        "grow",
        "scale",
        "speed_gain",
        "color",
        "interval",
    ] {
        mark.as_object_mut().unwrap().remove(key);
    }
    mark["life"] = json!(life);
    mark["fade"] = json!(1.0);
    mark["size"] = json!(1.0);
    mark["clip"] = json!({"name":name, "smart":smart, "layers":[layer]});
}

fn do_step(mark: &mut Value, label: &str) -> u32 {
    let add = |m: &mut Value, v| {
        m["clip"]["layers"].as_array_mut().unwrap().push(v);
    };
    match label {
        "五瓣开合" => {
            begin(mark, "生莲", 21, false, crown());
            141
        }
        "叠入银瓣" => {
            add(mark, heart());
            146
        }
        "四点金蕊" => {
            add(mark, glints());
            151
        }
        "保护转折" => {
            mark["clip"]["smart"] = json!(true);
            143
        }
        "青环托花" => {
            begin(mark, "花时", 21, true, wave());
            136
        }
        "五瓣低开" => {
            add(mark, crown());
            141
        }
        "迟开的三瓣" => {
            let mut inner = heart();
            inner["keys"].as_array_mut().unwrap().remove(0);
            inner["start"] = json!(8);
            inner["duration"] = json!(13);
            inner["interval"] = json!(4);
            add(mark, inner);
            143
        }
        "三蕊升空" => {
            add(mark, seeds());
            151
        }
        "单滴开花" => {
            begin(mark, "初绽", 25, true, bud());
            154
        }
        "圈纹渐远" => {
            begin(mark, "涟漪", 25, true, ripple());
            42
        }
        "水上舒瓣" => {
            begin(mark, "花瓣", 25, true, petal());
            43
        }
        "金印变星" => {
            begin(mark, "星芒", 17, true, star());
            60
        }
        _ => unreachable!(),
    }
}

impl Studio {
    pub(super) fn blossom_guide(&mut self, ui: &mut Ui) -> bool {
        let Some(rain) = self.doc.pointer("/contacts/simulation/emitters/0") else {
            return false;
        };
        let Some(source) = rain["source"].as_str() else {
            return false;
        };
        let Some(events) = rain["events"].as_array() else {
            return false;
        };
        let Some(mark) = events.last() else {
            return false;
        };
        if source != self.doc["emitters"][0]["id"] || mark["event"] != "contact" {
            return false;
        }
        let clip = &mark["clip"];
        let layer_count = clip["layers"].as_array().map_or(0, Vec::len);
        let (hint, buttons): (&str, &[&str]) = match (
            source,
            events.len(),
            mark["surface"].as_str().unwrap_or(""),
            clip["name"].as_str(),
            layer_count,
        ) {
            ("stand", 3, "pond", Some("生莲"), 1) => (
                "从片段第 5 刻起加一层。让三片银瓣在第 12 刻闪白。",
                &["叠入银瓣"],
            ),
            ("stand", 3, "pond", Some("生莲"), 2) => (
                "再加四点上升的金蕊。此时每层都按固定间隔取样。",
                &["四点金蕊"],
            ),
            ("stand", 3, "pond", Some("生莲"), 3) if clip["smart"] == false => (
                "让内瓣在第 8、12、16 刻准确转色。可先保存等间隔版。",
                &["保护转折"],
            ),
            ("stand", 3, "pond", Some("花时"), 1) => {
                ("让外瓣从水环中长出来，逐渐向水面展开。", &["五瓣低开"])
            }
            ("stand", 3, "pond", Some("花时"), 2) => (
                "在第 8 刻加入内瓣。往回拖，能看到外瓣先开。",
                &["迟开的三瓣"],
            ),
            ("stand", 3, "pond", Some("花时"), 3) => (
                "第 10 刻起升起三点花蕊，外侧两点向左右散开。",
                &["三蕊升空"],
            ),
            (_, _, _, None, 0) if mark["shape"] == "draw" && clip.is_null() => {
                match (source, events.len(), mark["surface"].as_str()) {
                    ("stand", 3, Some("pond")) => (
                        "把池上莲换成动画。选青环做「花时」，或从五瓣做「生莲」对照。",
                        &["青环托花", "五瓣开合"],
                    ),
                    ("stem", 1, Some("pond")) => (
                        "把单瓣换成一朵莲，在这滴水入池后用 25 刻展开。",
                        &["单滴开花"],
                    ),
                    ("cloud", 1, Some("pool")) => (
                        "把圈纹换成动画，试试形状渐变或逐点舒展。",
                        &["圈纹渐远", "水上舒瓣"],
                    ),
                    ("pivot", 1, Some("mirror")) => {
                        ("换成随盾转动的星芒。保留印记的贴面和冷却。", &["金印变星"])
                    }
                    _ => return false,
                }
            }
            _ => return false,
        };
        ui.small(hint);
        let mut choice = None;
        ui.horizontal_wrapped(|ui| {
            for &label in buttons {
                if button(ui, label) {
                    choice = Some(label);
                }
            }
        });
        let Some(label) = choice else { return false };
        let i = events.len() - 1;
        let mark = &mut self.doc["contacts"]["simulation"]["emitters"][0]["events"][i];
        let tick = do_step(mark, label);
        self.mirror_step(vec![], None, tick);
        if !self.message.starts_with("无法修改") {
            self.message = format!(
                "视图 → 粒子物理 → 图案 → 规则 {} → 编辑片段   ·   Ctrl+Z 撤销这一步",
                i + 1
            );
        }
        true
    }
}
