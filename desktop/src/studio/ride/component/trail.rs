//! A two-member projected history with a bounded correction. The original
//! effect remains authoritative until an explicitly previewed trial is applied.
use super::*;
use crate::studio::{MAX_DOCUMENT, assembly::hit};
use encounter::controls::camera;
use fx::trail::{self, Nudge, Request};
use mcfx::effect::Effect;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use window::{RED, SKY};

mod panel;
mod plot;
#[cfg(test)]
mod tests;
const VIEWS: [(&str, &str); 4] = [
    ("front", "正面"),
    ("side", "侧面"),
    ("top", "俯视"),
    ("detail", "近景"),
];
fn tick(v: &Value) -> u32 {
    v.as_u64().unwrap_or_default() as u32
}
fn pct(v: &Value) -> String {
    format!("{:.1}%", 100. * v.as_f64().unwrap_or_default())
}
fn duration(d: &Value) -> u32 {
    tick(&d["timeline"]["duration_ticks"]).max(1)
}
fn span(n: u32, t: u32) -> (u32, u32) {
    let end = t.saturating_add(12).max(24).min(n - 1);
    (end.saturating_sub(24), end)
}
fn members(c: &Definition) -> impl Iterator<Item = &str> {
    std::iter::once(c.id.as_str()).chain(
        c.instances
            .iter()
            .filter(|q| q.enabled)
            .map(|q| q.id.as_str()),
    )
}
#[derive(Clone)]
enum Run {
    Inspect,
    Auto,
    Manual {
        row: Option<usize>,
        value: Option<Nudge>,
    },
}
struct Review {
    report: Value,
    candidate: Option<(Value, Box<Effect>)>,
}
struct Job {
    rx: Receiver<Result<Review>>,
}
fn calculate(doc: Value, id: &str, q: &Request, op: Run) -> Result<Review> {
    let (report, candidate) = match op {
        Run::Inspect => (json!({"before":trail::inspect(&doc,id,q)?}), None),
        Run::Auto => trail::optimize(&doc, id, q)?,
        Run::Manual { row, value } => {
            let before = trail::inspect(&doc, id, q)?;
            let i = fx::index(&doc, id)?;
            let mut nudges = fx::definitions(&doc)?.remove(i).nudges;
            let mut next = doc.clone();
            match (row, value) {
                (Some(j), Some(v)) => *nudges.get_mut(j).context("原修正已不存在")? = v,
                (Some(j), None) => {
                    ensure!(j < nudges.len(), "找不到修正");
                    nudges.remove(j);
                }
                (None, Some(v)) => nudges.push(v),
                (None, None) => anyhow::bail!("请先选择要删除的修正"),
            }
            if nudges.is_empty() {
                next["components"][i]
                    .as_object_mut()
                    .unwrap()
                    .remove("nudges");
            } else {
                next["components"][i]["nudges"] = json!(nudges);
            }
            trail::validate_change(&doc, &next, id)?;
            let after = trail::inspect(&next, id, q)?;
            (
                json!({"before":before,"after":after,"manual":true}),
                Some(next),
            )
        }
    };
    let candidate = if let Some(next) = candidate {
        let data = serde_json::to_vec(&next)?;
        ensure!(data.len() <= MAX_DOCUMENT, "局部修正超出作品容量");
        Some((next, Box::new(Effect::parse(&data)?)))
    } else {
        None
    };
    Ok(Review { report, candidate })
}

