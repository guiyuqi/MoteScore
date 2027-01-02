use super::*;
use crate::project::{inside, put, safe_id};
use std::{
    fs,
    path::{Path, PathBuf},
};
const DIR: &str = "content/fx_components";
const FORMAT: &str = "mcfx-component-v1";
const LIMIT: usize = 4 * 1024 * 1024;
fn path(root: &Path, id: &str) -> Result<PathBuf> {
    ensure!(safe_id(id), "无效组件资产名");
    ensure!(
        inside(root, Path::new("project.json"))?.is_file(),
        "未打开工程"
    );
    inside(root, &Path::new(DIR).join(format!("{id}.json")))
}
pub fn list(root: &Path) -> Result<Vec<String>> {
    let mut a = crate::project::list(root, DIR, ".json")?;
    a.retain(|s| safe_id(s));
    Ok(a)
}
pub fn load(root: &Path, id: &str) -> Result<Value> {
    let f = path(root, id)?;
    let m = fs::metadata(&f)?;
    ensure!(
        m.is_file() && m.len() <= LIMIT as u64,
        "组件资产必须为 4 MiB 以内的普通文件"
    );
    let v: Value = serde_json::from_slice(&fs::read(f)?)?;
    ensure!(v["id"] == id, "组件资产标识与文件名不符");
    validate(&v)?;
    Ok(v)
}
pub fn save(root: &Path, asset: &Value) -> Result<()> {
    let dest = path(root, asset["id"].as_str().context("缺少资产名")?)?;
    validate(asset)?;
    ensure!(!dest.try_exists()?, "同名组件已存在，请使用新名称");
    let bytes = serde_json::to_vec_pretty(asset)?;
    ensure!(bytes.len() <= LIMIT, "组件超过 4 MiB");
    put(&dest, None, &bytes)
}
/// Group assets preserve generated instances without materializing virtual
/// layers. Baked historical siblings must first be converted to ordinary copies.
pub fn group_snapshot(d: &Value, id: &str) -> Result<Value> {
    let mut v = snapshot(d, id)?;
    let c = &definitions(d)?[index(d, id)?];
    ensure!(
        c.instances.iter().all(|q| q.adopt.is_none()),
        "请先解除旧布局关联，普通副本可直接保存"
    );
    v["ensemble"] = json!({"instances":c.instances});
    if !c.wakes.is_empty() {
        v["ensemble"]["wakes"] = json!(c.wakes);
    }
    if !c.nudges.is_empty() {
        v["ensemble"]["nudges"] = json!(c.nudges);
    }
    if let Some(s) = &c.formation {
        v["ensemble"]["formation"] = json!(s);
    }
    if let Some(b) = &c.encounter {
        v["ensemble"]["encounter"] = json!(b);
    }
    if let Some(m) = &c.motion {
        v["ensemble"]["motion"] = json!(m);
    }
    if let Some(p) = &c.sequence {
        v["ensemble"]["sequence"] = p.clone();
    }
    validate(&v)?;
    Ok(v)
}
/// Export only the reusable source, never its siblings or unrelated targets.
pub fn snapshot(d: &Value, id: &str) -> Result<Value> {
    let i = index(d, id)?;
    let c = &definitions(d)?[i];
    let g = Graph::closed(d, &c.layers)?;
    let mut v = json!({"id":id,"format":FORMAT,"label":c.label,"pivot":c.pivot,"minecraft_version":d["minecraft_version"],"timeline":d["timeline"],"seed":d["seed"].as_i64().unwrap_or(0)});
    if let Some(timing) = c.timing {
        v["timing"] = json!(timing);
    }
    for k in TABLES {
        v[k] = Value::Array(
            rows(d, k)
                .iter()
                .filter(|x| x["id"].as_str().is_some_and(|n| g.contains(n)))
                .cloned()
                .collect(),
        );
    }
    for table in ["groups", "stroke_motions"] {
        let used = dependencies(&v, table);
        if !used.is_empty() {
            v[table] = Value::Array(
                rows(d, table)
                    .iter()
                    .filter(|r| r["id"].as_str().is_some_and(|id| used.contains(id)))
                    .cloned()
                    .collect(),
            );
        }
    }
    let mut mods = vec![];
    for m in rows(d, "modulators") {
        let b: Vec<_> = rows(m, "bindings")
            .iter()
            .filter(|b| graph::binding(b).is_some_and(|n| g.contains(n)))
            .collect();
        if !b.is_empty() {
            let mut track = m.clone();
            track["bindings"] = json!(b);
            mods.push(track)
        }
    }
    v["modulators"] = Value::Array(mods);
    validate(&v)?;
    Ok(v)
}
fn dependencies(doc: &Value, table: &str) -> Set {
    let mut used = Set::new();
    for e in rows(doc, "emitters") {
        if table == "groups" {
            if let Some(id) = e["group"].as_str() {
                used.insert(id.to_owned());
            }
        } else {
            for drive in rows(&e["source"]["settings"], "drives") {
                if let Some(id) = drive["motion"].as_str() {
                    used.insert(id.to_owned());
                }
            }
        }
    }
    used
}
fn validate(v: &Value) -> Result<Vec<String>> {
    ensure!(
        v["format"] == FORMAT
            && v["id"].as_str().is_some_and(safe_id)
            && v["label"]
                .as_str()
                .is_some_and(|s| s.chars().count() <= 128)
            && v["minecraft_version"] == "1.21.8"
            && valid_vec(serde_json::from_value(v["pivot"].clone())?)
            && serde_json::to_vec(v)?.len() <= LIMIT,
        "组件格式、版本或大小有误"
    );
    let mut tmp = v.clone();
    tmp["format"] = json!("mc-particle-effect");
    tmp["schema_version"] = json!(1);
    let layers = rows(v, "emitters")
        .iter()
        .map(|x| x["id"].as_str().map(String::from).context("缺少层名"))
        .collect::<Result<Vec<_>>>()?;
    let g = Graph::closed(v, &layers)?;
    ensure!(
        [
            "emitters",
            "rides",
            "responses",
            "response_clips",
            "modulators"
        ]
        .iter()
        .all(|k| v[*k].is_array())
            && v.as_object()
                .unwrap()
                .keys()
                .all(|k| TABLES.contains(&k.as_str())
                    || matches!(
                        k.as_str(),
                        "id" | "format"
                            | "label"
                            | "pivot"
                            | "minecraft_version"
                            | "timeline"
                            | "timing"
                            | "ensemble"
                            | "seed"
                            | "groups"
                            | "stroke_motions"
                            | "modulators"
                    )),
        "组件含额外依赖或缺少清单"
    );
    ensure!(
        TABLES.iter().all(|k| rows(v, k)
            .iter()
            .all(|x| x["id"].as_str().is_some_and(|s| g.contains(s)))),
        "存在与源图层无关的依赖"
    );
    for table in ["groups", "stroke_motions"] {
        let used = dependencies(v, table);
        ensure!(
            rows(v, table).len() == used.len()
                && rows(v, table)
                    .iter()
                    .all(|r| r["id"].as_str().is_some_and(|id| used.contains(id))),
            "组件引用不完整或夹带无关依赖"
        );
    }
    let ensemble = tmp.as_object_mut().unwrap().remove("ensemble");
    if let Some(timing) = tmp.as_object_mut().unwrap().remove("timing") {
        let timing: Timing = serde_json::from_value(timing)?;
        tmp["components"] = json!([{"id":"source","layers":layers,"timing":timing}]);
    }
    if let Some(group) = ensemble {
        ensure!(
            group.as_object().is_some_and(|o| o.keys().all(|s| matches!(
                s.as_str(),
                "instances"
                    | "motion"
                    | "sequence"
                    | "encounter"
                    | "formation"
                    | "nudges"
                    | "wakes"
            ))) && group["instances"].is_array()
                && rows(&group, "instances")
                    .iter()
                    .all(|q| q["adopt"].is_null()),
            "编排资产只能包含普通副本、运动和联动起点"
        );
        let mut c = json!({"id":v["id"],"pivot":v["pivot"],"layers":layers});
        if let Some(t) = v.get("timing") {
            c["timing"] = t.clone();
        }
        c.as_object_mut()
            .unwrap()
            .extend(group.as_object().unwrap().clone());
        tmp["components"] = json!([c]);
    }
    super::super::Effect::parse(&serde_json::to_vec(&tmp)?)
        .context("组件须能独立播放，请先解开外部分组、引用或补齐依赖")?;
    Ok(layers)
}
/// Allocate a fresh namespace and keep target project policy. Every reference
/// must resolve inside the snapshot before we even look at the destination.
pub fn install(d: &mut Value, id: &str, asset: &Value) -> Result<()> {
    ensure!(
        safe_id(id) && asset["minecraft_version"] == d["minecraft_version"],
        "命名或版本不兼容"
    );
    let layers = validate(asset)?;
    let mut next = d.clone();
    let mut names = BTreeMap::new();
    for k in TABLES {
        for v in rows(asset, k) {
            let old = v["id"].as_str().unwrap();
            names.insert(old.to_string(), format!("{id}_{old}"));
        }
    }
    for table in ["groups", "stroke_motions"] {
        for row in rows(asset, table) {
            let mut v = row.clone();
            v["id"] = json!(format!(
                "{id}_{}",
                v["id"].as_str().context("未命名的共享资源")?
            ));
            array(&mut next, table)?.push(v);
        }
    }
    for k in TABLES {
        for v in rows(asset, k) {
            let mut r = graph::remap(k, v, &names);
            if k == "emitters" {
                if let Some(s) = r["group"].as_str() {
                    r["group"] = json!(format!("{id}_{s}"))
                }
                if let Some(a) = r
                    .pointer_mut("/source/settings/drives")
                    .and_then(Value::as_array_mut)
                {
                    for item in a {
                        if let Some(s) = item["motion"].as_str() {
                            item["motion"] = json!(format!("{id}_{s}"))
                        }
                    }
                }
            }
            array(&mut next, k)?.push(r)
        }
    }
    for m in rows(asset, "modulators") {
        let mut out = m.clone();
        out["id"] = json!(format!(
            "{id}_{}",
            m["id"].as_str().context("未命名调制器")?
        ));
        out["bindings"] = Value::Array(
            rows(m, "bindings")
                .iter()
                .map(|b| graph::remap("bindings", b, &names))
                .collect(),
        );
        array(&mut next, "modulators")?.push(out)
    }
    let layers = layers.iter().map(|k| &names[k]).collect::<Vec<_>>();
    let mut source = json!({"id":id,"label":asset["label"],"pivot":asset["pivot"],"layers":layers,"instances":[]});
    if let Some(timing) = asset.get("timing") {
        source["timing"] = timing.clone();
    }
    if let Some(ensemble) = asset.get("ensemble") {
        source
            .as_object_mut()
            .unwrap()
            .extend(ensemble.as_object().context("需要编排资产")?.clone());
        rename_motion_members(
            &mut source,
            asset["id"].as_str().context("缺少原始名称")?,
            id,
        );
        if let Some(clips) = source
            .pointer_mut("/formation/clips")
            .and_then(Value::as_array_mut)
        {
            for clip in clips {
                for m in array(clip, "members")? {
                    if *m == asset["id"] {
                        *m = json!(id);
                    }
                }
                if let Some(pins) = clip.get_mut("pins").and_then(Value::as_object_mut)
                    && let Some(slot) = pins.remove(asset["id"].as_str().context("缺少原始名称")?)
                {
                    ensure!(pins.insert(id.to_string(), slot).is_none(), "固定槽位重名");
                }
            }
        }
        if let Some(rules) = source
            .pointer_mut("/encounter/settings/rules")
            .and_then(Value::as_array_mut)
        {
            for r in rules {
                if r["target"] == asset["id"] {
                    r["target"] = json!(id);
                }
            }
        }
        for copy in array(&mut source, "instances")? {
            for field in ["pins", "parameters"] {
                if let Some(fields) = copy.get_mut(field).and_then(Value::as_object_mut) {
                    *fields = std::mem::take(fields)
                        .into_iter()
                        .map(|(k, v)| (format!("{id}_{k}"), v))
                        .collect();
                }
            }
        }
    }
    array(&mut next, "components")?.push(source);
    super::super::Effect::parse(&serde_json::to_vec(&next)?)
        .context("装入后无法播放，请核对名称、时长和预算")?;
    *d = next;
    Ok(())
}
