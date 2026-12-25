use anyhow::Result;
use mcfx::effect::Effect;
use serde_json::{Value, json};
pub fn source(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("examples/{name}.mcfx.json")).unwrap()).unwrap()
}
pub fn parse(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}
pub fn emitter(d: &mut Value) -> &mut Value {
    &mut d["emitters"][0]["emission"]
}
pub const ID: &str = "disc_1";
pub fn simple(rules: Value) -> Value {
    let mut v = source("rain");
    v["emitters"].as_array_mut().unwrap().truncate(1);
    let s = emitter(&mut v);
    s.as_object_mut().unwrap().remove("life");
    s["behaviors"] = json!([]);
    s["rate"] = json!({"const":1});
    s["timing"] = json!("once");
    s["speed"] = json!({"const":1.});
    s["axis"] = json!([1, 0, 0]);
    s["cone_deg"] = json!({"const":0.});
    s["variation"] = json!(0);
    s["drag"] = json!(0);
    s["trail_ticks"] = json!(7);
    s["events"] = json!({"extra":80,"rules":rules});
    v
}
