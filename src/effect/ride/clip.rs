//! A clip groups existing response tracks. Reuse their emitter curves and
//! local reference ticks, while sharing the swept contact and group edits.
//! The complete document stays self-contained when exported.
use super::super::contact::independent::{Accent, InstanceEdit, Score};
use super::*;
use serde_json::{Value as V, json};
use std::collections::BTreeSet;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub id: String,
    #[serde(default)]
    pub label: String,
    pub events: Vec<String>,
    #[serde(default)]
    pub transform: Accent,
    #[serde(default)]
    pub edits: Vec<InstanceEdit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub detached: Vec<String>,
    #[serde(default)]
    pub peak: u32,
    #[serde(default)]
    pub total: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub priorities: BTreeMap<String, u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<param::Parameter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warp: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub time_overrides: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}
fn same_contact(a: &Response, b: &Response) -> bool {
    a.source == b.source
        && a.kind == b.kind
        && a.socket == b.socket
        && a.level == b.level
        && a.other == b.other
        && a.center == b.center
        && a.radius == b.radius
        && a.from == b.from
        && a.until == b.until
        && a.cooldown == b.cooldown
        && a.margin == b.margin
        && a.occurrence == b.occurrence
        && a.repeat.as_ref().map(|v| (&v.every, &v.only_key))
            == b.repeat.as_ref().map(|v| (&v.every, &v.only_key))
}
fn combine(t: &mut Accent, u: &Accent) -> Result<()> {
    t.scale *= u.scale;
    t.offset = add(t.offset, u.offset);
    t.tint = std::array::from_fn(|i| t.tint[i] * u.tint[i]);
    t.angle += u.angle;
    t.delay = t.delay.checked_add(u.delay).context("片段时间越界")?;
    ensure!(
        (0.01..=16.).contains(&t.scale)
            && t.angle.abs() <= 1080.
            && (-256..=256).contains(&t.delay)
            && t.offset.iter().all(|x| x.abs() <= 16.),
        "组合变换超出范围，请缩小源片段或单次修饰"
    );
    Ok(())
}
impl Clip {
    fn validate(&self) -> Result<()> {
        param::check(self)?;
        ensure!(
            self.revision.as_ref().is_none_or(|id| id
                .strip_prefix("response_")
                .is_some_and(|v| v.len() == 24 && v.bytes().all(|b| b.is_ascii_hexdigit()))),
            "片段关联版本无效"
        );
        ensure!(
            valid_id(&self.id)
                && self.label.chars().count() <= 48
                && !self.label.chars().any(char::is_control),
            "片段名称无效"
        );
        ensure!(
            (1..=8).contains(&self.events.len())
                && self.events.iter().collect::<HashSet<_>>().len() == self.events.len()
                && self.events.iter().all(|k| valid_id(k)),
            "每个片段包含 1 至 8 个不同的响应"
        );
        ensure!(
            self.peak <= 16384
                && self.total <= 1_000_000
                && self
                    .priorities
                    .iter()
                    .all(|(e, p)| self.events.contains(e) && *p <= 100),
            "片段预算或图层优先级超限"
        );
        ensure!(
            self.detached.len() <= 128
                && self.detached.iter().all(|k| valid_id(k))
                && self.detached.iter().collect::<HashSet<_>>().len() == self.detached.len(),
            "已独立的触点重复或无效"
        );
        ensure!(
            self.edits.iter().all(|e| valid_id(&e.key)
                && !self.detached.contains(&e.key)
                && e.hidden.iter().all(|i| *i < self.events.len())),
            "实例或其隐藏层无效"
        );
        Score {
            edits: self.edits.clone(),
            ..Default::default()
        }
        .validate()?;
        Score {
            edits: vec![InstanceEdit {
                key: "source".into(),
                transform: self.transform.clone(),
                ..Default::default()
            }],
            ..Default::default()
        }
        .validate()
    }
    pub(super) fn blend(
        &self,
        event: &str,
        key: &str,
        mut edit: InstanceEdit,
    ) -> Result<InstanceEdit> {
        edit.key = key.into();
        if self.detached.iter().any(|k| k == key) {
            edit.muted = true;
            return Ok(edit);
        }
        combine(&mut edit.transform, &self.transform)?;
        if let Some(group) = self.edits.iter().find(|e| e.key == key) {
            combine(&mut edit.transform, &group.transform)?;
            edit.locked |= group.locked;
            edit.muted |= group.muted || group.hidden.iter().any(|&i| self.events[i] == event);
        }
        Ok(edit)
    }
}
pub(super) fn index(clips: &[Clip], rules: &[Response]) -> Result<BTreeMap<String, usize>> {
    ensure!(clips.len() <= 128, "运动片段数量过多");
    let mut names = HashSet::new();
    let mut out = BTreeMap::new();
    for (i, c) in clips.iter().enumerate() {
        c.validate()?;
        ensure!(names.insert(&c.id), "片段名重复");
        let mut source = None;
        for id in &c.events {
            let r = rules
                .iter()
                .find(|r| r.id == *id)
                .context("片段引用的响应已移除")?;
            ensure!(
                out.insert(id.clone(), i).is_none() && r.repeat.is_some(),
                "响应只能属于一个片段，请先启用重复触发"
            );
            if let Some(first) = source {
                ensure!(
                    same_contact(first, r),
                    "同片段各层必须共用轨迹、触点和触发条件，请在片段里统一编辑挂点"
                )
            }
            source = Some(r);
        }
    }
    Ok(out)
}
fn rebind(params: &mut [param::Parameter], old: &[String], new: &[String]) -> Result<()> {
    for b in params.iter_mut().flat_map(|p| &mut p.bindings) {
        if let Some(k) = &mut b.event {
            let i = old
                .iter()
                .position(|e| e == k)
                .context("源参数引用的层已移除")?;
            k.clone_from(&new[i]);
        }
    }
    Ok(())
}
fn locate(d: &V, id: &str) -> Result<Clip> {
    let v = d["response_clips"]
        .as_array()
        .and_then(|v| v.iter().find(|x| x["id"] == id))
        .context("片段不存在")?;
    let clip: Clip = serde_json::from_value(v.clone())?;
    clip.validate()?;
    Ok(clip)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    format: String,
    minecraft_version: String,
    clip: Clip,
    rules: Vec<Response>,
    layers: Vec<V>,
}
impl Snapshot {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.format == "mcfx-response-clip-v1" && self.minecraft_version == "1.21.8",
            "片段版本不兼容"
        );
        let c = &self.clip;
        index(std::slice::from_ref(c), &self.rules)?;
        ensure!(
            self.layers.len() == c.events.len()
                && self.rules.len() == self.layers.len()
                && c.edits.is_empty()
                && c.detached.is_empty()
                && c.revision.is_none()
                && c.time_overrides.is_empty()
                && c.params.iter().all(|p| p.overrides.is_empty()),
            "片段快照不能包含单次修改"
        );
        let mut ids = BTreeSet::new();
        for ((e, r), l) in c.events.iter().zip(&self.rules).zip(&self.layers) {
            ensure!(
                *e == r.id && l["id"] == r.target && valid_id(&r.target) && ids.insert(&r.target),
                "片段图层与响应不匹配"
            );
            let cfg = r.repeat.as_ref().context("需要重复事件")?;
            cfg.validate()?;
            ensure!(
                cfg.edits.is_empty()
                    && cfg.looks.is_empty()
                    && cfg.shares.is_empty()
                    && cfg.only_key.is_none()
                    && cfg.frozen.is_empty(),
                "片段快照需要独立的源图层"
            );
            let _: Emitter = serde_json::from_value(l.clone())?;
        }
        Ok(())
    }
}
pub(crate) fn validate_snapshot(v: &V) -> Result<()> {
    serde_json::from_value::<Snapshot>(v.clone())?.validate()
}

