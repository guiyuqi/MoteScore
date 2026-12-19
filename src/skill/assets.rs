use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Pattern,
    Scene,
    Flight,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Reference,
    Copy,
    Pinned,
}
impl Mode {
    pub fn title(self) -> &'static str {
        match self {
            Self::Reference => "跟随工程",
            Self::Copy => "独立副本",
            Self::Pinned => "锁定版本",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub document: Value,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub patterns: BTreeMap<String, Value>,
}
impl Payload {
    pub fn single(document: Value) -> Self {
        Self {
            document,
            patterns: BTreeMap::new(),
        }
    }
    pub(super) fn visual(&self, kind: Kind) -> Result<Asset> {
        let document = self.document.clone();
        let source = match kind {
            Kind::Pattern => Content::Pattern { document },
            Kind::Scene => Content::Scene {
                document,
                patterns: self.patterns.clone(),
            },
            Kind::Flight => bail!("飞行物素材需要飞行轨道"),
        };
        Ok(Asset {
            label: self.document["id"].as_str().unwrap_or_default().into(),
            source,
            links: vec![],
        })
    }
    fn load(kind: Kind, id: &str, p: &Project) -> Result<Self> {
        let data = match kind {
            Kind::Pattern => Self::single(serde_json::from_slice(&p.read(id)?)?),
            Kind::Scene => {
                let bytes = p.read_scene(id)?;
                let scene = Scene::parse(&bytes)?;
                let mut patterns = BTreeMap::new();
                for (key, s) in p.scene_library(&scene)? {
                    patterns.insert(key, serde_json::from_slice(&s.bytes)?);
                }
                Self {
                    document: serde_json::from_slice(&bytes)?,
                    patterns,
                }
            }
            Kind::Flight => Self::single(serde_json::to_value(p.read_flight(id)?)?),
        };
        ensure!(data.document["id"] == id, "工程素材 {id} 与文件名不一致");
        Ok(data)
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub kind: Kind,
    pub id: String,
    pub mode: Mode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<Payload>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}
impl Binding {
    pub fn copy(kind: Kind, id: &str, data: Payload) -> Self {
        Self {
            kind,
            id: id.into(),
            mode: Mode::Copy,
            snapshot: Some(data),
            revision: None,
        }
    }
    pub fn from_project(kind: Kind, id: &str, mode: Mode, p: &Project) -> Result<Self> {
        let data = Payload::load(kind, id, p)?;
        let revision = if mode == Mode::Pinned {
            Some(hash(&serde_json::to_vec(&data)?))
        } else {
            None
        };
        Ok(Self {
            kind,
            id: id.into(),
            mode,
            snapshot: (mode != Mode::Reference).then_some(data),
            revision,
        })
    }
    pub fn data(&self) -> Result<&Payload> {
        self.snapshot.as_ref().context("缺少素材快照")
    }
    pub fn resolve(&self, project: Option<&Project>) -> Result<Payload> {
        ensure!(safe_id(&self.id), "无效的素材 ID");
        if self.mode == Mode::Reference {
            ensure!(
                self.snapshot.is_none() && self.revision.is_none(),
                "跟随工程的素材不能混入快照"
            );
            return Payload::load(
                self.kind,
                &self.id,
                project.context("请先打开素材工程或使用 --project DIR")?,
            );
        }
        let data = self.data()?;
        ensure!(
            data.document["id"] == self.id
                && (self.kind == Kind::Scene || data.patterns.is_empty()),
            "素材 {} 的 ID 或依赖不符",
            self.id
        );
        if self.mode == Mode::Pinned {
            ensure!(
                self.revision.as_ref() == Some(&hash(&serde_json::to_vec(data)?)),
                "锁定的素材 {} 有改动，请重新锁定",
                self.id
            );
        } else {
            ensure!(self.revision.is_none(), "副本不应带有版本锁");
        }
        Ok(data.clone())
    }
}
impl Flight {
    // A skill owns the gameplay callbacks. Never import executable hooks from
    // a visual/flight library by accident, even into a live cast.
    pub(super) fn import_lane(&mut self, mut f: Flight, lane: usize, n: usize) -> Result<()> {
        ensure!(
            lane > 0 && lane <= f.shots.len(),
            "飞行素材 {} 没有第 {lane} 路",
            f.id
        );
        let mut s = f.shots.remove(lane - 1);
        s.offset = [0.; 3];
        s.callbacks.clear();
        for (j, stamp) in s.stamps.values_mut().enumerate() {
            let key = format!("p{n}_{j}");
            self.patterns
                .insert(key.clone(), f.patterns[&stamp.pattern].clone());
            stamp.pattern = key;
        }
        if !s.links.is_empty() {
            let assets = std::mem::take(&mut f.chain.assets);
            if self.chain.assets.is_empty() {
                self.chain = f.chain;
            } else {
                let mut settings = self.chain.clone();
                settings.assets.clear();
                ensure!(settings == f.chain, "同一技能的连锁保护参数必须一致");
            }
            let keys: BTreeMap<_, _> = assets
                .keys()
                .enumerate()
                .map(|(j, k)| (k.clone(), format!("a{n}_{j}")))
                .collect();
            let remap = |links: &mut [crate::flight::chain::Link]| {
                for link in links {
                    link.asset = keys[&link.asset].clone();
                }
            };
            remap(&mut s.links);
            for (key, mut a) in assets {
                remap(&mut a.links);
                self.chain.assets.insert(keys[&key].clone(), a);
            }
        }
        self.shots.push(s);
        Ok(())
    }
}