#[derive(Default)]
pub(super) struct Desk {
    pub(super) open: bool,
    pub(super) drag: Option<window::Drag>,
    id: String,
    source: Vec<u8>,
    q: Request,
    review: Option<Review>,
    job: Option<Job>,
    preview: bool,
    overlay: bool,
    origin: Option<(String, u32)>,
    manual: bool,
    edit: usize,
    value: Nudge,
    status: String,
}
impl Desk {
    pub(super) fn begin(&mut self, app: &mut Studio, c: &Definition, copy: usize) {
        let n = duration(&app.doc);
        let (start, end) = span(n, app.tick);
        let member = copy
            .checked_sub(1)
            .and_then(|k| c.instances.get(k))
            .filter(|q| q.enabled)
            .or_else(|| c.instances.iter().find(|q| q.enabled))
            .map_or(&c.id, |q| &q.id)
            .clone();
        *self = Self {
            open: true,
            id: c.id.clone(),
            source: app.snapshot.clone(),
            overlay: true,
            q: Request {
                member,
                other: c.id.clone(),
                view: "front".into(),
                tick: app.tick,
                start,
                end,
                limit: 0.65,
                retime: true,
            },
            value: Nudge {
                offset: [0., 0.3, 0.],
                ..Default::default()
            },
            ..Default::default()
        };
        app.message = "余辉检查 · 选两位成员，拖动底部青色时窗，点「分析此刻」".into();
    }
    fn invalidate(&mut self) {
        self.review = None;
        self.job = None;
        self.preview = false;
        self.origin = None;
        self.status = "参数已变更，请重新分析或试算。".into();
    }
    fn request(&mut self, app: &mut Studio, ctx: &egui::Context, op: Run) -> Result<()> {
        ensure!(
            self.source == app.snapshot && serde_json::to_vec(&app.doc)? == self.source,
            "工程已变化，请重新分析"
        );
        let input = app.doc.clone();
        let (q, id) = (self.q.clone(), self.id.clone());
        let (tx, rx) = mpsc::sync_channel(1);
        let repaint = ctx.clone();
        std::thread::Builder::new()
            .name("mcfx-history".into())
            .stack_size(12 * 1024 * 1024)
            .spawn(move || {
                let _ = tx.send(calculate(input, &id, &q, op));
                repaint.request_repaint();
            })?;
        self.job = Some(Job { rx });
        self.review = None;
        self.preview = false;
        self.origin = None;
        self.status.clear();
        app.jump(self.q.tick);
        Ok(())
    }
    fn poll(&mut self, ui: &Ui) {
        let Some(job) = &self.job else { return };
        let result = match job.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("分析中断，请重新试算")),
            Err(TryRecvError::Empty) => {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
        };
        self.job = None;
        match result {
            Ok(review) => {
                self.preview = review.candidate.is_some();
                if !self.preview && review.report["changed"] == false {
                    self.status = "未找到更好的可用修正，已保留原稿。".into();
                }
                self.review = Some(review);
            }
            Err(e) => self.status = format!("{e:#}"),
        }
    }
    fn report(&self) -> Option<&Value> {
        let doc = &self.review.as_ref()?.report;
        Some(&doc[if self.preview { "after" } else { "before" }])
    }
    fn set_span(&mut self, start: u32, end: u32, n: u32) {
        if !(2..=120).contains(&end.saturating_sub(start)) || end >= n {
            self.status = "时窗须覆盖 3 至 121 刻。".into();
            return;
        }
        self.invalidate();
        self.q.start = start;
        self.q.end = end;
        self.q.tick = self.q.tick.clamp(start, end);
    }
    fn locate(&mut self, t: u32, n: u32) {
        if t < self.q.start || t > self.q.end + 11 {
            (self.q.start, self.q.end) = span(n, t)
        }
        self.q.tick = t;
    }
    fn apply(&mut self, app: &mut Studio) -> Result<()> {
        ensure!(
            self.preview
                && self.source == app.snapshot
                && serde_json::to_vec(&app.doc)? == self.source,
            "请先预览当前工程的修正"
        );
        let (doc, _) = self
            .review
            .take()
            .and_then(|v| v.candidate)
            .context("没有可采用的修正")?;
        self.preview = false;
        app.doc = doc;
        app.running = false;
        Ok(())
    }
}

impl Studio {
    pub(in crate::studio) fn trail_open(&self) -> bool {
        self.ride_open() && self.ride.page == Page::Component && self.ride.component.trail.open
    }
    pub(in crate::studio) fn trail_effect(&self) -> Option<&Effect> {
        let d = &self.ride.component.trail;
        if !self.trail_open() || !d.preview || d.source != self.snapshot {
            return None;
        }
        Some(d.review.as_ref()?.candidate.as_ref()?.1.as_ref())
    }
    #[cfg(test)]
    pub(in crate::studio) fn focus_trail_preview(&mut self) -> Result<()> {
        self.focus_component();
        let defs = fx::definitions(&self.doc)?;
        let c = defs.first().context("没有可分析的组件")?;
        let mut desk = Desk::default();
        desk.begin(self, c, 1);
        desk.q.view = "side".into();
        if members(c).any(|id| id == "jade") && members(c).any(|id| id == "peach") {
            desk.q.member = "jade".into();
            desk.q.other = "peach".into();
        }
        self.camera = camera("side");
        desk.review = Some(calculate(self.doc.clone(), &c.id, &desk.q, Run::Inspect)?);
        self.ride.component.trail = desk;
        Ok(())
    }
}