// The storage clock is local to the saved source. Rebasing an entire
// layer by a single delta preserves interpolation, including lead-in keys.
// Complex generators can carry their own time domains; leave those untouched.
fn rebase(r: &mut Response, layer: &mut V) {
    if !matches!(
        layer.pointer("/source/type").and_then(V::as_str),
        Some("points")
    ) && !matches!(
        layer.pointer("/source/kind").and_then(V::as_str),
        Some("ring" | "line" | "sphere" | "spiral" | "helix")
    ) {
        return;
    }
    fn visit(v: &mut V, f: &mut impl FnMut(&mut V)) {
        match v {
            V::Object(obj) => {
                for (k, x) in obj {
                    if matches!(k.as_str(), "tick" | "start_tick" | "end_tick" | "at_tick")
                        && x.is_u64()
                    {
                        f(x)
                    } else {
                        visit(x, f)
                    }
                }
            }
            V::Array(a) => {
                for x in a {
                    visit(x, f)
                }
            }
            _ => {}
        }
    }
    let mut base = r.at;
    visit(layer, &mut |v| base = base.min(v.as_u64().unwrap() as u32));
    if base > 0 {
        visit(layer, &mut |v| {
            *v = json!(v.as_u64().unwrap() - u64::from(base))
        });
        r.at -= base;
    }
}
pub fn snapshot(doc: &V, id: &str) -> Result<V> {
    inspect(doc)?;
    let mut clip = locate(doc, id)?;
    clip.edits.clear();
    clip.detached.clear();
    clip.revision = None;
    clip.time_overrides.clear();
    for p in &mut clip.params {
        p.overrides.clear();
    }

    let mut rules = vec![];
    let mut layers = vec![];
    for e in &clip.events {
        let v = doc["responses"]
            .as_array()
            .and_then(|a| a.iter().find(|r| r["id"] == *e))
            .context("缺少响应")?;
        let mut r: Response = serde_json::from_value(v.clone())?;
        let cfg = r.repeat.as_mut().context("请先启用重复触发")?;
        cfg.edits.clear();
        cfg.looks.clear();
        cfg.shares.clear();
        cfg.only_key = None;
        ensure!(
            cfg.frozen.is_empty(),
            "有固化的单次参数，请先使用源片段另存"
        );
        let l = doc["emitters"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["id"] == r.target))
            .context("缺少图层")?;
        ensure!(
            l.get("group").is_none_or(V::is_null),
            "请先解除目标图层的组绑定"
        );
        let mut local = l.clone();
        rebase(&mut r, &mut local);
        layers.push(local);
        rules.push(r);
    }
    let asset = Snapshot {
        format: "mcfx-response-clip-v1".into(),
        minecraft_version: "1.21.8".into(),
        clip,
        rules,
        layers,
    };
    asset.validate()?;
    Ok(serde_json::to_value(asset)?)
}
/// Clone the source animation and rebind its trigger. Never keep a path
/// back to the library, nor copy incidence-specific overrides to new hits.
pub fn install(doc: &V, asset: &V, id: &str, event: &str) -> Result<V> {
    let mut source: Snapshot = serde_json::from_value(asset.clone())?;
    source.validate()?;
    let trigger: Response = serde_json::from_value(
        doc["responses"]
            .as_array()
            .and_then(|a| a.iter().find(|r| r["id"] == event))
            .context("请选择当前作品的触发规则")?
            .clone(),
    )?;
    let template = trigger.repeat.as_ref().context("需要重复响应")?;
    let mut d = doc.clone();
    let c = &mut source.clip;
    c.id = id.into();
    rebind(
        &mut c.params,
        &c.events,
        &(1..=c.events.len())
            .map(|i| format!("{id}_r{i}"))
            .collect::<Vec<_>>(),
    )?;
    let priorities = std::mem::take(&mut c.priorities);
    for (i, ((e, r), l)) in c
        .events
        .iter_mut()
        .zip(&mut source.rules)
        .zip(&mut source.layers)
        .enumerate()
    {
        let new = format!("{id}_r{}", i + 1);
        let target = format!("{id}_l{}", i + 1);
        if let Some(&p) = priorities.get(e) {
            c.priorities.insert(new.clone(), p);
        }
        *e = new.clone();
        let mut cfg = r.repeat.take().context("无重复响应")?;
        cfg.every = template.every;
        cfg.only_key = template.only_key.clone();
        let row = Response {
            id: new,
            target: target.clone(),
            at: r.at,
            anchor: r.anchor,
            delay: r.delay,
            velocity: r.velocity,
            repeat: Some(cfg),
            enabled: r.enabled,
            ..trigger.clone()
        };
        l["id"] = json!(target);
        d["emitters"]
            .as_array_mut()
            .context("缺少图层")?
            .push(l.clone());
        d["responses"]
            .as_array_mut()
            .context("缺少规则")?
            .push(json!(row));
    }
    if d.get("response_clips").is_none() {
        d["response_clips"] = json!([])
    }
    d["response_clips"]
        .as_array_mut()
        .context("缺少片段")?
        .push(json!(c));
    inspect(&d)?;
    Ok(d)
}

