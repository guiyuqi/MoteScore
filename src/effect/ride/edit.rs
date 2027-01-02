//! Shared operations for Studio gestures, undoable MCP previews and import tools.
//! Operate on the original JSON so unrelated assets, local curves and links survive.
use super::super::component::{self, formation, trail, wake};
use super::*;
use serde_json::{Value as V, json};
#[derive(Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    SamplingBudget {
        peak: usize,
        base: f64,
        reserve: f64,
    },
    LockSamples {
        layers: Vec<String>,
    },
    UnlockSamples {
        layers: Vec<String>,
    },
    CaptureComponent {
        id: String,
        layers: Vec<String>,
        #[serde(default)]
        pivot: Vec3,
    },
    SetCopy {
        id: String,
        copy: String,
        values: V,
    },
    RemoveCopy {
        id: String,
        copy: String,
    },
    ArrangeComponent {
        id: String,
        layout: V,
    },
    ComponentTiming {
        id: String,
        copy: Option<String>,
        timing: super::super::component::Timing,
    },
    Formation {
        id: String,
        score: formation::Score,
    },
    Nudge {
        id: String,
        slot: Option<usize>,
        edit: trail::Nudge,
    },
    RemoveNudge {
        id: String,
        slot: usize,
    },
    WakeRule {
        id: String,
        rule: V,
    },
    RemoveWake {
        id: String,
        rule: String,
    },
    ClearFormation {
        id: String,
    },
    GroupClip {
        id: String,
        clip: formation::Clip,
    },
    RemoveGroupClip {
        id: String,
        clip: String,
    },
    FormationKey {
        id: String,
        clip: String,
        key: formation::Key,
    },
    RemoveFormationKey {
        id: String,
        clip: String,
        tick: u32,
    },
    ClearEncounter {
        id: String,
    },
    CorrectionKey {
        id: String,
        copy: String,
        tick: u32,
        key: Option<super::super::component::encounter::Key>,
    },
    ComponentMotion {
        id: String,
        copy: Option<String>,
        motion: V,
    },
    ComponentKey {
        id: String,
        copy: Option<String>,
        key: super::super::component::motion::Key,
    },
    RemoveComponentKey {
        id: String,
        copy: Option<String>,
        tick: u32,
    },
    LinkSequence {
        id: String,
        plan: V,
    },
    SequenceComponent {
        id: String,
        plan: V,
    },
    InstallComponent {
        id: String,
        asset: V,
    },
    UnlinkComponent {
        id: String,
    },
    Modulator {
        modulator: modulation::Modulator,
    },
    RemoveModulator {
        id: String,
    },
    Parameter {
        id: String,
        parameter: param::Parameter,
    },
    RemoveParameter {
        id: String,
        param: String,
    },
    SetParameter {
        id: String,
        param: String,
        key: Option<String>,
        value: Option<f64>,
    },
    TimeMap {
        id: String,
        duration: f64,
        #[serde(default)]
        warp: Vec<[f64; 2]>,
    },
    InstallClip {
        id: String,
        event: String,
        asset: V,
    },
    Clip {
        clip: clip::Clip,
    },
    ClipInstance {
        id: String,
        edit: super::super::contact::independent::InstanceEdit,
    },
    ResetClipInstance {
        id: String,
        key: String,
    },
    Unclip {
        id: String,
    },
    DetachClip {
        id: String,
        key: String,
    },
    ClipSocket {
        id: String,
        socket: Option<Socket>,
    },
    Extract {
        track: String,
        layers: Vec<String>,
    },
    SetTrack {
        track: Track,
    },
    Key {
        track: String,
        key: Key,
    },
    RemoveKey {
        track: String,
        tick: u32,
    },
    Bind {
        track: String,
        member: Member,
    },
    Detach {
        layer: String,
        #[serde(default = "yes")]
        bake: bool,
    },
    RemoveTrack {
        track: String,
    },
    Socket {
        id: String,
        socket: Option<Socket>,
    },
    Repeat {
        id: String,
        repeat: Option<Repeat>,
    },
    Instance {
        id: String,
        edit: super::super::contact::independent::InstanceEdit,
    },
    ResetInstance {
        id: String,
        key: String,
    },
    EventBudget {
        budget: EventBudget,
    },
    Retime {
        track: String,
        tick: u32,
        to: u32,
    },
    Link {
        response: Box<Response>,
    },
    Unlink {
        id: String,
    },
}
pub fn repeats(d: &V) -> Vec<Vec<String>> {
    let mut groups: Vec<(&V, Vec<String>)> = Vec::new();
    for e in d["emitters"].as_array().into_iter().flatten() {
        let Some(id) = e["id"].as_str() else { continue };
        let v = &e["transform"]["translation"];
        if !v["keyframes"].as_array().is_some_and(|a| a.len() >= 2)
            || d["rides"].as_array().into_iter().flatten().any(|r| {
                r["members"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|m| m["layer"] == id)
            })
            || d["responses"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|r| r["target"] == id)
        {
            continue;
        }
        if let Some((_, ids)) = groups.iter_mut().find(|(p, _)| *p == v) {
            ids.push(id.to_owned())
        } else {
            groups.push((v, vec![id.to_owned()]))
        }
    }
    groups
        .into_iter()
        .filter_map(|(_, g)| (g.len() > 1).then_some(g))
        .collect()
}
fn layer<'a>(doc: &'a mut V, id: &str) -> Result<&'a mut V> {
    doc["emitters"]
        .as_array_mut()
        .context("缺少图层")?
        .iter_mut()
        .find(|e| e["id"] == id)
        .context("图层不存在")
}
/// Sample the original layer, before adding a response. A static offset can be
/// nonzero, and an animated offset need not begin on its first emission tick.
pub fn translation_at(layer: &V, tick: u32, n: u32) -> Result<Vec3> {
    ensure!(tick < n, "参照刻超出时长");
    let tf: super::super::Transform =
        serde_json::from_value(layer.get("transform").cloned().unwrap_or_else(|| json!({})))?;
    tf.validate(n)?;
    Ok(tf.translation.at(tick))
}
fn euler(m: LayerMap) -> Vec3 {
    let [a, b, c] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(|u| m.vector(u));
    let cy = libm::hypot(a[0], a[1]);
    let (x, z) = if cy > 1e-10 {
        (libm::atan2(b[2], c[2]), libm::atan2(a[1], a[0]))
    } else {
        (0., libm::atan2(-b[0], b[1]))
    };
    [x, libm::atan2(-a[2], cy), z].map(f64::to_degrees)
}
fn bake_layer(d: &mut V, id: &str) -> Result<()> {
    let plan = inspect(d)?;
    let binding = plan.binding(id).context("找不到原轨迹")?;
    let n = d["timeline"]["duration_ticks"]
        .as_u64()
        .context("时长无效")? as u32;
    let e = layer(d, id)?;
    let tf: super::super::Transform =
        serde_json::from_value(e.get("transform").cloned().unwrap_or_else(|| json!({})))?;
    tf.validate(n)?;
    let mut positions = Vec::new();
    let mut rotations = Vec::new();
    let mut oriented = false;
    for tick in 0..n {
        let (origin, r) = binding.at(tick);
        let pos = add(origin, r.vector(tf.translation.at(tick)));
        let angles = tf.rotation_deg.at(tick);
        oriented |=
            r.vector([1., 0., 0.]) != [1., 0., 0.] || r.vector([0., 1., 0.]) != [0., 1., 0.];
        positions.push(json!({"tick":tick,"value":pos}));
        rotations.push(json!({"tick":tick,"value":euler(r.compose(LayerMap::rotation(angles)))}));
    }
    e["transform"]["translation"] = json!({"keyframes":positions});
    if oriented {
        e["transform"]["rotation_deg"] = json!({"keyframes":rotations});
    }
    Ok(())
}
fn array<'a>(d: &'a mut V, k: &str) -> Result<&'a mut Vec<V>> {
    if d.get(k).is_none() {
        d[k] = json!([]);
    }
    d[k].as_array_mut().context("需要数组")
}
fn upsert(d: &mut V, k: &str, item: V) -> Result<()> {
    let a = array(d, k)?;
    if let Some(row) = a.iter_mut().find(|v| v["id"] == item["id"]) {
        *row = item
    } else {
        a.push(item)
    }
    Ok(())
}
fn find<'a>(d: &'a mut V, id: &str) -> Result<&'a mut V> {
    array(d, "rides")?
        .iter_mut()
        .find(|r| r["id"] == id)
        .context("轨迹不存在")
}
fn response<'a>(d: &'a mut V, id: &str) -> Result<&'a mut V> {
    array(d, "responses")?
        .iter_mut()
        .find(|r| r["id"] == id)
        .context("响应不存在")
}
fn retain_identity(current: &V, replacement: &mut Option<Repeat>) -> Result<()> {
    if let Some(key) = current.pointer("/repeat/only_key").and_then(V::as_str) {
        let cfg = replacement.as_mut().context("独立响应需要保留触点")?;
        ensure!(
            cfg.only_key.as_deref().is_none_or(|v| v == key),
            "不能改写已独立触点"
        );
        cfg.only_key = Some(key.into());
    }
    Ok(())
}
fn step(d: &mut V, op: Edit) -> Result<()> {
    match op {
        Edit::SamplingBudget {
            peak,
            base,
            reserve,
        } => {
            let mut config = json!({"peak":peak, "base":base,"reserve":reserve});
            if let Some(locks) = d.pointer("/sampling/locks") {
                config["locks"] = locks.clone();
            }
            d["sampling"] = config;
        }
        Edit::LockSamples { layers } => {
            ensure!(!layers.is_empty(), "请指定采样图层");
            *d = super::super::cadence::isolation::lock(d, &layers)?;
        }
        Edit::UnlockSamples { layers } => {
            ensure!(!layers.is_empty(), "请指定解锁图层");
            *d = super::super::cadence::isolation::unlock(d, &layers)?;
        }
        Edit::CaptureComponent { id, layers, pivot } => {
            super::super::component::capture(d, &id, &layers, pivot)?
        }
        Edit::SetCopy { id, copy, values } => {
            super::super::component::edit(d, &id, &copy, Some(values))?
        }
        Edit::RemoveCopy { id, copy } => super::super::component::edit(d, &id, &copy, None)?,
        Edit::ArrangeComponent { id, layout } => super::super::component::arrange(d, &id, &layout)?,
        Edit::ComponentTiming { id, copy, timing } => {
            super::super::component::set_timing(d, &id, copy.as_deref(), timing)?
        }
        Edit::Nudge { id, slot, edit } => {
            let old = d.clone();
            let i = component::index(d, &id)?;
            let rows = array(&mut d["components"][i], "nudges")?;
            if let Some(j) = slot {
                *rows.get_mut(j).context("局部修正序号越界")? = json!(edit);
            } else {
                rows.push(json!(edit));
            }
            trail::validate_change(&old, d, &id)?;
        }
        Edit::RemoveNudge { id, slot } => {
            let old = d.clone();
            let i = component::index(d, &id)?;
            let group = &mut d["components"][i];
            let a = array(group, "nudges")?;
            ensure!(slot < a.len(), "局部修正序号越界");
            a.remove(slot);
            if a.is_empty() {
                group.as_object_mut().unwrap().remove("nudges");
            }
            trail::validate_change(&old, d, &id)?;
        }
        Edit::WakeRule { id, rule } => {
            ensure!(
                rule["id"].is_string() && rule["kind"].is_string(),
                "运动事件须显式指定名称与触发类型"
            );
            let rule: wake::Rule = serde_json::from_value(rule)?;
            let i = component::index(d, &id)?;
            upsert(&mut d["components"][i], "wakes", json!(rule))?;
        }
        Edit::RemoveWake { id, rule } => {
            let i = component::index(d, &id)?;
            let group = &mut d["components"][i];
            let a = array(group, "wakes")?;
            let j = a
                .iter()
                .position(|r| r["id"] == rule)
                .context("运动事件不存在")?;
            a.remove(j);
            if a.is_empty() {
                group.as_object_mut().unwrap().remove("wakes");
            }
        }
        Edit::Formation { id, score } => formation::set(d, &id, Some(score))?,
        Edit::ClearFormation { id } => formation::set(d, &id, None)?,
        Edit::GroupClip { id, clip } => {
            let mut s = formation::get(d, &id)?;
            if let Some(c) = s.clips.iter_mut().find(|c| c.id == clip.id) {
                *c = clip
            } else {
                s.clips.push(clip)
            }
            formation::set(d, &id, Some(s))?;
        }
        Edit::RemoveGroupClip { id, clip } => {
            let mut s = formation::get(d, &id)?;
            let i = s
                .clips
                .iter()
                .position(|c| c.id == clip)
                .context("找不到分组片段")?;
            s.clips.remove(i);
            formation::set(d, &id, (!s.clips.is_empty()).then_some(s))?;
        }
        Edit::FormationKey { id, clip, key } => {
            formation::edit_key(d, &id, &clip, key.tick, Some(key))?
        }
        Edit::RemoveFormationKey { id, clip, tick } => {
            formation::edit_key(d, &id, &clip, tick, None)?
        }
        Edit::ClearEncounter { id } => super::super::component::encounter::clear(d, &id)?,
        Edit::CorrectionKey {
            id,
            copy,
            tick,
            key,
        } => {
            let index = super::super::component::index(d, &id)?;
            let c = &super::super::component::definitions(d)?[index];
            let q = c
                .instances
                .iter()
                .find(|x| x.id == copy)
                .context("未找到副本")?;
            ensure!(!q.locked && q.enabled, "副本已锁定或隐藏");
            let mut b = c.encounter.clone().context("请先生成交会轨道")?;
            let keys = b.tracks.entry(copy.clone()).or_default();
            if let Some(k) = key {
                ensure!(tick == k.tick, "关键帧时间不一致");
                match keys.binary_search_by_key(&tick, |v| v.tick) {
                    Ok(i) => keys[i] = k,
                    Err(i) => keys.insert(i, k),
                }
            } else {
                let i = keys
                    .iter()
                    .position(|v| v.tick == tick)
                    .context("找不到修正帧")?;
                keys.remove(i);
                if keys.is_empty() {
                    b.tracks.remove(&copy);
                }
            }
            d["components"][index]["encounter"] = serde_json::to_value(b)?;
        }
        Edit::ComponentMotion { id, copy, motion } => {
            super::super::component::motion::set(d, &id, copy.as_deref(), motion)?
        }
        Edit::ComponentKey { id, copy, key } => {
            super::super::component::motion::edit_key(d, &id, copy.as_deref(), key.tick, Some(key))?
        }
        Edit::RemoveComponentKey { id, copy, tick } => {
            super::super::component::motion::edit_key(d, &id, copy.as_deref(), tick, None)?
        }
        Edit::LinkSequence { id, plan } => super::super::component::motion::link(d, &id, plan)?,
        Edit::SequenceComponent { id, plan } => super::super::component::sequence(d, &id, &plan)?,
        Edit::InstallComponent { id, asset } => super::super::component::install(d, &id, &asset)?,
        Edit::UnlinkComponent { id } => {
            let i = super::super::component::index(d, &id)?;
            let a = array(d, "components")?;
            ensure!(
                a[i]["instances"].as_array().is_none_or(Vec::is_empty),
                "请先移除组件实例"
            );
            a.remove(i);
        }
        Edit::Modulator { modulator } => upsert(d, "modulators", json!(modulator))?,
        Edit::RemoveModulator { id } => {
            let rows = array(d, "modulators")?;
            let index = rows
                .iter()
                .position(|v| v["id"] == id)
                .context("调制不存在")?;
            rows.remove(index);
        }
        Edit::Parameter { id, parameter } => param::change(d, &id, |c| {
            if let Some(p) = c.params.iter_mut().find(|p| p.id == parameter.id) {
                *p = parameter
            } else {
                c.params.push(parameter)
            }
            Ok(())
        })?,
        Edit::RemoveParameter { id, param } => param::change(d, &id, |c| {
            let pos = c
                .params
                .iter()
                .position(|p| p.id == param)
                .context("参数不存在")?;
            c.params.remove(pos);
            Ok(())
        })?,
        Edit::SetParameter {
            id,
            param,
            key,
            value,
        } => param::change(d, &id, |c| {
            let p = c
                .params
                .iter_mut()
                .find(|p| p.id == param)
                .context("参数不存在")?;
            match (key, value) {
                (Some(k), Some(v)) => {
                    p.overrides.insert(k, v);
                }
                (Some(k), None) => {
                    p.overrides.remove(&k);
                }
                (None, Some(v)) => {
                    ensure!(p.source == "manual", "动态参数请改映射曲线或指定触点");
                    p.value = v;
                }
                _ => anyhow::bail!("手动参数需要数值"),
            }
            Ok(())
        })?,
        Edit::TimeMap { id, duration, warp } => param::change(d, &id, |c| {
            c.duration = Some(duration);
            c.warp = warp;
            Ok(())
        })?,
        Edit::InstallClip { id, event, asset } => *d = clip::install(d, &asset, &id, &event)?,
        Edit::Clip { mut clip } => {
            // Fork ownership is structural. A source edit must never make a copied
            // contact play twice, even if an older client omitted this field.
            let detached = array(d, "response_clips")?
                .iter()
                .find(|v| v["id"] == clip.id)
                .and_then(|v| v.get("detached"))
                .map(|v| serde_json::from_value::<Vec<String>>(v.clone()))
                .transpose()?
                .unwrap_or_default();
            ensure!(
                clip.detached.is_empty() || clip.detached == detached,
                "只能通过单次独立编辑改变关联"
            );
            clip.detached = detached;
            upsert(d, "response_clips", json!(clip))?
        }
        Edit::ClipSocket { id, socket } => clip::set_socket(d, &id, socket)?,
        Edit::Unclip { id } => clip::detach(d, &id, None)?,
        Edit::DetachClip { id, key } => clip::detach(d, &id, Some(&key))?,
        Edit::ClipInstance { id, edit } => {
            let c = array(d, "response_clips")?
                .iter_mut()
                .find(|v| v["id"] == id)
                .context("片段不存在")?;
            let a = array(c, "edits")?;
            if let Some(e) = a.iter_mut().find(|v| v["key"] == edit.key) {
                *e = json!(edit)
            } else {
                a.push(json!(edit))
            }
        }
        Edit::ResetClipInstance { id, key } => {
            let c = array(d, "response_clips")?
                .iter_mut()
                .find(|v| v["id"] == id)
                .context("片段不存在")?;
            let a = array(c, "edits")?;
            let n = a.len();
            a.retain(|v| v["key"] != key);
            ensure!(a.len() < n, "没有对应的片段修饰");
        }
        Edit::Extract { track, layers } => {
            ensure!(
                !layers.is_empty()
                    && layers.len() <= 128
                    && !array(d, "rides")?.iter().any(|x| x["id"] == track),
                "需要可用的轨迹名和成员"
            );
            let curve = layer(d, &layers[0])?["transform"]["translation"].clone();
            ensure!(
                curve["keyframes"].as_array().is_some_and(|k| k.len() >= 2),
                "待提取图层至少要有两个位移帧"
            );
            for id in &layers {
                let transform = &mut layer(d, id)?["transform"];
                ensure!(
                    transform["translation"] == curve,
                    "图层 {id} 的位移不同，不能无损提取"
                );
                transform
                    .as_object_mut()
                    .context("变换无效")?
                    .remove("translation");
            }
            let members = layers
                .iter()
                .map(|id| json!({"layer":id}))
                .collect::<Vec<_>>();
            array(d, "rides")?
                .push(json!({"id":track,"keys":curve["keyframes"],"members":members}));
        }
        Edit::SetTrack { track } => upsert(d, "rides", json!(track))?,
        Edit::Key { track, key } => {
            let keys = array(find(d, &track)?, "keys")?;
            let i =
                keys.partition_point(|k| k["tick"].as_u64().unwrap_or_default() < key.tick as u64);
            if keys.get(i).is_some_and(|k| k["tick"] == key.tick) {
                let mut row = json!(key);
                if key.uid.is_none() && keys[i]["uid"].is_u64() {
                    row["uid"] = keys[i]["uid"].clone();
                }
                keys[i] = row
            } else {
                let mut row = json!(key);
                // A retimed key can still own this tick's default identity.
                // Give the new key a deterministic, unused ID outside the clock.
                if key.uid.is_none() && keys.iter().any(|k| k["uid"] == key.tick) {
                    let used: HashSet<_> = keys.iter().filter_map(|k| k["uid"].as_u64()).collect();
                    row["uid"] = json!(
                        (72_000u32..)
                            .find(|&id| !used.contains(&u64::from(id)))
                            .context("无法生成关键帧标识")?
                    );
                }
                keys.insert(i, row)
            }
        }
        Edit::RemoveKey { track, tick } => {
            let keys = array(find(d, &track)?, "keys")?;
            let i = keys
                .iter()
                .position(|k| k["tick"] == tick)
                .context("没有此关键帧")?;
            keys.remove(i);
        }
        Edit::Bind { track, member } => {
            let a = array(find(d, &track)?, "members")?;
            if let Some(m) = a.iter_mut().find(|m| m["layer"] == member.layer) {
                *m = json!(member)
            } else {
                a.push(json!(member))
            }
        }
        Edit::Detach { layer, bake } => {
            if bake {
                bake_layer(d, &layer)?
            }
            let mut found = false;
            for r in array(d, "rides")? {
                let a = array(r, "members")?;
                if let Some(i) = a.iter().position(|m| m["layer"] == layer) {
                    a.remove(i);
                    found = true;
                }
            }
            ensure!(found, "该层未绑定轨迹");
        }
        Edit::RemoveTrack { track } => {
            let a = array(d, "rides")?;
            let i = a
                .iter()
                .position(|v| v["id"] == track)
                .context("轨迹不存在")?;
            ensure!(
                a[i]["members"].as_array().is_some_and(Vec::is_empty),
                "请先解除成员绑定"
            );
            a.remove(i);
        }
        Edit::Retime { track, tick, to } => {
            let keys = array(find(d, &track)?, "keys")?;
            ensure!(keys.iter().all(|k| k["tick"] != to), "目标时刻已有关键帧");
            let row = keys
                .iter_mut()
                .find(|v| v["tick"] == tick)
                .context("缺少待移动的关键帧")?;
            if !row["uid"].is_u64() {
                row["uid"] = json!(tick);
            }
            row["tick"] = json!(to);
            keys.sort_by_key(|k| k["tick"].as_u64());
        }
        Edit::Socket { id, socket } => response(d, &id)?["socket"] = json!(socket),
        Edit::Repeat { id, mut repeat } => {
            let row = response(d, &id)?;
            retain_identity(row, &mut repeat)?;
            row["repeat"] = json!(repeat);
        }
        Edit::EventBudget { budget } => d["event_budget"] = json!(budget),
        Edit::Instance { id, edit } => {
            let field = &mut response(d, &id)?["repeat"];
            ensure!(field.is_object(), "请先启用重复事件");
            let edits = array(field, "edits")?;
            if let Some(v) = edits.iter_mut().find(|v| v["key"] == edit.key) {
                *v = json!(edit)
            } else {
                edits.push(json!(edit))
            }
        }
        Edit::ResetInstance { id, key } => {
            let field = &mut response(d, &id)?["repeat"];
            ensure!(field.is_object(), "请先启用重复事件");
            let edits = array(field, "edits")?;
            let n = edits.len();
            edits.retain(|v| v["key"] != key);
            let found = edits.len() != n;
            let look = field
                .get_mut("looks")
                .and_then(V::as_object_mut)
                .and_then(|m| m.remove(&key));
            let share = field
                .get_mut("shares")
                .and_then(V::as_object_mut)
                .and_then(|m| m.remove(&key));
            ensure!(found || look.is_some() || share.is_some(), "未找到单次调整");
        }
        Edit::Link { mut response } => {
            if let Some(old) = array(d, "responses")?
                .iter()
                .find(|v| v["id"] == response.id)
            {
                retain_identity(old, &mut response.repeat)?;
            }
            upsert(d, "responses", json!(response))?;
        }
        Edit::Unlink { id } => {
            let a = array(d, "responses")?;
            let i = a.iter().position(|v| v["id"] == id).context("响应不存在")?;
            a.remove(i);
        }
    }
    Ok(())
}
pub fn apply(doc: &V, ops: Vec<Edit>) -> Result<V> {
    ensure!((1..=64).contains(&ops.len()), "一次编辑 1 到 64 步");
    let mut d = doc.clone();
    for op in ops {
        step(&mut d, op)?
    }
    super::super::component::localize_edits(doc, &mut d)?;
    inspect(&d)?;
    Ok(d)
}
