//! Motion-event desk. The compiler supplies the world contacts, per-hit
//! allocations and evaluated socket coordinates used by the 3D editor.
use super::*;
use crate::studio::assembly::hit;
use egui::pos2;
use fx::wake::{self, Rule};
use window::{RED, SKY};
mod lane;
mod panel;
mod scene;
#[cfg(test)]
mod tests;

const KINDS: [(&str, &str); 7] = [
    ("plane", "触水"),
    ("near", "靠近"),
    ("enter", "入区"),
    ("arrive", "到齐"),
    ("turn", "急转"),
    ("split", "分队"),
    ("merge", "合队"),
];
const LOOKS: [(&str, &str); 4] = [
    ("ring", "水纹"),
    ("splash", "水珠"),
    ("star", "星芒"),
    ("arc", "弧光"),
];
fn title(kind: &str) -> &'static str {
    KINDS.iter().find(|x| x.0 == kind).map_or("事件", |v| v.1)
}
fn tick(v: &Value) -> u32 {
    v.as_u64().unwrap_or_default() as u32
}
fn duration(doc: &Value) -> u32 {
    tick(&doc["timeline"]["duration_ticks"]).max(1)
}
fn bounds(rule: &Rule, n: u32) -> (u32, u32) {
    (rule.start, rule.end.unwrap_or(n - 1))
}
fn ids(c: &Definition) -> impl Iterator<Item = &str> {
    std::iter::once(c.id.as_str()).chain(
        c.instances
            .iter()
            .filter(|q| q.enabled)
            .map(|q| q.id.as_str()),
    )
}
fn point(v: &Value) -> Point {
    std::array::from_fn(|i| v[i].as_f64().unwrap_or_default())
}
fn plus(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}
fn minus(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
fn len(a: Point) -> f64 {
    a.iter().map(|v| v * v).sum::<f64>().sqrt()
}
fn root(app: &Studio, t: u32) -> Point {
    app.effect
        .path()
        .get(t as usize)
        .copied()
        .unwrap_or_default()
}

#[derive(Default)]
pub(super) struct Desk {
    pub(super) open: bool,
    component: String,
    active: usize,
    page: usize,
    revision: Vec<u8>,
    report: Value,
    here: Option<(usize, u32)>,
    sockets: Vec<(String, Point)>,
    slide: Option<window::Drag>,
    drag: Option<scene::Drag>,
    aids: bool,
}
impl Desk {
    pub(super) fn cancel(&mut self) {
        self.slide = None;
        self.drag = None;
    }
    pub(super) fn dragging(&self) -> bool {
        self.slide.is_some() || self.drag.is_some()
    }
    pub(super) fn begin(&mut self, app: &mut Studio, c: &Definition) {
        *self = Self {
            open: true,
            component: c.id.clone(),
            aids: true,
            ..Default::default()
        };
        app.message = "运动事件 · 选触发条件，再调挂点和反馈外观".into();
    }
    fn refresh(&mut self, app: &Studio, c: &Definition) -> Result<()> {
        if self.revision != app.snapshot {
            self.here = None;
            self.report = if c.wakes.is_empty() {
                Value::Null
            } else {
                wake::cached_report(&app.effect, &c.id)
                    .cloned()
                    .unwrap_or_default()
            };
            self.revision.clone_from(&app.snapshot);
        }
        if let Some(a) = c.wakes.get(self.active)
            && self.here != Some((self.active, app.tick))
        {
            self.sockets = if a.enabled {
                wake::sockets(c, duration(&app.doc), app.tick, a)?
            } else {
                vec![]
            };
            self.here = Some((self.active, app.tick));
        }
        Ok(())
    }
    fn hits<'a>(&'a self, r: &'a Rule) -> impl Iterator<Item = &'a Value> + 'a {
        self.report["hits"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(move |h| h["rule"] == r.id)
    }
    fn active_hit(&self, a: &Rule, t: u32) -> Option<&Value> {
        self.report["hits"]
            .as_array()?
            .iter()
            .rev()
            .find(|h| h["rule"] == a.id && (tick(&h["tick"])..=tick(&h["end"])).contains(&t))
    }
}
fn write(doc: &mut Value, c: &Definition, rules: Vec<Rule>) -> Result<()> {
    let i = fx::index(doc, &c.id)?;
    if rules.is_empty() {
        doc["components"][i]
            .as_object_mut()
            .context("组件不存在")?
            .remove("wakes");
    } else {
        ensure!(rules.len() <= 16, "每组最多 16 条运动事件");
        doc["components"][i]["wakes"] = serde_json::to_value(rules)?;
    }
    Ok(())
}
// Seed geometry from evaluated motion without creating a hidden trajectory.
// Only the initial suggestion is sampled. The compiler tests every interval.
fn suggested_rule(c: &Definition, kind: &str, n: u32, t: u32) -> Result<Rule> {
    let id = (1..)
        .map(|i| format!("{kind}{i}"))
        .find(|id| !c.wakes.iter().any(|a| a.id == *id))
        .unwrap();
    let mut r = Rule {
        id,
        kind: kind.into(),
        ..Default::default()
    };
    let count = (n - 1).clamp(1, 255);
    let moments = (0..=count).map(|i| i * (n - 1) / count).collect::<Vec<_>>();
    let poses = fx::motion::positions(c, n, &moments)?;
    let last = moments.partition_point(|p| *p < t).min(poses.len() - 1);
    let mut center = poses[last][0];
    match kind {
        "plane" => {
            let mut best = 0.;
            for (i, _) in std::iter::once(true)
                .chain(c.instances.iter().map(|q| q.enabled))
                .enumerate()
                .filter(|(_, enabled)| *enabled)
            {
                let mut high = poses[0][i][1];
                for frame in &poses {
                    let y = frame[i][1];
                    high = high.max(y);
                    if high - y > best {
                        center = frame[i];
                        center[1] = (high + y) * 0.5;
                        best = high - y
                    }
                }
            }
        }
        "near" => {
            let mut distance = f64::INFINITY;
            for frame in &poses {
                for (j, p) in frame
                    .iter()
                    .enumerate()
                    .skip(1)
                    .filter(|(j, _)| c.instances[*j - 1].enabled)
                {
                    for (k, q) in frame[..j].iter().enumerate() {
                        if k == 0 || c.instances[k - 1].enabled {
                            distance = distance.min(len(minus(*p, *q)));
                        }
                    }
                }
            }
            ensure!(distance.is_finite(), "靠近需要两名启用的成员");
            r.radius = (distance + 0.25).clamp(0.01, 64.);
            r.pattern = "arc".into();
        }
        "arrive" => {
            let points = poses[last]
                .iter()
                .enumerate()
                .filter(|(j, _)| *j == 0 || c.instances[*j - 1].enabled)
                .map(|(_, p)| *p)
                .collect::<Vec<_>>();
            center = points
                .iter()
                .copied()
                .fold([0.; 3], plus)
                .map(|x| x / points.len() as f64);
            r.radius = (points
                .iter()
                .map(|p| len(minus(*p, center)))
                .fold(0., f64::max)
                + 0.1)
                .clamp(0.01, 64.);
            r.pattern = "star".into();
        }
        "split" | "merge" => {
            ensure!(c.formation.is_some(), "请先在「分合与转场」中创建片段");
            r.pattern = if kind == "split" { "splash" } else { "star" }.into();
        }
        "turn" => r.pattern = "arc".into(),
        _ => {}
    }
    r.center = center.map(|v| v.clamp(-64., 64.));
    Ok(r)
}
impl Studio {
    pub(in crate::studio) fn wake_open(&self) -> bool {
        self.ride_open() && self.ride.page == Page::Component && self.ride.component.wake.open
    }
    fn commit_wake(&mut self, c: &Definition, index: usize, next: Rule) {
        if c.wakes.get(index).is_none_or(|q| q == &next) {
            return;
        }
        let mut rules = c.wakes.clone();
        rules[index] = next;
        let mut doc = self.doc.clone();
        match write(&mut doc, c, rules) {
            Ok(()) => {
                self.commit_component(doc);
            }
            Err(e) => self.message = format!("{e:#}"),
        }
    }
    #[cfg(test)]
    pub(in crate::studio) fn focus_wake_preview(&mut self) -> Result<()> {
        self.focus_component();
        let defs = fx::definitions(&self.doc)?;
        let (row, c) = defs
            .iter()
            .enumerate()
            .find(|(_, c)| !c.wakes.is_empty())
            .context("没有运动事件")?;
        self.ride.component.row = row;
        let mut d = Desk::default();
        d.begin(self, c);
        d.refresh(self, c)?;
        self.ride.component.wake = d;
        Ok(())
    }
}