// Bake a group override into the affected responses. An independent hit gets
// its own emitter copies, filtered by identity even after track retiming.
pub(super) fn detach(d: &mut V, id: &str, single: Option<&str>) -> Result<()> {
    let plan = inspect(d)?;
    let mut c = locate(d, id)?;
    ensure!(
        !plan
            .modulators
            .iter()
            .flat_map(|m| &m.bindings)
            .any(|b| b.clip.as_deref() == Some(id)
                || single.is_some()
                    && plan
                        .cues
                        .iter()
                        .any(|r| c.events.contains(&r.id) && b.layer.as_ref() == Some(&r.target))),
        "该片段仍有动态调制，请先解除绑定再拆分"
    );
    if let Some(key) = single {
        ensure!(
            !c.detached.iter().any(|k| k == key)
                && plan
                    .instances
                    .iter()
                    .any(|x| c.events.contains(&x.event) && x.key == key),
            "触点不存在或已独立"
        );
    }
    let prefix = if id.len() <= 39 {
        format!("{}_{:02}", id, c.detached.len() + 1)
    } else {
        format!(
            "det_{}_{:02}",
            &crate::pack::hash(id.as_bytes())[..24],
            c.detached.len() + 1
        )
    };
    let mut renamed = BTreeMap::new();
    for (i, event) in c.events.iter().enumerate() {
        let pos = d["responses"]
            .as_array()
            .context("缺少响应")?
            .iter()
            .position(|r| r["id"] == *event)
            .context("缺少对应响应")?;
        let mut r: Response = serde_json::from_value(d["responses"][pos].clone())?;
        let cfg = r.repeat.as_mut().context("缺少重复规则")?;
        let dissolve = single.is_none();
        let mut keys = BTreeSet::new();
        if let Some(key) = single {
            keys.insert(key.to_owned());
            cfg.only_key = Some(key.into());
            cfg.edits.retain(|e| e.key == key);
            cfg.frozen.retain(|k, _| k == key);
            cfg.shares.clear();
            cfg.looks.retain(|k, _| k == key);
        } else {
            keys.extend(
                plan.instances
                    .iter()
                    .filter(|x| x.event == *event)
                    .map(|x| x.key.clone()),
            );
            keys.extend(c.detached.iter().cloned());
            keys.extend(c.edits.iter().map(|e| e.key.clone()));
        }
        for key in keys {
            let row = cfg.edits.iter().position(|e| e.key == key);
            let raw = row.map(|p| cfg.edits.remove(p)).unwrap_or_default();
            cfg.edits.push(c.blend(event, &key, raw)?);
            if let Some(x) = plan
                .instances
                .iter()
                .find(|x| x.event == *event && x.key == key)
                && !x.motion.neutral()
            {
                cfg.frozen.insert(key, x.motion.clone());
            }
        }
        if dissolve {
            d["responses"][pos] = json!(r);
        } else {
            let a = d["emitters"].as_array_mut().context("缺少图层")?;
            let mut layer = a
                .iter()
                .find(|l| l["id"] == r.target)
                .context("缺少源图层")?
                .clone();
            r.id = format!("{prefix}_r{}", i + 1);
            renamed.insert(r.id.clone(), event.clone());
            r.target = format!("{prefix}_l{}", i + 1);
            layer["id"] = json!(r.target);
            a.push(layer);
            d["responses"].as_array_mut().unwrap().push(json!(r));
        }
    }
    let rows = d["response_clips"].as_array_mut().context("缺少片段")?;
    if let Some(key) = single {
        c.detached.push(key.into());
        c.time_overrides.remove(key);
        for p in &mut c.params {
            p.overrides.remove(key);
        }
        c.edits.retain(|e| e.key != key);
        *rows.iter_mut().find(|c| c["id"] == id).unwrap() = json!(c);
    } else {
        rows.retain(|c| c["id"] != id);
        if rows.is_empty() {
            d.as_object_mut().unwrap().remove("response_clips");
        }
    }
    let result = inspect(d)?;
    // A split must not silently replenish a saturated rule or lift a group cap.
    // The child may have another emitter id but the occurrence is unchanged.
    for (event, rows) in &plan.owners {
        let mut combined = result.owners.get(event).cloned().unwrap_or_default();
        for (new, old) in &renamed {
            if old == event
                && let Some(copy) = result.owners.get(new)
            {
                for (&t, v) in copy {
                    let row = combined.entry(t).or_default();
                    row.extend_from_slice(v);
                    row.sort_unstable();
                }
            }
        }
        ensure!(
            &combined == rows,
            "拆分会改变逐刻采样，请先检查片段限额、合并与优先级"
        );
    }
    Ok(())
}
pub(super) fn set_socket(d: &mut V, id: &str, socket: Option<Socket>) -> Result<()> {
    let clip = locate(d, id)?;
    for r in d["responses"].as_array_mut().context("缺少响应")? {
        if clip.events.iter().any(|e| r["id"] == *e) {
            r["socket"] = json!(socket);
        }
    }
    Ok(())
}

