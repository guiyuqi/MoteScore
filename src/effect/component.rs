//! Non-recursive linked components. Expand the dependency closure before ride
//! evaluation so every copy gets its own contacts, cadence, and budget cost.
//! Geometry stays in the source frame. Spatial control fields sample in world
//! space; instance transforms are applied once after local modulation.
use super::{Site, Vec3, composition::valid_vec, valid_id};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
mod asset;
mod budget;
pub use budget::fit_stagger;
mod graph;
pub use asset::{group_snapshot, install, list, load, save, snapshot};
pub mod encounter;
pub mod formation;
mod layout;
pub mod motion;
mod time;
pub mod trail;
pub mod wake;
pub use graph::localize_edits;
use graph::{Graph, TABLES};
pub use layout::arrange;
pub(super) use time::{Clock, Clocks};
pub use time::{Timing, sequence, set_timing};
type Set = BTreeSet<String>;
type Fields = BTreeMap<String, Vec<String>>;
fn one() -> f64 {
    1.
}
fn white() -> Vec3 {
    [1.; 3]
}
fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wakes: Vec<wake::Rule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nudges: Vec<trail::Nudge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encounter: Option<encounter::Bake>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formation: Option<formation::Score>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<motion::Motion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<Timing>,
    pub id: String,
    #[serde(default)]
    pub label: String,
    pub layers: Vec<String>,
    #[serde(default)]
    pub pivot: Vec3,
    #[serde(default)]
    pub instances: Vec<Instance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Instance {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion: Option<motion::Motion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timing: Option<Timing>,
    pub id: String,
    pub offset: Vec3,
    pub yaw: f64,
    pub scale: f64,
    pub tint: Vec3,
    pub delay: i32,
    pub strength: f64,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub parameters: BTreeMap<String, f64>,
    /// Additional arc-length anchors on this copy only, keyed by source layer.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pins: BTreeMap<String, Vec<f64>>,
    pub enabled: bool,
    pub locked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adopt: Option<String>,
    #[serde(skip_serializing_if = "Fields::is_empty")]
    pub local: Fields,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pivot: Option<Vec3>,
}
impl Default for Instance {
    fn default() -> Self {
        Self {
            timing: None,
            motion: None,
            id: String::new(),
            offset: [0.; 3],
            yaw: 0.,
            scale: one(),
            tint: white(),
            delay: 0,
            strength: one(),
            parameters: BTreeMap::new(),
            pins: BTreeMap::new(),
            enabled: yes(),
            locked: false,
            adopt: None,
            local: Fields::new(),
            pivot: None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    pivot: Vec3,
    offset: Vec3,
    trig: [f64; 2],
    axes: Option<[Vec3; 3]>,
    scale: f64,
    tint: Vec3,
}
impl Pose {
    fn new(c: &Definition, i: &Instance) -> Result<Self> {
        let pivot = i.pivot.unwrap_or(c.pivot);
        ensure!(
            valid_id(&i.id)
                && valid_vec(pivot)
                && valid_vec(i.offset)
                && i.yaw.abs() <= 3600.
                && (0.01..=64.).contains(&i.scale)
                && i.tint.iter().all(|x| (0.0..=4.).contains(x))
                && (-72000..=72000).contains(&i.delay)
                && (0.0..=4.).contains(&i.strength),
            "组件 {} 的实例 {} 参数越界",
            c.id,
            i.id
        );
        let a = i.yaw.to_radians();
        Ok(Self {
            pivot,
            offset: i.offset,
            trig: [libm::cos(a), libm::sin(a)],
            axes: None,
            scale: i.scale,
            tint: i.tint,
        })
    }
    pub(super) fn point(&self, v: Vec3) -> Vec3 {
        if self.axes.is_none() && self.scale == 1. && self.trig == [1., 0.] {
            return std::array::from_fn(|k| v[k] + self.offset[k]);
        }
        let w = self.vector(std::array::from_fn(|k| v[k] - self.pivot[k]));
        std::array::from_fn(|k| self.pivot[k] + w[k] + self.offset[k])
    }
    pub(super) fn vector(&self, v: Vec3) -> Vec3 {
        let [x, y, z] = v.map(|d| d * self.scale);
        if let Some(axes) = self.axes {
            return super::LayerMap::basis(axes).vector([x, y, z]);
        }
        let [c, s] = self.trig;
        [x * c + z * s, y, z * c - x * s]
    }
    pub(super) fn tint_color(self, rgb: Vec3) -> Vec3 {
        std::array::from_fn(|k| (rgb[k] * self.tint[k]).clamp(0., 1.))
    }
    fn apply(self, s: &mut Site<'_>) -> Result<()> {
        s.position = self.point(s.position);
        ensure!(valid_vec(s.position), "组件变换后超出坐标边界");
        if s.dust.kind.tint() {
            s.dust.color = self.tint_color(s.dust.color);
        }
        Ok(())
    }
}
fn rows<'a>(d: &'a Value, k: &str) -> &'a [Value] {
    d[k].as_array().map_or(&[], Vec::as_slice)
}
fn array<'a>(d: &'a mut Value, k: &str) -> Result<&'a mut Vec<Value>> {
    ensure!(d.is_object(), "需要对象");
    if d.get(k).is_none() {
        d[k] = json!([])
    }
    d[k].as_array_mut().with_context(|| format!("{k} 应为数组"))
}
pub fn definitions(d: &Value) -> Result<Vec<Definition>> {
    let Some(v) = d.get("components") else {
        return Ok(Vec::new());
    };
    let mut a: Vec<Definition> = serde_json::from_value(v.clone())?;
    ensure!(a.len() <= 32, "最多 32 个组件");
    for c in &mut a {
        if let Some(plan) = c.sequence.take() {
            ensure!(
                plan["extend"] != true,
                "联动起点不能自动延长作品，请先延长时间轴"
            );
            // Solve against authored offsets, never against yesterday's bake.
            let mut tmp = json!({"timeline":{"duration_ticks":d["timeline"]["duration_ticks"]},"components":[c]});
            sequence(&mut tmp, &c.id, &plan)?;
            *c = serde_json::from_value(tmp["components"][0].take())?;
            c.sequence = Some(plan);
        }
    }
    Ok(a)
}
pub(super) type Placements = BTreeMap<String, motion::Placement>;
pub(super) fn expand(mut doc: Value) -> Result<(Value, Placements, Clocks)> {
    let mut clocks = Clocks::new();
    let defs = definitions(&doc)?;
    let mut poses = Placements::new();
    if defs.is_empty() {
        return Ok((doc, poses, clocks));
    }
    doc.as_object_mut()
        .context("缺少作品")?
        .remove("components");
    let original = doc.clone();
    let mut claims = Set::new();
    let mut names = Set::new();
    let mut generated = 0usize;
    let mut expanded_bytes = 0usize;
    for c in defs {
        ensure!(
            valid_id(&c.id)
                && names.insert(c.id.clone())
                && valid_vec(c.pivot)
                && c.label.chars().count() <= 128
                && c.instances.len() <= 31,
            "组件名称、中心或实例数量无效（最多 32 份，含源）"
        );
        let graph = Graph::closed(&original, &c.layers)?;
        ensure!(
            graph.layers() == c.layers.iter().cloned().collect()
                && graph.layers().len() == c.layers.len(),
            "组件 {} 需要同时收录关联图层 {:?}",
            c.id,
            graph.layers()
        );
        for id in &c.layers {
            ensure!(claims.insert(id.clone()), "图层 {id} 已由其它组件占用")
        }
        let mut clock = |ids: Vec<String>, timing: Option<Timing>| -> Result<()> {
            if let Some(time) = timing.filter(|v| *v != Timing::default()) {
                time.check(serde_json::from_value(
                    original["timeline"]["duration_ticks"].clone(),
                )?)?;
                for key in ids {
                    clocks.insert(key, time);
                }
            }
            Ok(())
        };
        clock(graph.ids(), c.timing)?;
        let n = serde_json::from_value(original["timeline"]["duration_ticks"].clone())?;
        let paths = motion::prepare(&c, n)?;
        if c.motion.is_some() || c.formation.is_some() || !c.nudges.is_empty() {
            for key in graph.ids() {
                ensure!(
                    poses.insert(key.clone(), paths[0].clone()).is_none(),
                    "组件运动引用冲突 {key}"
                );
            }
        }
        let size = graph.size(&original)?;
        let knobs = knobs(&original, &graph)?;
        let mut ids = Set::new();
        for (slot, inst) in c.instances.iter().enumerate() {
            let pose = Pose::new(&c, inst)?;
            if !inst.enabled
                && let Some(time) = inst.timing
            {
                time.check(serde_json::from_value(
                    original["timeline"]["duration_ticks"].clone(),
                )?)?;
            }
            for (layer, pins) in &inst.pins {
                ensure!(
                    c.layers.contains(layer),
                    "局部锁点只能指定组件的源图层 {layer}"
                );
                let v = rows(&original, "emitters")
                    .iter()
                    .find(|e| e["id"] == *layer)
                    .context("局部锁点图层不存在")?;
                graph::anchors(v, pins)?;
            }
            for (key, x) in &inst.parameters {
                ensure!(
                    knobs
                        .iter()
                        .any(|p| p.key == *key && (p.min..=p.max).contains(x)),
                    "参数 {key} 超出范围或没有公开"
                );
            }
            ensure!(ids.insert(inst.id.clone()), "实例名称重复");
            let names = graph.names(&c, inst)?;
            for layer in &c.layers {
                let dest = &names[layer];
                ensure!(claims.insert(dest.clone()), "实例层 {dest} 冲突");
            }
            if inst.enabled {
                clock(names.values().cloned().collect(), inst.timing)?;
                for dest in names.values() {
                    ensure!(
                        poses
                            .insert(dest.clone(), paths[slot + 1].clone())
                            .is_none(),
                        "组件内部标识与其它副本冲突 {dest}"
                    );
                }
            }
            if inst.adopt.is_none() {
                ensure!(inst.local.is_empty(), "独立副本不能引用本地差异");
                if !inst.enabled {
                    continue;
                }
                expanded_bytes += size;
                ensure!(
                    expanded_bytes <= 16 * 1024 * 1024,
                    "新增副本展开后超过 16 MiB，请减少份数"
                );
                generated += c.layers.len();
                ensure!(
                    generated + rows(&original, "emitters").len() <= 128,
                    "组件展开后超过 128 层"
                );
            }
            graph.copy(&original, &mut doc, &names, inst, pose)?;
        }
    }
    let mut expanded = BTreeSet::new();
    for table in TABLES {
        for v in rows(&doc, table) {
            ensure!(
                expanded.insert(v["id"].as_str().context("缺少组件内部标识")?),
                "跨类组件标识冲突"
            );
        }
    }
    Ok((doc, poses, clocks))
}
pub(super) fn apply(map: &Placements, tick: u32, sites: &mut [Site<'_>]) -> Result<()> {
    if !map.is_empty() {
        for group in sites.chunk_by_mut(|a, b| a.emitter == b.emitter) {
            if let Some(p) = map.get(group[0].emitter) {
                let p = p.at(tick);
                for s in group {
                    p.apply(s)?
                }
            }
        }
    }
    Ok(())
}
/// Collect a whole connected ride/event group, even if picked by a single tip.
pub fn capture(d: &mut Value, id: &str, layers: &[String], pivot: Vec3) -> Result<()> {
    let g = Graph::closed(d, layers)?;
    ensure!(valid_id(id) && valid_vec(pivot), "组件标识或支点无效");
    let item = json!({"id":id,"label":id,"layers":g.layers(),"pivot":pivot,"instances":[]});
    array(d, "components")?.push(item);
    Ok(())
}
pub fn index(d: &Value, id: &str) -> Result<usize> {
    rows(d, "components")
        .iter()
        .position(|x| x["id"] == id)
        .context("未找到组件")
}

/// Convert already arranged, named siblings to linked variants. Store just
/// the paths of local differences. Common leaves follow the source on edit.
pub fn associate(d: &mut Value, id: &str, source: &str, siblings: &[(&str, Vec3)]) -> Result<()> {
    let i = index(d, id)?;
    let row = &mut definitions(d)?[i];
    row.prefix = Some(source.to_owned());
    let g = Graph::closed(d, &row.layers)?;
    for (prefix, pivot) in siblings {
        let mut inst = Instance {
            id: prefix.to_string(),
            adopt: Some(prefix.to_string()),
            pivot: Some(*pivot),
            ..Default::default()
        };
        inst.local = g.differences(d, &g.names(row, &inst)?)?;
        row.instances.push(inst)
    }
    d["components"][i] = serde_json::to_value(row)?;
    Ok(())
}

/// Remap references kept inside a portable group snapshot.
pub fn rename_motion_members(group: &mut Value, old: &str, id: &str) {
    if let Some(events) = group.get_mut("wakes").and_then(Value::as_array_mut) {
        for r in events {
            if let Some(members) = r.get_mut("members").and_then(Value::as_array_mut) {
                for member in members {
                    if *member == old {
                        *member = json!(id);
                    }
                }
            }
        }
    }
    if let Some(rows) = group.get_mut("nudges").and_then(Value::as_array_mut) {
        for row in rows {
            if row["member"] == old {
                row["member"] = json!(id);
            }
        }
    }
}
pub(super) fn world_hits(map: &Placements, plan: &mut super::ride::Plan) {
    let project = |hit: &mut super::ride::Hit, placement: &motion::Placement| {
        let t = hit.tick;
        let current = placement.at(t);
        let old = placement.at(t.saturating_sub(1));
        let local = hit.position;
        hit.position = current.point(local);
        hit.velocity = current.vector(hit.velocity);
        if placement.dynamic() {
            let last = old.point(local);
            for (k, v) in hit.velocity.iter_mut().enumerate() {
                *v += hit.position[k] - last[k];
            }
        }
    };
    // Contacts stay local during simulation. The spatial edit is composed
    // exactly once, when exposing each contact, socket or path to the editor.
    plan.report_maps.clone_from(map);
    for h in &mut plan.instances {
        if let Some(p) = map.get(&h.target) {
            project(&mut h.contact, p)
        }
    }
    for c in &mut plan.cues {
        if let (Some(p), Some(hit)) = (map.get(&c.target), c.contact.as_mut()) {
            project(hit, p)
        }
    }
}
/// Sparse, atomic instance edits. A frozen variant must first be unlocked.
pub fn edit(d: &mut Value, id: &str, copy: &str, values: Option<Value>) -> Result<()> {
    let i = index(d, id)?;
    let linked = !d["components"][i]["sequence"].is_null();
    ensure!(
        !linked || values.as_ref().is_none_or(|v| v.get("timing").is_none()),
        "请先固定联动起点，再手动改时间"
    );
    // A linked start only exists on the evaluated row. Pin that value
    // before switching the member out of the sequence solver.
    let pin = if linked && values.as_ref().is_some_and(|v| v["locked"] == true) {
        definitions(d)?[i]
            .instances
            .iter()
            .find(|m| m.id == copy && m.enabled && !m.locked)
            .map(|m| m.timing.unwrap_or_default())
    } else {
        None
    };
    let a = array(&mut d["components"][i], "instances")?;
    let at = a.iter().position(|s| s["id"] == copy);
    let mut v = at
        .map(|n| a[n].clone())
        .unwrap_or_else(|| json!({"id":copy}));
    ensure!(valid_id(copy) && v.is_object(), "副本名或格式无效");
    ensure!(
        v["locked"] != true || values == Some(json!({"locked":false})),
        "请先解锁实例"
    );
    if let Some(values) = values {
        let changes = values.as_object().context("实例参数应为对象")?;
        ensure!(
            !changes.is_empty()
                && changes.keys().all(|k| matches!(
                    k.as_str(),
                    "offset"
                        | "motion"
                        | "yaw"
                        | "scale"
                        | "tint"
                        | "timing"
                        | "delay"
                        | "strength"
                        | "parameters"
                        | "pins"
                        | "enabled"
                        | "locked"
                )),
            "未知或空的实例参数"
        );
        v.as_object_mut().unwrap().extend(changes.clone());
        if let Some(time) = pin {
            if time == Timing::default() {
                v.as_object_mut().unwrap().remove("timing");
            } else {
                v["timing"] = json!(time);
            }
        }
        let _: Instance = serde_json::from_value(v.clone())?;
        if let Some(n) = at {
            a[n] = v
        } else {
            ensure!(a.len() < 31, "最多 31 个副本");
            a.push(v)
        }
    } else {
        a.remove(at.context("副本不存在")?);
    }
    Ok(())
}
/// Resolved controls are read-only. Keep source rows separate so that a
/// round trip through an inspector cannot append the same clones twice.
pub fn controls(d: &Value) -> Result<(Vec<Value>, Vec<Value>)> {
    let (doc, _, _) = expand(d.clone())?;
    Ok((
        rows(&doc, "rides").to_vec(),
        rows(&doc, "responses").to_vec(),
    ))
}
/// Public mapping for reporting costs and selecting generated layers in tools.
pub fn inventory(d: &Value) -> Result<Value> {
    let mut rows = Vec::new();
    for c in definitions(d)? {
        let g = Graph::closed(d, &c.layers)?;
        let mut variants = Vec::new();
        for i in &c.instances {
            let names = g.names(&c, i)?;
            let correction_keys = c
                .encounter
                .as_ref()
                .and_then(|b| b.tracks.get(&i.id))
                .map_or(0, Vec::len);
            variants.push(json!({"correction_keys":correction_keys,"instance":i,"pivot":Pose::new(&c,i)?.point(i.pivot.unwrap_or(c.pivot)),
                "layers":c.layers.iter().map(|id|&names[id]).collect::<Vec<_>>(),"references":names}));
        }
        rows.push(json!({"id":c.id,"nudges":c.nudges,"wakes":c.wakes,"formation":c.formation,"motion":c.motion,"sequence":c.sequence,"encounter":c.encounter.as_ref().map(|b|&b.settings),"layers":c.layers,"pivot":c.pivot,"timing":c.timing,"parameters":knobs(d,&g)?,"instances":variants}));
    }
    Ok(json!(rows))
}
#[derive(Clone, Debug, Serialize)]
pub struct Knob {
    pub key: String,
    pub label: String,
    pub min: f64,
    pub max: f64,
    pub value: f64,
}
fn knobs(d: &Value, g: &Graph) -> Result<Vec<Knob>> {
    let mut out = vec![];
    for clip in rows(d, "response_clips") {
        let id = clip["id"].as_str().context("片段缺少名称")?;
        if !g.contains(id) {
            continue;
        }
        for p in rows(clip, "params") {
            let p: super::ride::param::Parameter = serde_json::from_value(p.clone())?;
            if p.exposed && p.source == "manual" {
                let label = if p.label.is_empty() { &p.id } else { &p.label };
                out.push(Knob {
                    key: format!("{id}.{}", p.id),
                    label: format!("{id} · {label}"),
                    min: p.min,
                    max: p.max,
                    value: p.value,
                })
            }
        }
    }
    Ok(out)
}
pub fn parameters(d: &Value, id: &str) -> Result<Vec<Knob>> {
    let c = &definitions(d)?[index(d, id)?];
    knobs(d, &Graph::closed(d, &c.layers)?)
}
