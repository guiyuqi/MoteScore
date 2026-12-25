//! Read-only index. Unresolvable sources remain visible for repair.
use super::*;
use crate::{skill::Kind, style::Look};
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub kind: &'static str,
    pub id: String,
    pub label: String,
    pub uses: BTreeSet<String>,
    pub used_by: BTreeSet<String>,
    pub problem: Option<String>,
}
pub type Catalog = BTreeMap<String, Entry>;
fn ensure_entry<'a>(rows: &'a mut Catalog, kind: &'static str, id: &str) -> &'a mut Entry {
    rows.entry(format!("{kind}/{id}")).or_insert_with(|| Entry {
        kind,
        id: id.into(),
        label: String::new(),
        uses: BTreeSet::new(),
        used_by: BTreeSet::new(),
        problem: None,
    })
}
fn edge(rows: &mut Catalog, owner: &str, kind: &'static str, id: &str) {
    let k = format!("{kind}/{id}");
    if !rows.contains_key(&k) {
        ensure_entry(rows, kind, id).problem = Some("缺少引用".into());
    }
    rows.get_mut(&k).unwrap().used_by.insert(owner.into());
    rows.get_mut(owner).unwrap().uses.insert(k);
}
pub fn scan(p: &Project) -> Catalog {
    let mut c = Catalog::new();
    for (kind, keys) in [
        ("图案", &p.effects),
        ("场景", &p.scenes),
        ("飞行物", &p.flights),
        ("样式", &p.styles),
        ("行为", &p.behaviors),
        ("物品", &p.items),
        ("姿势", &p.poses),
        ("技能", &p.skills),
        ("技能组", &p.trials),
    ] {
        for id in keys {
            ensure_entry(&mut c, kind, id);
        }
    }
    for id in &p.behaviors {
        let entry = ensure_entry(&mut c, "行为", id);
        match p.read_behavior(id) {
            Ok((a, _)) => entry.label = a["label"].as_str().unwrap_or_default().into(),
            Err(e) => entry.problem = Some(format!("{e:#}")),
        }
    }
    for id in &p.effects {
        let key = format!("图案/{id}");
        match p.pattern_refs(id) {
            Ok(refs) => {
                for child in refs {
                    edge(&mut c, &key, "图案", &child);
                }
            }
            Err(e) => ensure_entry(&mut c, "图案", id).problem = Some(format!("{e:#}")),
        }
        match p.behavior_refs(id) {
            Ok(refs) => {
                for asset in refs {
                    edge(&mut c, &key, "行为", &asset);
                }
            }
            Err(e) => ensure_entry(&mut c, "图案", id).problem = Some(format!("{e:#}")),
        }
    }
    for id in &p.skills {
        let k = format!("技能/{id}");
        let r = (|| -> Result<()> {
            let s = Skill::parse(&p.read_skill(id)?)?;
            c.get_mut(&k).unwrap().label = s.label.clone();
            for a in s.assets.values().filter(|a| a.mode == Mode::Reference) {
                let kind = match a.kind {
                    Kind::Pattern => "图案",
                    Kind::Scene => "场景",
                    Kind::Flight => "飞行物",
                };
                edge(&mut c, &k, kind, &a.id);
            }
            for look in s.tracks.iter().flat_map(|t| &t.looks) {
                if let Look::Reference(id) = look {
                    edge(&mut c, &k, "样式", id);
                }
            }
            s.resolve(Some(p))?;
            Ok(())
        })();
        if let Err(e) = r {
            c.get_mut(&k).unwrap().problem = Some(format!("{e:#}"));
        }
    }
    for id in &p.trials {
        let k = format!("技能组/{id}");
        let r = (|| -> Result<()> {
            let d = Trial::parse(&p.read_trial(id)?)?;
            c.get_mut(&k).unwrap().label = d.label;
            for a in d.slots {
                if a.mode == Mode::Reference {
                    edge(&mut c, &k, "技能", &a.id);
                }
                if let Some(x) = a.item {
                    edge(&mut c, &k, "物品", &x);
                }
            }
            Ok(())
        })();
        if let Err(e) = r {
            c.get_mut(&k).unwrap().problem = Some(format!("{e:#}"));
        }
    }
    c
}