/// Refresh an explicitly selected pinned instance. A full copy remains inside
/// the work, so loss of the library cannot change playback or publication.
/// Reordering source layers is a conflict: hidden layer indices must not drift.
pub(crate) fn refresh(doc: &V, id: &str, previous: &V, next: &V, revision: &str) -> Result<V> {
    let old: Snapshot = serde_json::from_value(previous.clone())?;
    let mut new: Snapshot = serde_json::from_value(next.clone())?;
    old.validate()?;
    new.validate()?;
    let current = locate(doc, id)?;
    ensure!(
        old.clip.events == new.clip.events && old.clip.events.len() == current.events.len(),
        "源片段已增删或重排图层，请独立安装新版"
    );
    let mut d = doc.clone();
    let c = &mut new.clip;
    rebind(&mut c.params, &c.events, &current.events)?;
    let mut local_priorities = BTreeMap::new();
    for (i, event) in current.events.iter().enumerate() {
        let row = d["responses"]
            .as_array_mut()
            .context("无响应")?
            .iter_mut()
            .find(|r| r["id"] == *event)
            .context("图层已移除")?;
        let mut r: Response = serde_json::from_value(row.clone())?;
        ensure!(
            r.id == format!("{id}_r{}", i + 1) && r.target == format!("{id}_l{}", i + 1),
            "实例图层已重排"
        );
        let cfg = r.repeat.as_ref().context("需要重复响应")?;
        let next = &new.rules[i];
        let mut settings = next.repeat.clone().context("找不到新版规则")?;
        settings.every = cfg.every;
        settings.only_key.clone_from(&cfg.only_key);
        settings.edits.clone_from(&cfg.edits);
        settings.looks.clone_from(&cfg.looks);
        settings.shares.clone_from(&cfg.shares);
        settings.frozen.clone_from(&cfg.frozen);
        r.repeat = Some(settings);
        if r.delay == old.rules[i].delay {
            r.delay = next.delay;
        }
        if r.velocity == old.rules[i].velocity {
            r.velocity = next.velocity;
        }
        r.at = next.at;
        r.anchor = next.anchor;
        *row = json!(r);
        let dest = d["emitters"]
            .as_array_mut()
            .context("无图层")?
            .iter_mut()
            .find(|l| l["id"] == r.target)
            .context("图层已删除")?;
        let mut base = old.layers[i].clone();
        base["id"] = json!(r.target);
        ensure!(
            *dest == base,
            "{} 已在本地编辑，请保留副本后再引入新版",
            r.target
        );
        *dest = new.layers[i].clone();
        dest["id"] = json!(r.target);
        if let Some(&v) = c.priorities.get(&c.events[i]) {
            local_priorities.insert(event.clone(), v);
        }
    }
    for original in &current.params {
        let Some(p) = c.params.iter_mut().find(|p| p.id == original.id) else {
            ensure!(
                original.overrides.is_empty()
                    && old
                        .clip
                        .params
                        .iter()
                        .any(|o| o.id == original.id && o.value == original.value),
                "新版删除了有本地修改的参数"
            );
            continue;
        };
        if old
            .clip
            .params
            .iter()
            .any(|o| o.id == original.id && o.value != original.value)
        {
            p.value = original.value;
        }
        p.overrides.clone_from(&original.overrides);
    }
    if current.transform != old.clip.transform {
        c.transform = current.transform;
    }
    if current.duration != old.clip.duration {
        c.duration = current.duration;
    }
    if current.warp != old.clip.warp {
        c.warp = current.warp;
    }
    c.priorities = local_priorities;
    c.id = current.id;
    c.events = current.events;
    c.edits = current.edits;
    c.detached = current.detached;
    c.time_overrides = current.time_overrides;
    c.revision = Some(revision.into());
    // Updating the source cannot silently relax a local spending limit.
    c.total = current.total;
    c.peak = current.peak;
    *d["response_clips"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|c| c["id"] == id)
        .unwrap() = json!(c);
    inspect(&d)?;
    Ok(d)
}
