use super::*;
pub(super) const TABLES: [&str; 4] = ["emitters", "rides", "responses", "response_clips"];
type Names = BTreeMap<String, String>;
pub(super) struct Graph {
    nodes: Set,
    layers: Set,
}
fn edges(table: &str, v: &Value) -> Set {
    let mut ids = Set::new();
    let mut add = |v: &Value| {
        if let Some(s) = v.as_str() {
            ids.insert(s.to_owned());
        }
    };
    add(&v["id"]);
    match table {
        "emitters" => {
            for k in ["parent", "master"] {
                add(&v["source"]["settings"]["bind"][k])
            }
        }
        "rides" => {
            add(&v["parent"]);
            for m in rows(v, "members") {
                add(&m["layer"])
            }
        }
        "responses" => {
            for k in ["source", "target", "other"] {
                add(&v[k])
            }
            add(&v["socket"]["layer"])
        }
        "response_clips" => {
            for k in rows(v, "events") {
                add(k)
            }
        }
        _ => {}
    }
    ids
}
pub(super) fn binding(b: &Value) -> Option<&str> {
    ["ride", "clip", "layer"]
        .iter()
        .find_map(|k| b[*k].as_str())
}
pub(super) fn remap(table: &str, v: &Value, names: &Names) -> Value {
    fn replace(x: &mut Value, n: &Names) {
        if let Some(id) = x.as_str().and_then(|k| n.get(k)) {
            *x = json!(id)
        }
    }
    let mut x = v.clone();
    if x.get("id").is_some() {
        replace(&mut x["id"], names)
    }
    match table {
        "emitters" => {
            if let Some(binding) = x.pointer_mut("/source/settings/bind") {
                for k in ["parent", "master"] {
                    if let Some(id) = binding.get_mut(k) {
                        replace(id, names)
                    }
                }
            }
        }
        "rides" => {
            if x.get("parent").is_some() {
                replace(&mut x["parent"], names)
            }
            if let Some(a) = x["members"].as_array_mut() {
                for m in a {
                    if m.is_object() {
                        replace(&mut m["layer"], names)
                    }
                }
            }
        }
        "responses" | "bindings" => {
            for k in ["source", "target", "other", "clip", "ride", "layer"] {
                if x.get(k).is_some() {
                    replace(&mut x[k], names)
                }
            }
            if x["socket"].get("layer").is_some() {
                replace(&mut x["socket"]["layer"], names)
            }
        }
        "response_clips" => {
            for k in ["events", "detached"] {
                if let Some(a) = x.get_mut(k).and_then(Value::as_array_mut) {
                    for id in a {
                        replace(id, names)
                    }
                }
            }
            if let Some(a) = x.get_mut("priorities").and_then(Value::as_object_mut) {
                for (id, v) in std::mem::take(a) {
                    a.insert(names.get(&id).cloned().unwrap_or(id), v);
                }
            }
            if let Some(a) = x.get_mut("params").and_then(Value::as_array_mut) {
                for p in a {
                    if let Some(b) = p.get_mut("bindings").and_then(Value::as_array_mut) {
                        for r in b {
                            if r.get("event").is_some() {
                                replace(&mut r["event"], names)
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }
    x
}
fn difference(a: &Value, b: &Value, key: &str, out: &mut Vec<String>) {
    if a == b {
        return;
    }
    match (a, b) {
        (Value::Object(m), Value::Object(n)) if m.keys().eq(n.keys()) => {
            for (k, v) in m {
                let token = k.replace('~', "~0").replace('/', "~1");
                difference(v, &n[k], &format!("{key}/{token}"), out)
            }
        }
        (Value::Array(m), Value::Array(n)) if m.len() == n.len() => {
            for (i, v) in m.iter().enumerate() {
                difference(v, &n[i], &format!("{key}/{i}"), out)
            }
        }
        _ => out.push(key.to_string()),
    }
}
fn merge(mut x: Value, old: &Value, inst: &Instance, key: &str) -> Result<Value> {
    if let Some(paths) = inst.local.get(key) {
        for path in paths {
            ensure!(path.starts_with('/') && path.len() <= 512, "无效的局部字段");
            *x.pointer_mut(path)
                .context("源结构变化，请解除关联后重新收录")? =
                old.pointer(path).context("局部字段已不存在")?.clone();
        }
    }
    Ok(x)
}
/// Pins add to the stroke's existing reservations, never replace them. Check
/// the merged version too, as adopted layers may differ from the source.
pub(super) fn anchors(layer: &Value, pins: &[f64]) -> Result<Vec<f64>> {
    ensure!(
        layer["source"]["kind"] == "ink_stroke" && layer["cadence"]["screen"].is_object(),
        "局部锁点需要启用屏幕采样的笔触"
    );
    ensure!(
        (1..=64).contains(&pins.len())
            && pins.iter().all(|x| (0.0..=1.).contains(x))
            && pins.windows(2).all(|p| p[0] < p[1]),
        "局部锁点应在 0 到 1 之间，按弧长递增"
    );
    let settings = &layer["source"]["settings"];
    let mut union: Vec<f64> = settings
        .get("protect")
        .cloned()
        .map(serde_json::from_value)
        .transpose()?
        .unwrap_or_default();
    union.extend_from_slice(pins);
    union.sort_by(f64::total_cmp);
    union.dedup();
    let slots = settings["count"].as_u64().context("笔触没有点数")?;
    let tip = settings["write"]["tip"].as_u64().unwrap_or(0);
    let reserve = if settings["closed"] == true { 3 } else { 2 };
    ensure!(
        union.len() <= 64
            && union.len() as u64 <= slots.saturating_sub(tip).saturating_sub(reserve),
        "锁点已满，须为笔尖与基础轮廓留出点数"
    );
    Ok(union)
}

impl Graph {
    pub fn ids(&self) -> Vec<String> {
        self.nodes.iter().cloned().collect()
    }
    pub fn contains(&self, id: &str) -> bool {
        self.nodes.contains(id)
    }
    pub fn layers(&self) -> Set {
        self.layers.clone()
    }
    pub fn closed(d: &Value, layers: &[String]) -> Result<Self> {
        let mut graph = Vec::new();
        let mut available = Set::new();
        let mut all = Set::new();
        for table in TABLES {
            ensure!(rows(d, table).len() <= 256, "组件依赖数量超限");
            for v in rows(d, table) {
                let id = v["id"].as_str().context("缺少依赖标识")?;
                ensure!(
                    valid_id(id) && all.insert(id.to_owned()),
                    "组件内层、轨迹、事件和片段标识须唯一 {id}"
                );
                if table == "emitters" {
                    available.insert(id.to_owned());
                }
                let edge = edges(table, v);
                if edge.len() > 1 {
                    graph.push(edge)
                }
            }
        }
        let mut nodes: Set = layers.iter().cloned().collect();
        ensure!(
            !nodes.is_empty() && nodes.is_subset(&available),
            "源图层不存在"
        );
        loop {
            let len = nodes.len();
            for e in &graph {
                if !nodes.is_disjoint(e) {
                    nodes.extend(e.iter().cloned())
                }
            }
            if len == nodes.len() {
                break;
            }
        }
        ensure!(nodes.is_subset(&all), "存在丢失的关联依赖");
        Ok(Self {
            layers: nodes.intersection(&available).cloned().collect(),
            nodes,
        })
    }
    pub fn names(&self, c: &Definition, i: &Instance) -> Result<Names> {
        self.nodes
            .iter()
            .map(|old| {
                let dest = if let Some(p) = &i.adopt {
                    let from = c.prefix.as_deref().context("未指定关联源前缀")?;
                    ensure!(valid_id(p) && valid_id(from) && p != from, "无效的关联前缀");
                    let suffix = old
                        .strip_prefix(&format!("{from}_"))
                        .context("源引用前缀不完整")?;
                    format!("{p}_{suffix}")
                } else {
                    format!("{}_{old}", i.id)
                };
                ensure!(valid_id(&dest), "组件展开标识超过 48 字符 {dest}");
                Ok((old.clone(), dest))
            })
            .collect()
    }
    pub fn size(&self, d: &Value) -> Result<usize> {
        let mut amount = 0;
        for k in TABLES {
            for v in rows(d, k) {
                if v["id"].as_str().is_some_and(|s| self.contains(s)) {
                    amount += serde_json::to_vec(v)?.len();
                }
            }
        }
        Ok(amount)
    }
    fn pairs(&self, d: &Value, names: &Names) -> Vec<(&'static str, Value)> {
        let mut pairs = vec![];
        for k in TABLES {
            for v in rows(d, k) {
                if v["id"].as_str().is_some_and(|id| self.nodes.contains(id)) {
                    pairs.push((k, remap(k, v, names)));
                }
            }
        }
        pairs
    }
    pub fn differences(&self, d: &Value, names: &Names) -> Result<Fields> {
        let mut local = Fields::new();
        for (k, v) in self.pairs(d, names) {
            let old = rows(d, k)
                .iter()
                .find(|x| x["id"] == v["id"])
                .context("原布局缺少对应记录")?;
            ensure!(edges(k, &v) == edges(k, old), "关联副本的依赖结构不一致");
            let mut paths = vec![];
            difference(&v, old, "", &mut paths);
            ensure!(
                !paths.iter().any(String::is_empty),
                "关联副本的字段结构不匹配"
            );
            if !paths.is_empty() {
                local.insert(v["id"].as_str().unwrap().to_owned(), paths);
            }
        }
        Ok(local)
    }
    pub fn copy(
        &self,
        src: &Value,
        d: &mut Value,
        names: &Names,
        i: &Instance,
        pose: Pose,
    ) -> Result<()> {
        for (k, mut v) in self.pairs(src, names) {
            let key = v["id"].as_str().context("无效标识")?.to_string();
            let a = array(d, k)?;
            if i.adopt.is_some() {
                let old = a
                    .iter_mut()
                    .find(|v| v["id"] == key)
                    .context("已关联布局不完整")?;
                let shared = merge(v, old, i, &key)?;
                ensure!(
                    edges(k, &shared) == edges(k, old),
                    "已关联布局的依赖关系不匹配"
                );
                *old = shared;
                if k == "emitters" && !i.enabled {
                    old["enabled"] = json!(false)
                }
            } else {
                ensure!(
                    !a.iter().any(|v| v["id"] == key),
                    "组件展开后标识冲突 {key}"
                );
                if k == "emitters" && v["label"].is_string() {
                    v["label"] = json!(format!("{} · {}", i.id, v["label"].as_str().unwrap()))
                }
                a.push(v)
            }
            if k == "emitters"
                && let Some(pins) = i
                    .pins
                    .iter()
                    .find_map(|(layer, pins)| (names.get(layer) == Some(&key)).then_some(pins))
            {
                let row = a
                    .iter_mut()
                    .find(|x| x["id"] == key)
                    .context("缺少锁点图层")?;
                let points = anchors(row, pins)?;
                row["source"]["settings"]["protect"] = json!(points);
                row["cadence"]["component_projection"] = json!(true);
            }
            if k == "response_clips" && !i.parameters.is_empty() {
                let source = names
                    .iter()
                    .find(|(_, mapped)| **mapped == key)
                    .context("片段没有关联源")?
                    .0;
                let resolved = a
                    .iter_mut()
                    .find(|x| x["id"] == key)
                    .context("缺少片段实例")?;
                if let Some(params) = resolved.get_mut("params").and_then(Value::as_array_mut) {
                    for p in params {
                        let name =
                            format!("{source}.{}", p["id"].as_str().context("参数缺少名称")?);
                        if let Some(value) = i.parameters.get(&name) {
                            ensure!(
                                p["exposed"] != false
                                    && (p["source"].is_null() || p["source"] == "manual"),
                                "片段参数未公开或非手动"
                            );
                            p["value"] = json!(value);
                        }
                    }
                }
            }
        }
        for (m, track) in rows(src, "modulators").iter().enumerate() {
            let out = array(&mut d["modulators"][m], "bindings")?;
            let mut seen = BTreeSet::new();
            for b in rows(track, "bindings") {
                if !binding(b).is_some_and(|s| self.nodes.contains(s)) {
                    continue;
                }
                let mut v = remap("bindings", b, names);
                let sibling = if i.adopt.is_some() {
                    let ix = out
                        .iter()
                        .enumerate()
                        .position(|(idx, other)| {
                            !seen.contains(&idx)
                                && binding(&v) == binding(other)
                                && v["channel"] == other["channel"]
                                && v["key"] == other["key"]
                        })
                        .context("原布局的信号绑定不匹配")?;
                    seen.insert(ix);
                    v = out[ix].clone();
                    Some(ix)
                } else {
                    None
                };
                // An implicit anchor may be different on each contact. Keep it
                // dynamic and convert it to world space at evaluation time.
                if !v["position"].is_null() {
                    v["position"] =
                        json!(pose.point(serde_json::from_value(v["position"].clone())?));
                }
                if i.delay != 0 {
                    let dt = v["delay"].as_i64().unwrap_or(0);
                    v["delay"] = json!(dt.checked_add(i.delay as i64).context("延时越界")?);
                }
                if i.strength != 1. {
                    let neutral = match v["channel"].as_str() {
                        Some("x" | "y" | "z" | "turn") => 0.,
                        _ => 1.,
                    };
                    for pair in array(&mut v, "curve")? {
                        let x = pair[1].as_f64().context("曲线格式不正确")?;
                        pair[1] = json!(neutral + (x - neutral) * i.strength);
                    }
                }
                if let Some(idx) = sibling {
                    out[idx] = v
                } else {
                    out.push(v)
                }
                ensure!(out.len() <= 32, "展开后每条信号最多 32 条绑定");
            }
        }
        Ok(())
    }
}

/// Direct edits on an adopted layer, key or response belong to that sibling.
/// Comparing the authoring rows (not their expanded values) lets future source
/// edits keep propagating to all untouched fields.
pub fn localize_edits(before: &Value, after: &mut Value) -> Result<()> {
    let mut edits = vec![];
    for (i, c) in definitions(after)?.iter().enumerate() {
        if !c.instances.iter().any(|v| v.adopt.is_some()) {
            continue;
        }
        let Some(previous) = rows(before, "components").iter().find(|v| v["id"] == c.id) else {
            continue;
        };
        let graph = Graph::closed(before, &c.layers)?;
        for (j, copy) in c
            .instances
            .iter()
            .enumerate()
            .filter(|(_, v)| v.adopt.is_some())
        {
            let Some(old) = rows(previous, "instances")
                .iter()
                .find(|v| v["id"] == copy.id && v["adopt"].is_string())
            else {
                continue;
            };
            let mut local = copy.local.clone();
            for id in graph.names(c, copy)?.values() {
                for table in TABLES {
                    let Some(a) = rows(before, table).iter().find(|v| v["id"] == *id) else {
                        continue;
                    };
                    let b = rows(after, table)
                        .iter()
                        .find(|v| v["id"] == *id)
                        .context("先解除组件关联再移除收录的记录")?;
                    if a == b {
                        break;
                    }
                    ensure!(
                        old["locked"] != true || !copy.locked,
                        "请先解锁组件副本 {}",
                        copy.id
                    );
                    let mut changed = vec![];
                    difference(a, b, "", &mut changed);
                    let fields = local.entry(id.clone()).or_default();
                    for path in changed {
                        ensure!(!path.is_empty(), "请在源组件修改字段结构，或先解除关联");
                        if fields
                            .iter()
                            .any(|p| *p == path || path.starts_with(&format!("{p}/")))
                        {
                            continue;
                        }
                        fields.retain(|p| !p.starts_with(&format!("{path}/")));
                        fields.push(path);
                    }
                    break;
                }
            }
            if local != copy.local {
                edits.push((i, j, local));
            }
        }
    }
    for (i, j, fields) in edits {
        after["components"][i]["instances"][j]["local"] = json!(fields)
    }
    Ok(())
}
