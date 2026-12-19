//! An instance has a monotonic elapsed clock and a separate authoring position.
//! The server and the Studio simulator share the same transition table.
use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Exit {
    #[default]
    Next,
    Hold,
    End,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub id: String,
    pub label: String,
    pub start: u32,
    pub exit: Exit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hook {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tick: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub function: String,
}
impl Hook {
    pub fn at(&self, doc: &Scene) -> Option<u32> {
        match (&self.cue, self.tick) {
            (Some(id), None) => doc.cues.iter().find(|c| c.id == *id).map(|c| c.tick),
            (None, t) => t,
            _ => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub id: String,
    pub label: String,
    pub min: i32,
    pub max: i32,
    pub default: i32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gate {
    pub param: String,
    pub min: i32,
    pub max: i32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub tick: u32,
    pub param: String,
    pub value: i32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Demo {
    pub id: String,
    pub label: String,
    pub at: u32,
    pub section: String,
    #[serde(default)]
    pub changes: Vec<Change>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Runtime {
    pub stages: Vec<Stage>,
    pub hooks: Vec<Hook>,
    pub params: Vec<Parameter>,
    pub demos: Vec<Demo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autoplay: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cursor {
    pub elapsed: u32,
    pub pos: u32,
    pub values: [i32; 8],
}
impl Cursor {
    pub fn active(&self, rt: &Runtime, c: &Clip) -> bool {
        c.when.as_ref().is_none_or(|g| {
            rt.param(&g.param)
                .is_some_and(|i| (g.min..=g.max).contains(&self.values[i]))
        })
    }
    /// Apply commands before firing, including commands on the very first tick.
    pub fn prepare(&mut self, rt: &Runtime, script: Option<&Demo>) {
        if let Some(d) = script {
            if self.elapsed == d.at
                && let Some(t) = rt.start(&d.section)
            {
                self.pos = t;
            }
            for k in &d.changes {
                if k.tick == self.elapsed
                    && let Some(i) = rt.param(&k.param)
                {
                    self.values[i] = k.value;
                }
            }
        }
    }
    pub fn advance(&mut self, scene: &Scene) {
        let rt = &scene.runtime;
        self.elapsed = self.elapsed.saturating_add(1);
        let i = rt.index(self.pos);
        self.pos = if i.is_some_and(|j| self.pos + 1 == rt.end(j, scene.duration_ticks)) {
            rt.leave(i.unwrap(), scene.duration_ticks)
        } else {
            self.pos + 1
        };
    }
}
fn unique<'a>(items: impl Iterator<Item = &'a str>) -> bool {
    let mut ids = BTreeSet::new();
    items.into_iter().all(|id| safe_id(id) && ids.insert(id))
}
pub(crate) fn valid_function(s: &str) -> bool {
    let Some((ns, path)) = s.split_once(':') else {
        return false;
    };
    let part = |x: &str| {
        !x.is_empty()
            && x != "."
            && x != ".."
            && x.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.".contains(&b))
    };
    s.len() <= 160 && part(ns) && path.split('/').all(part)
}
impl Runtime {
    pub fn empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn start(&self, id: &str) -> Option<u32> {
        self.stages.iter().find(|s| s.id == id).map(|s| s.start)
    }
    pub fn param(&self, id: &str) -> Option<usize> {
        self.params.iter().position(|p| p.id == id)
    }
    pub fn index(&self, t: u32) -> Option<usize> {
        self.stages.partition_point(|s| s.start <= t).checked_sub(1)
    }
    pub fn end(&self, i: usize, n: u32) -> u32 {
        self.stages.get(i + 1).map_or(n, |s| s.start)
    }
    pub fn leave(&self, i: usize, n: u32) -> u32 {
        match self.stages[i].exit {
            Exit::Next => self.end(i, n),
            Exit::Hold => self.stages[i].start,
            Exit::End => n,
        }
    }
    pub fn cursor(&self) -> Cursor {
        let mut c = Cursor::default();
        for (v, p) in c.values.iter_mut().zip(&self.params) {
            *v = p.default;
        }
        c
    }
    pub fn selected(&self) -> Option<&Demo> {
        self.demos
            .iter()
            .find(|d| Some(&d.id) == self.autoplay.as_ref())
    }
    pub fn trace(&self, doc: &Scene, d: Option<&Demo>) -> Result<Vec<Cursor>> {
        let mut out = vec![];
        let mut c = self.cursor();
        while c.pos < doc.duration_ticks {
            ensure!(
                c.elapsed < MAX_TIME,
                "演示未能在 72000 tick 内结束，请检查循环出口"
            );
            c.prepare(self, d);
            out.push(c.clone());
            c.advance(doc);
        }
        if let Some(d) = d {
            ensure!(
                c.elapsed > d.at && d.changes.iter().all(|k| k.tick < c.elapsed),
                "演示 {} 在指令前已结束",
                d.id
            );
        }
        Ok(out)
    }
    pub(crate) fn check(&self, doc: &Scene) -> Result<()> {
        if self.empty() {
            ensure!(
                doc.clips.iter().all(|c| c.when.is_none()),
                "片段引用了未定义的实例参数"
            );
            return Ok(());
        }
        ensure!(!doc.looping, "请关闭全场循环，用阶段的「循环等待」控制重放");
        ensure!(
            self.stages.len() <= 32
                && unique(self.stages.iter().map(|s| s.id.as_str()))
                && self.stages.first().is_none_or(|s| s.start == 0)
                && self
                    .stages
                    .iter()
                    .all(|s| s.start < doc.duration_ticks && s.label.chars().count() <= 64)
                && self.stages.windows(2).all(|w| w[0].start < w[1].start),
            "阶段必须从 0 开始且严格递增，ID 唯一，最多 32 段"
        );
        ensure!(
            self.params.len() <= 8
                && unique(self.params.iter().map(|p| p.id.as_str()))
                && self.params.iter().all(|p| p.label.chars().count() <= 64
                    && p.min >= -1_000_000
                    && p.max <= 1_000_000
                    && (p.min..=p.max).contains(&p.default)),
            "最多 8 个实例参数，范围与默认值须有效"
        );
        for g in doc.clips.iter().filter_map(|c| c.when.as_ref()) {
            let p = &self.params[self.param(&g.param).context("片段引用了未知实例参数")?];
            ensure!(
                p.min <= g.min && g.min <= g.max && g.max <= p.max,
                "{} 条件超出参数范围",
                p.id
            );
        }
        ensure!(
            self.hooks.len() <= 64 && unique(self.hooks.iter().map(|h| h.id.as_str())),
            "回调 ID 无效或重复，最多 64 个"
        );
        for h in &self.hooks {
            ensure!(
                h.at(doc).is_some_and(|t| t < doc.duration_ticks),
                "{} 需要一个有效时刻或编排事件",
                h.id
            );
            ensure!(
                h.function.is_empty() || valid_function(&h.function),
                "{} 仅允许命名空间:函数路径",
                h.id
            );
        }
        ensure!(
            self.demos.len() <= 8
                && unique(self.demos.iter().map(|d| d.id.as_str()))
                && self.demos.iter().all(|d| d.id != "manual"
                    && d.label.chars().count() <= 64
                    && d.at < MAX_TIME
                    && d.changes.len() <= 64
                    && self.start(&d.section).is_some()),
            "演示 ID、指令时刻或目标阶段无效，最多 8 条演示"
        );
        ensure!(
            self.autoplay.is_none() || self.selected().is_some(),
            "未知演示入口"
        );
        for d in &self.demos {
            for k in &d.changes {
                ensure!(
                    self.param(&k.param).is_some_and(
                        |i| (self.params[i].min..=self.params[i].max).contains(&k.value)
                    ),
                    "{} 演示参数无效",
                    d.id
                );
            }
            // Check reachability by skipping whole ranges. This also keeps dragging
            // an automation point cheap even for very long holds.
            let steps = |start: u32| {
                for s in self
                    .stages
                    .iter()
                    .enumerate()
                    .skip(self.index(start).unwrap_or(0))
                {
                    match s.1.exit {
                        Exit::End => return self.end(s.0, doc.duration_ticks) - start,
                        Exit::Hold => return u32::MAX,
                        _ => {}
                    }
                }
                doc.duration_ticks - start
            };
            let end = d.at.saturating_add(steps(self.start(&d.section).unwrap()));
            ensure!(
                steps(0) > d.at && end <= MAX_TIME && d.changes.iter().all(|k| k.tick < end),
                "演示 {} 需在结束前跳转，且能在 72000 t 内结束",
                d.id
            );
        }
        Ok(())
    }
    pub fn report(&self, doc: &Scene, mix: &Mix) -> Result<Value> {
        let mut demos = Vec::new();
        for d in &self.demos {
            let trace = self.trace(doc, Some(d))?;
            let mut total = 0;
            let mut peak = 0;
            let mut hooks = BTreeMap::new();
            for c in &trace {
                let n = doc
                    .clips
                    .iter()
                    .enumerate()
                    .filter(|(_, clip)| c.active(self, clip) && clip.local(c.pos).is_some())
                    .map(|(i, clip)| mix.tracks[i][(c.pos - clip.start) as usize].commands)
                    .sum::<u64>();
                total += n;
                peak = peak.max(n);
                for h in &self.hooks {
                    if h.at(doc) == Some(c.pos) {
                        *hooks.entry(&h.id).or_insert(0u32) += 1;
                    }
                }
            }
            demos.push(json!({"id":d.id,"duration_ticks":trace.len(),"particle_commands":total,"peak_sites":peak,"callbacks":hooks}));
        }
        Ok(
            json!({"autoplay":self.autoplay,"stages":self.stages,"params":self.params,"hooks":self.hooks,"demos":demos}),
        )
    }
}
