//! Schema 1 subset. Only validated documents reach the evaluator.
pub use crate::budget::{CAPACITY, LifetimeRange, LoadTick};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
mod animation;
pub mod component;
mod composition;
pub mod ride;
use crate::particle::{Kind, Params};
pub use animation::track_samples;
use animation::{Curve, RevealMode, Sampling, Selection, full};
use composition::{Clip, Group, Parents, valid_vec};
mod array;
mod instances;
mod pattern;
pub mod physics;
pub use array::LayerMap;
use array::{Modifier, Placement};
pub mod cadence;
pub mod contact;
mod emission;
pub mod finish;
pub mod focus;
pub(crate) use emission::check_behavior;
pub use emission::{Arrival, GuideMotion, GuideSummary, ParticleTrace};
pub use emission::{events, formation};
pub use focus::vision;
mod geometry;
pub mod ink;
mod kinematics;
pub mod morph;
mod motion;
pub use kinematics::MotionSample;
pub mod rig;
pub mod skeleton;
pub mod stroke;
pub mod trajectory;
pub mod weave;
use geometry::{Geometry, Source};

type Vec3 = [f64; 3];
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    sampling: Option<Box<cadence::isolation::Settings>>,
    #[serde(default)]
    components: Vec<serde_json::Value>,
    #[serde(default)]
    modulators: Vec<ride::modulation::Modulator>,
    #[serde(default)]
    rides: Vec<ride::Track>,
    #[serde(default)]
    responses: Vec<ride::Response>,
    #[serde(default)]
    response_clips: Vec<ride::clip::Clip>,
    #[serde(default)]
    event_budget: ride::EventBudget,
    contacts: Option<contact::Program>,
    focus: Option<focus::Program>,
    vision: Option<vision::Program>,
    format: String,
    schema_version: u32,
    minecraft_version: String,
    id: String,
    #[serde(default)]
    seed: i32,
    #[serde(rename = "label")]
    _label: Option<String>,
    #[serde(rename = "description")]
    _description: Option<String>,
    #[serde(rename = "$schema")]
    _schema: Option<String>,
    #[serde(default)]
    parameters: crate::automation::Definitions,
    timeline: Timeline,
    motion: Option<motion::Motion>,
    #[serde(default)]
    stroke_motions: Vec<stroke::StrokeMotion>,
    #[serde(default)]
    color_score: stroke::palette::Score,
    #[serde(default)]
    transform: Transform,
    #[serde(default)]
    pivot: Vec3,
    #[serde(default)]
    groups: Vec<Group>,
    #[serde(default)]
    fields: Vec<emission::Field>,
    #[serde(default)]
    clips: Vec<Clip>,
    #[serde(default)]
    routes: Vec<weave::Route>,
    emitters: Vec<Emitter>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Timeline {
    duration_ticks: u32,
    r#loop: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Emitter {
    refine: Option<Box<stroke::Refine>>,
    cadence: Option<Box<cadence::Settings>>,
    finish: Option<finish::Layer>,
    #[serde(default)]
    copies: Vec<rig::Instance>,
    seam: Option<rig::Seam>,
    id: String,
    #[serde(rename = "label")]
    _label: Option<String>,
    #[serde(default = "enabled")]
    enabled: bool,
    group: Option<String>,
    #[serde(default)]
    role: crate::style::Role,
    source: Source,
    schedule: Schedule,
    #[serde(default)]
    transform: Transform,
    #[serde(default)]
    modifiers: Vec<Modifier>,
    #[serde(default = "full")]
    density: Curve,
    #[serde(default = "full")]
    reveal: Curve,
    #[serde(default)]
    reveal_mode: RevealMode,
    emission: Option<emission::Emission>,
    output: Output,
}
fn enabled() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixed<T> {
    r#const: T,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Schedule {
    Once {
        at_tick: u32,
    },
    Repeating {
        start_tick: u32,
        end_tick: u32,
        interval_ticks: u32,
    },
}
impl Schedule {
    fn ticks(&self) -> impl ExactSizeIterator<Item = u32> {
        let (start, end, step) = match *self {
            Self::Once { at_tick } => (at_tick, at_tick + 1, 1),
            Self::Repeating {
                start_tick,
                end_tick,
                interval_ticks,
            } => (start_tick, end_tick, interval_ticks),
        };
        (start..end).step_by(step as usize)
    }
    fn hits(&self, t: u32) -> bool {
        match *self {
            Self::Once { at_tick } => t == at_tick,
            Self::Repeating {
                start_tick,
                end_tick,
                interval_ticks,
            } => {
                (start_tick..end_tick).contains(&t)
                    && (t - start_tick).is_multiple_of(interval_ticks)
            }
        }
    }
}
fn zero() -> Fixed<Vec3> {
    Fixed { r#const: [0.; 3] }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Transform {
    translation: Curve<Vec3>,
    rotation_deg: Curve<Vec3>,
    scale: Curve<Vec3>,
}
impl Default for Transform {
    fn default() -> Self {
        Self {
            translation: Curve::constant([0.; 3]),
            rotation_deg: Curve::constant([0.; 3]),
            scale: Curve::constant([1.; 3]),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    particle: String,
    config: Option<OutputConfig>,
    #[serde(default = "one")]
    count: Fixed<u32>,
    #[serde(default = "zero")]
    delta: Fixed<Vec3>,
    #[serde(default = "still")]
    speed: Fixed<f64>,
    #[serde(default)]
    visibility: Visibility,
    #[serde(default)]
    point_color: PointColor,
}
fn one() -> Fixed<u32> {
    Fixed { r#const: 1 }
}
fn still() -> Fixed<f64> {
    Fixed { r#const: 0. }
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct OutputConfig {
    #[serde(alias = "from_color")]
    color: Option<Curve<Vec3>>,
    scale: Option<Curve>,
    to_color: Option<Fixed<Vec3>>,
    alpha: Option<Fixed<f64>>,
    block_state: Option<Fixed<String>>,
    item: Option<Fixed<String>>,
}
struct Dust {
    color: Curve<Vec3>,
    scale: Curve,
}
#[derive(Deserialize, Default)]
#[serde(rename_all = "lowercase")]
enum Visibility {
    #[default]
    Normal,
    Force,
}
#[derive(Deserialize, Default)]
#[serde(rename_all = "lowercase")]
enum PointColor {
    #[default]
    Ignore,
    Replace,
}

#[derive(Clone, Copy, Debug)]
pub struct SiteCounts {
    pub peak: usize,
    pub events: usize,
    pub total: usize,
}
impl SiteCounts {
    pub fn within_limits(self) -> bool {
        self.peak <= 16384 && self.events <= 4096 && self.total <= 1_000_000
    }
}
pub struct Effect {
    wakes: Option<Box<component::wake::Plan>>,
    sampling: Option<Box<cadence::isolation::Settings>>,
    sampling_report: Option<Box<cadence::isolation::Report>>,
    // Only sparse temporal overrides from the final repair pass are needed
    // when an author subsequently locks the exact currently visible result.
    sampling_phases: Option<std::sync::Arc<cadence::Frozen>>,
    placements: component::Placements,
    pub ride_plan: ride::Plan,
    finish_pass: Option<Box<stroke::FinishPass>>,
    finish_input: Option<String>,
    light_stage: Option<Box<stroke::palette::light::Stage>>,
    attachments: stroke::flex::Links,
    color_score: stroke::palette::Score,
    rhythm: Option<Box<cadence::Report>>,
    temporal: stroke::TemporalPlan,
    contacts: Option<contact::Plan>,
    focus: Option<focus::Plan>,
    // Focus filtering runs after contact baking. Copy the lens definitions
    // so the earlier, optional multi-view sampler sees the same cameras.
    spatial_lenses: Vec<focus::View>,
    pub parameters: crate::automation::Definitions,
    pub(crate) output: Option<crate::quality::Output>,
    types: std::sync::OnceLock<serde_json::Value>,
    profile: std::sync::OnceLock<Vec<LoadTick>>,
    live_range: std::sync::OnceLock<LifetimeRange>,
    lives: std::sync::OnceLock<Vec<u8>>,
    pub counts: SiteCounts,
    pub(crate) id: String,
    pub(crate) version: String,
    pub(crate) pack_format: u64,
    pub(crate) seed: i32,
    pub(crate) duration: u32,
    pub(crate) looping: bool,
    fields: Vec<emission::Field>,
    parents: Parents,
    emitters: Vec<EmitterIR>,
    offsets: Vec<Vec3>,
    pub closed_path: bool,
}
struct EmitterIR {
    clock: Option<component::Clock>,
    cadence: Option<Box<cadence::Settings>>,
    pulses: Option<cadence::Pulses>,
    repairs: Option<cadence::Repairs>,
    brush_signature: String,
    accents: Option<skeleton::plume::Plan>,
    finish: Option<finish::Layer>,
    parent_surface: Option<String>,
    linked: Vec<String>,
    id: String,
    group: Option<usize>,
    path: Option<trajectory::Path>,
    modulation: Vec<ride::modulation::Frame>,
    instances: Option<ride::Rows>,
    geometry: Geometry,
    placement: Placement,
    schedule: Schedule,
    dust: ParticleIR,
    appearance: Dust,
    stream: Option<emission::Stream>,
    sampling: Sampling,
    relay: emission::formation::RelayPlan,
    secondary: events::Plan,
    profile: std::sync::OnceLock<Vec<LoadTick>>,
}
impl EmitterIR {
    fn baked_rows(&self) -> Option<&ride::Rows> {
        self.instances
            .as_ref()
            .or_else(|| self.path.as_ref().map(|p| &p.frames))
    }
    fn selection(&self, tick: u32) -> Selection {
        if let Some(slots) = self.pulses.as_ref().and_then(|p| p.get(&tick)) {
            return Selection::scheduled(slots, self.placement.copies() as usize);
        }
        self.select_material(tick, true)
    }
    // Physics, contacts, relay and detachment always retain the authored clock.
    fn paints(&self, tick: u32) -> bool {
        self.schedule.hits(tick) || self.pulses.as_ref().is_some_and(|p| p.contains_key(&tick))
    }
    fn select_material(&self, tick: u32, visual: bool) -> Selection {
        if let Some(stroke) = &self.geometry.stroke {
            return stroke.selection(
                tick,
                &self.sampling,
                self.placement.copies() as usize,
                visual,
            );
        }
        self.sampling.select(
            tick,
            self.geometry.samples.len(),
            self.placement.copies() as usize,
        )
    }
}
#[derive(Clone, Copy, Serialize, Debug, PartialEq)]
pub struct ParticleIR {
    #[serde(skip_serializing_if = "crate::style::Role::auto")]
    pub role: crate::style::Role,
    pub kind: Kind,
    #[serde(skip_serializing_if = "Params::plain")]
    pub params: Params,
    pub color: Vec3,
    pub scale: f64,
    pub count: u32,
    pub delta: Vec3,
    pub speed: f64,
    pub force: bool,
}
impl ParticleIR {
    /// Conservative lifetime used before expanding candidate births in previews.
    pub fn max_age(self) -> u8 {
        crate::budget::Demand::from(self).max_age()
    }
}
/// Protection takes precedence even on a released surface particle. Both
/// flags leave the low material indices intact for density sampling.
pub const PROTECTED_INDEX: u32 = 1 << 30;
/// Released surface material otherwise has lower priority than the source.
pub const RELEASE_INDEX: u32 = 1 << 31;
/// Secondary event samples (including instanced Patterns).
pub const CHILD_INDEX: u32 = RELEASE_INDEX | (1 << 28);
#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct Site<'a> {
    pub emitter: &'a str,
    pub index: u32,
    pub position: Vec3,
    pub dust: ParticleIR,
}
/// Surviving source sites count toward cadence even when a contact owns
/// their pose or appearance. Only untouched sites can move within a stroke.
#[derive(Clone, Copy)]
struct MaterialSlot {
    ordinal: usize,
    edited: bool,
}
pub(crate) fn valid_id(s: &str) -> bool {
    (1..=48).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}
impl Emitter {
    fn lower(self, duration: u32, seed: i32, group: Option<usize>) -> Result<EmitterIR> {
        match self.schedule {
            Schedule::Once { at_tick } => {
                ensure!(at_tick < duration, "schedule.at_tick out of range")
            }
            Schedule::Repeating {
                start_tick,
                end_tick,
                interval_ticks,
            } => ensure!(
                start_tick < end_tick && end_tick <= duration && interval_ticks > 0,
                "invalid schedule"
            ),
        }
        if let Some(settings) = &self.cadence {
            settings.validate(duration)?;
        }
        let out = self.output;
        let kind = Kind::find(&out.particle)
            .with_context(|| format!("unsupported_particle: {}", out.particle))?;
        let tf = self.transform;
        tf.validate(duration)?;
        ensure!(valid_vec(out.delta.r#const), "delta too large");
        let ratio = |x: f64| (0.0..=1.0).contains(&x);
        self.density.validate(duration, "density", ratio)?;
        self.reveal.validate(duration, "reveal", ratio)?;
        let cfg = out.config.unwrap_or_default();
        ensure!(
            kind.tint() == cfg.color.is_some()
                && kind.dust() == cfg.scale.is_some()
                && (kind == Kind::Transition) == cfg.to_color.is_some()
                && (kind == Kind::Block) == cfg.block_state.is_some()
                && (kind == Kind::Item) == cfg.item.is_some()
                && (matches!(kind, Kind::Entity | Kind::Flash) || cfg.alpha.is_none()),
            "粒子 {} 的参数不匹配",
            kind.id()
        );
        ensure!(
            kind.tint() || matches!(out.point_color, PointColor::Ignore),
            "此粒子不支持点颜色"
        );
        let params = if let Some(c) = cfg.to_color {
            ensure!(c.r#const.into_iter().all(ratio), "to_color 超出范围");
            Params::Transition(c.r#const)
        } else if matches!(kind, Kind::Entity | Kind::Flash) {
            let a = cfg.alpha.map_or(1., |v| v.r#const);
            ensure!(ratio(a), "alpha 超出范围");
            Params::Alpha(a)
        } else if let Some(resource) = cfg.item.or(cfg.block_state) {
            let id = kind
                .resources()
                .iter()
                .copied()
                .find(|id| *id == resource.r#const)
                .context("未验证的方块或物品")?;
            Params::Resource(id)
        } else {
            Params::Plain
        };
        let config = Dust {
            color: cfg.color.unwrap_or_else(|| Curve::constant(kind.rgb())),
            scale: cfg.scale.unwrap_or_else(|| Curve::constant(1.)),
        };
        config
            .color
            .validate(duration, "output.config.color", |v| {
                v.into_iter().all(ratio)
            })?;
        config
            .scale
            .validate(duration, "output.config.scale", |x| {
                (0.01..=4.0).contains(&x)
            })?;
        let dust = ParticleIR {
            role: self.role,
            kind,
            params,
            color: config.color.at(0),
            scale: config.scale.at(0),
            count: out.count.r#const,
            speed: out.speed.r#const,
            force: matches!(out.visibility, Visibility::Force),
            delta: out.delta.r#const,
        };
        ensure!(
            (0.0..=1_000_000.).contains(&dust.speed),
            "output.speed out of range"
        );
        ensure!(dust.count <= i32::MAX as u32, "output.count out of range");
        let placement = Placement::new(tf, self.modifiers, duration)?;
        let stream = self.id.bytes().fold(seed as u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        let parent_surface = if let Source::Generator { kind, settings } = &self.source
            && kind == "surface_stream"
        {
            let id = settings["parent"].as_str().context("发射器缺少来源曲面")?;
            ensure!(
                valid_id(id)
                    && settings.as_object().is_some_and(|o| o.len() == 1)
                    && self.copies.is_empty()
                    && self.emission.is_some(),
                "发射器需要单一来源曲面和发射设置"
            );
            Some(id.to_owned())
        } else {
            None
        };
        let brush_signature = vision::signature(&self.source);
        let (source, path) = trajectory::extract(self.source, duration)?;
        ensure!(
            path.is_none() || matches!(out.point_color, PointColor::Ignore),
            "轨迹使用空间渐变"
        );
        let mut geometry = source
            .lower(
                stream,
                duration,
                matches!(out.point_color, PointColor::Replace),
            )
            .context("source")?;
        ensure!(
            kind.tint()
                || geometry
                    .surface
                    .as_ref()
                    .is_none_or(|s| s.settings.paint.is_empty()),
            "该粒子不支持绘色，请切换到支持颜色的粒子"
        );
        if geometry.skeleton.is_some() || geometry.stroke.is_some() {
            ensure!(
                kind == Kind::Dust && dust.count == 1,
                "骨架点线或笔触需要单点彩尘"
            );
        }
        if let Some(refine) = self.refine {
            refine.validate(duration)?;
            let pen = geometry
                .stroke
                .as_mut()
                .context("外观精修只能应用在笔触上")?;
            pen.refine = Some(refine);
        }
        if geometry.spray {
            ensure!(
                dust.count > 0 && dust.delta.iter().all(|v| *v >= 0.),
                "spray requires positive count and nonnegative deviations"
            );
        } else if let Some(gravity) = geometry.gravity {
            ensure!(
                dust.delta == [0.; 3]
                    && dust.speed == 0.
                    && if !kind.dust() {
                        dust.count == 0 && gravity == 0.
                    } else {
                        dust.count == 1
                    },
                "burst owns velocity, use native count 0 or dust count 1"
            );
        }
        if matches!(self.reveal, Curve::Constant(Fixed { r#const: 1. }))
            && matches!(self.density, Curve::Constant(Fixed { r#const: 1. }))
        {
            geometry.order.clear();
        }
        ensure!(
            geometry.samples.len() * placement.copies() as usize <= 16384,
            "阵列展开后单层不能超过 16384 个发射点"
        );
        if let Some(f) = self.finish {
            f.validate()?;
        }
        let mut ir = EmitterIR {
            clock: None,
            cadence: self.cadence,
            pulses: None,
            repairs: None,
            brush_signature: if geometry.stroke.is_some() {
                // Preserve painted arc addresses across changes in point budget.
                format!("arc.v1.{}", placement.copies())
            } else {
                format!(
                    "{brush_signature}.{}.{}",
                    geometry.samples.len(),
                    placement.copies()
                )
            },
            accents: None,
            finish: self.finish,
            parent_surface,
            linked: self.copies.into_iter().map(|c| c.id).collect(),
            path,
            modulation: vec![],
            instances: None,
            stream: None,
            relay: Default::default(),
            secondary: Default::default(),
            profile: Default::default(),
            group,
            placement,
            id: self.id,
            geometry,
            schedule: self.schedule,
            dust,
            appearance: config,
            sampling: Sampling {
                density: self.density,
                reveal: self.reveal,
                mode: self.reveal_mode,
            },
        };
        if let Some(emission) = self.emission {
            ir.setup(emission, stream, duration)?;
        }
        Ok(ir)
    }
}

impl Effect {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::parse_document(bytes, false)
    }
    fn parse_document(bytes: &[u8], keep_phases: bool) -> Result<Self> {
        let (original, flight) = Self::evaluate(bytes, None)?;
        let mut effect = if original.emitters.iter().any(|e| e.adaptive()) {
            cadence::compile(bytes, original, flight)?
        } else {
            original
        };
        if !keep_phases {
            effect.sampling_phases = None;
        }
        // Lock after temporal, contact, focus and cadence decisions. Never
        // feed a locked change back to a motion or exposure optimizer.
        if effect.emitters.iter().any(|e| e.geometry.stroke.is_some()) {
            effect.finish_input = Some(crate::pack::hash(bytes));
            effect.prepare_refine(None)?;
        }
        effect.prepare_light_stage()?;
        component::world_hits(&effect.placements, &mut effect.ride_plan);
        effect.check_sampling()?;
        if effect.wakes.take().is_some() {
            effect.wakes = Some(Box::new(component::wake::Plan::bake(
                &serde_json::from_slice(bytes)?,
                &effect,
            )?));
            effect.types.take();
            effect.profile.take();
            effect.live_range.take();
            effect.lives.take();
            // The allocator caps the new granule size to the donor. Cadence
            // must publish the delivered lifetime, not the pre-contact cost.
            if let Some(mut rhythm) = effect.rhythm.take() {
                rhythm.after = cadence::Budget::measure(&effect)?;
                effect.rhythm = Some(rhythm);
            }
        }
        Ok(effect)
    }
    fn evaluate(
        bytes: &[u8],
        plan: Option<&cadence::Plan>,
    ) -> Result<(Self, component::Placements)> {
        let mut doc: Document =
            serde_json::from_slice(bytes).context("invalid or unsupported Schema 1 document")?;
        let wants_wakes = doc.components.iter().any(|c| {
            c.get("wakes")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|rules| !rules.is_empty())
        });
        let mut placements = component::Placements::new();
        let mut clocks = component::Clocks::new();
        if !doc.components.is_empty() {
            let (expanded, map, times) = component::expand(serde_json::from_slice(bytes)?)?;
            clocks = times;
            doc = serde_json::from_value(expanded).context("组件展开后无法解析")?;
            for track in &mut doc.modulators {
                for b in &mut track.bindings {
                    if b.position.is_none() {
                        b.placement = b
                            .layer
                            .as_ref()
                            .or(b.ride.as_ref())
                            .or(b.clip.as_ref())
                            .and_then(|id| map.get(id))
                            .cloned();
                    }
                }
            }
            placements = map;
        }
        ensure!(
            doc.format == "mc-particle-effect" && doc.schema_version == 1,
            "unsupported_schema"
        );
        let profiles: serde_json::Value =
            serde_json::from_str(include_str!("../data/versions.json"))?;
        let profile = &profiles[&doc.minecraft_version];
        ensure!(
            profile["mcfx_backend"] == "baked-v1",
            "unsupported_version: {}",
            doc.minecraft_version
        );
        let pack_format = profile["data_format"]
            .as_u64()
            .context("missing data_format")?;
        ensure!(valid_id(&doc.id) && doc.seed >= 0, "invalid id or seed");
        crate::automation::validate(&doc.parameters)?;
        let duration = doc.timeline.duration_ticks;
        ensure!(
            (1..=72000).contains(&duration),
            "timeline.duration_ticks must be 1..72000"
        );
        ensure!(
            (1..=128).contains(&doc.emitters.len()),
            "expected 1..128 emitters"
        );
        let mut movement = ride::prepare(&mut doc, &clocks)?;
        // Response playback is bound to the re-evaluated world contact, so
        // applying a second time shift would delay it twice.
        for event in &doc.responses {
            clocks.remove(&event.target);
        }
        if let Some(ref p) = doc.focus {
            for c in &p.cues {
                ensure!(
                    doc.emitters.iter().any(|e| e.id == c.emitter),
                    "焦点引用的图层不存在 {}",
                    c.emitter
                );
            }
        }
        doc.color_score.validate(duration)?;
        if let Some(light) = &doc.color_score.lighting {
            light.check_targets(doc.emitters.iter().filter_map(|e| {
                (light.unified
                    || matches!(&e.source,Source::Generator{kind,..} if kind=="ink_stroke"))
                .then_some(e.id.as_str())
            }))?;
        }
        for layer in &doc.emitters {
            if let Some(track) = layer.refine.as_ref().and_then(|r| r.color.as_ref()) {
                track.validate(&doc.color_score, duration)?;
            }
        }
        let motion_assets = std::mem::take(&mut doc.stroke_motions);
        let mut gestures = stroke::motion::Bank::new(&motion_assets)?;
        let mut links = stroke::flex::resolve(&mut doc.emitters, duration, &mut gestures)?;
        let mut mounted = std::collections::HashMap::new();
        let mut rig_work = 80_000_000usize;
        let mut rig_samples = 1_000_000usize;
        let mut stroke_work = 40_000_000usize;
        for layer in &doc.emitters {
            if let Source::Generator { kind, settings } = &layer.source
                && (kind == "skeleton" || kind == "ink_stroke")
            {
                let (rig, n) = if kind == "ink_stroke" {
                    let pen: stroke::Stroke = serde_json::from_value(settings.clone())?;
                    pen.validate(duration)?;
                    stroke_work = stroke_work
                        .checked_sub(pen.count * duration as usize)
                        .context("笔触计算量过大，请减少采样或时长")?;
                    let Some(rig) = pen.rig else { continue };
                    (*rig, pen.count)
                } else {
                    let rig: skeleton::Skeleton = serde_json::from_value(settings.clone())?;
                    rig.validate(duration)?;
                    let n = rig.count();
                    (rig, n)
                };
                if let Some(p) = &rig.plume {
                    rig_work = rig_work
                        .checked_sub(p.work(n, duration))
                        .context("随动特效计算量过大，请减少轨道或时长")?;
                }
                let cost = duration as usize
                    * (n * n
                        + rig.joints.len() * (1 + rig.actions.len())
                        + rig
                            .performance
                            .as_ref()
                            .map_or(0, |p| p.cost(rig.joints.len())));
                rig_work = rig_work
                    .checked_sub(cost)
                    .context("骨架投影计算量过大，请减少采样或时长")?;
                rig_samples = rig_samples
                    .checked_sub(duration as usize * (n + rig.joints.len()))
                    .context("骨架采样超过一百万")?;
                if let Some(p) = &rig.plume {
                    for a in &p.tracks {
                        if let Some(child) = a.instance.as_ref().and_then(|x| x.pattern.as_ref()) {
                            ensure!(
                                !child.linked || child.source["id"] != doc.id,
                                "挂点不能关联所属作品"
                            );
                        }
                    }
                    let patterns = p.capture_patterns()?;
                    mounted.insert(layer.id.clone(), (rig, patterns));
                }
            }
            if let Source::Generator { kind, settings } = &layer.source
                && kind == "surface"
            {
                ensure!(
                    settings["paint"]
                        .as_array()
                        .is_none_or(|paint| paint.iter().all(|coat| coat.get("span").is_none())),
                    "跨面区间由纹路计算，请在 routes 中编辑"
                );
            }
        }
        let mut joints = rig::resolve(bytes, &mut doc.emitters, duration)?;
        events::clip::prepare(&mut doc)?;
        weave::expand(&mut doc.emitters, &doc.routes, duration)?;
        composition::validate_clips(doc.clips)?;
        let parents = Parents::new(doc.transform, doc.pivot, doc.groups, duration)?;
        emission::validate_fields(&doc.fields, duration)?;
        let closed_path = matches!(&doc.motion, Some(motion::Motion::Orbit { .. }));
        let offsets = doc
            .motion
            .map(|m| m.offsets(duration))
            .transpose()?
            .unwrap_or_default();
        let mut remaining = 1_000_000usize;
        let mut ids = HashSet::new();
        let mut emitters = Vec::new();
        let mut surfaces = std::collections::HashMap::new();
        for layer in &doc.emitters {
            if let Source::Generator { kind, settings } = &layer.source
                && kind == "surface"
            {
                let g = layer
                    .group
                    .as_deref()
                    .map(|id| parents.index(id))
                    .transpose()?;
                surfaces.insert(
                    layer.id.clone(),
                    (
                        layer.enabled && parents.enabled(g),
                        settings["paint"].as_array().map_or(0, Vec::len),
                    ),
                );
            }
        }
        for (i, e) in doc.emitters.into_iter().enumerate() {
            ensure!(
                valid_id(&e.id) && ids.insert(e.id.clone()),
                "emitters[{i}].id invalid or duplicate"
            );
            let group = e
                .group
                .as_deref()
                .map(|id| parents.index(id))
                .transpose()
                .with_context(|| format!("emitters[{i}].group"))?;
            let enabled = e.enabled && parents.enabled(group);
            if let Some(s) = &e.emission {
                s.validate_fields(&doc.fields)?;
            }

            let mut emitter = e
                .lower(duration, doc.seed, group)
                .with_context(|| format!("emitters[{i}]"))?;
            emitter.placement.ride = movement.binding(&emitter.id);
            let enabled = if let Some(id) = &emitter.parent_surface {
                let &(visible, slots) = surfaces
                    .get(id)
                    .with_context(|| format!("找不到来源曲面 {id}"))?;
                emitter.check_parent(slots)?;
                enabled && visible
            } else {
                enabled
            };
            if let Some(joint) = joints.remove(&emitter.id) {
                emitter
                    .geometry
                    .surface
                    .as_mut()
                    .context("缺少接缝曲面")?
                    .joint = Some(joint);
            }
            if enabled {
                emitters.push(emitter);
            }
        }
        stroke::flex::install(
            &mut emitters,
            &parents,
            &mut links,
            duration,
            &gestures,
            &offsets,
        )?;
        for (i, emitter) in emitters.iter_mut().enumerate() {
            let follow = mounted.remove(&emitter.id);
            emitter
                .prepare_dynamics(&doc.fields, duration, &mut remaining)
                .with_context(|| format!("emitters[{i}]"))?;
            if emitter.show_source() {
                emitter
                    .trace(&parents, &offsets, duration, &mut remaining)
                    .with_context(|| format!("emitters[{i}]"))?;
            }
            if let Some((rig, patterns)) = follow {
                emitter.accents = Some(skeleton::plume::plan(
                    &rig,
                    &patterns,
                    emitter,
                    &parents,
                    &offsets,
                    duration,
                    &mut remaining,
                )?);
            }
        }
        ensure!(!emitters.is_empty(), "no enabled emitters");
        emission::plan_surfaces(&mut emitters, &doc.fields, duration, &mut remaining)?;
        movement.render_instances(
            &doc.responses,
            doc.event_budget,
            &mut emitters,
            &parents,
            duration,
            &mut remaining,
        )?;
        for e in &mut emitters {
            if let Some(&timing) = clocks.get(&e.id) {
                ensure!(
                    e.stream.is_none()
                        && e.accents.is_none()
                        && e.baked_rows().is_none()
                        && e.parent_surface.is_none(),
                    "组件 {} 包含独立模拟或脱离轨迹，请单独编排该图层",
                    e.id
                );
                e.clock = Some(
                    component::Clock::new(timing, &e.schedule, duration)
                        .with_context(|| format!("图层 {} 的局部时间", e.id))?,
                );
            }
        }
        movement.ordinary(&mut emitters, duration);
        // Account for coincidences between schedules without expanding particle positions.
        let mut loads = vec![0usize; duration as usize];
        for e in &emitters {
            e.each_tick(duration, |t| e.runs(t, |n, _| loads[t as usize] += n));
        }
        let counts = SiteCounts {
            peak: *loads.iter().max().unwrap(),
            events: loads.iter().filter(|&&n| n > 0).count(),
            total: loads.iter().sum(),
        };
        let mut effect = Self {
            wakes: wants_wakes.then(Box::default),
            sampling: doc.sampling,
            sampling_report: None,
            sampling_phases: None,
            ride_plan: movement,
            placements,
            attachments: links,
            color_score: doc.color_score,
            finish_pass: None,
            finish_input: None,
            light_stage: None,
            rhythm: None,
            temporal: Default::default(),
            contacts: None,
            focus: None,
            spatial_lenses: doc
                .focus
                .as_ref()
                .map(|p| p.views.iter().take(8).cloned().collect())
                .unwrap_or_default(),
            counts,
            output: None,
            types: Default::default(),
            profile: Default::default(),
            live_range: Default::default(),
            lives: Default::default(),
            parameters: doc.parameters,
            fields: doc.fields,
            parents,
            id: doc.id,
            version: doc.minecraft_version,
            pack_format,
            seed: doc.seed,
            duration,
            looping: doc.timeline.r#loop,
            closed_path,
            offsets,
            emitters,
        };
        effect.prepare_formations()?;
        effect.prepare_stays(&mut loads)?;
        effect.prepare_events(&mut loads)?;
        let replay = effect.sampling_plan(plan)?;
        let plan = replay.as_ref().or(plan);
        if let Some(plan) = plan {
            effect.install_cadence(plan, &mut loads);
            if !plan.frozen.is_empty() {
                effect.sampling_phases = Some(plan.frozen.clone());
            }
        }
        if let Some(p) = doc.contacts {
            effect.prepare_contacts(p)?;
        }
        if doc.focus.is_some() || doc.vision.is_some() {
            effect.prepare_focus(doc.focus, doc.vision)?;
        }
        let flight = cadence::rest_layout(&mut effect);
        effect.prepare_temporal(plan.map(|p| p.frozen.as_ref()))?;
        Ok((effect, flight))
    }
    /// Maximum possible lifetime for a birth at each tick. Rendering can skip
    /// inactive ticks and expired batches before expanding any site coordinates.
    pub fn lifetimes(&self) -> &[u8] {
        self.lives.get_or_init(|| {
            let mut lives = vec![0; self.duration as usize];
            if let Some(plan) = &self.wakes
                && !plan.costs.is_empty()
            {
                for (_, t, d) in plan.costs.values().flatten() {
                    lives[*t as usize] = d.max_age().max(lives[*t as usize]);
                }
                return lives;
            }
            if let Some(pass) = &self.finish_pass {
                for (_, t, d) in pass.costs.values().flatten() {
                    lives[*t as usize] = d.max_age().max(lives[*t as usize]);
                }
                return lives;
            }
            if let Some(plan) = &self.focus {
                for (_, t, d) in plan.costs.values().flatten() {
                    lives[*t as usize] = d.max_age().max(lives[*t as usize]);
                }
                return lives;
            }
            if let Some(plan) = &self.contacts {
                for (n, row) in plan.rows.iter().enumerate() {
                    lives[n] = row.iter().map(|d| d.dust.max_age()).max().unwrap_or(0);
                }
                return lives;
            }
            for e in &self.emitters {
                e.each_tick(self.duration, |t| {
                    e.runs(t, |n, d| {
                        if n == 0 {
                            return;
                        }
                        let life = d.max_age();
                        let x = &mut lives[t as usize];
                        *x = life.max(*x);
                    })
                });
            }
            lives
        })
    }
    /// Non-looping previews can show decay after the last scheduled emission.
    pub fn preview_duration(&self) -> u32 {
        if self.looping {
            return self.duration;
        }
        self.lifetimes()
            .iter()
            .enumerate()
            .fold(self.duration, |d, (t, &life)| {
                d.max(t as u32 + u32::from(life) + 1)
            })
    }
    fn measure(&self, b: &mut crate::budget::Budget, layer: Option<&EmitterIR>) {
        if let Some(costs) = self
            .wakes
            .as_ref()
            .filter(|p| !p.costs.is_empty())
            .map(|p| &p.costs)
            .or_else(|| self.finish_pass.as_ref().map(|p| &p.costs))
            .or_else(|| self.focus.as_ref().map(|p| &p.costs))
        {
            let mut measure = |e: &EmitterIR| {
                if let Some(runs) = costs.get(&e.id) {
                    for &(n, t, d) in runs {
                        b.charge(t, n, d);
                    }
                }
            };
            if let Some(e) = layer {
                measure(e)
            } else {
                self.emitters.iter().for_each(measure)
            }
        } else if let Some(plan) = &self.contacts {
            for (t, row) in plan.rows.iter().enumerate() {
                for d in row {
                    if layer.is_none_or(|e| e.id == self.emitters[d.layer].id) {
                        b.emit(t as u32, 1, d.dust);
                    }
                }
            }
        } else if let Some(e) = layer {
            e.each_tick(self.duration, |t| e.runs(t, |n, d| b.emit(t, n, d)));
        } else {
            for e in &self.emitters {
                e.each_tick(self.duration, |t| e.runs(t, |n, d| b.emit(t, n, d)));
            }
        }
    }
    /// Build on demand and drop with the compiled effect.
    pub fn particles(&self) -> Option<&serde_json::Value> {
        if let Some(out) = &self.output {
            return Some(&out.particles);
        }
        self.source_profile()?;
        Some(self.types.get_or_init(|| {
            let mut b = crate::budget::Budget::new(
                self.duration + if self.looping { 0 } else { 160 },
                self.looping,
            );
            self.measure(&mut b, None);
            b.breakdown()
        }))
    }
    pub fn load_profile(&self) -> Option<&[LoadTick]> {
        if let Some(out) = &self.output {
            return Some(&out.ticks[..self.duration as usize]);
        }
        self.source_profile()
    }
    pub(crate) fn with_tail(&self) -> Result<Vec<LoadTick>> {
        ensure!(self.source_profile().is_some(), "负载超出分析上限");
        let mut b = crate::budget::Budget::new(self.duration + 160, false);
        self.measure(&mut b, None);
        Ok(b.ticks)
    }
    /// Per viewer, before any export quality tier is applied.
    pub fn lifetime_range(&self) -> Option<LifetimeRange> {
        let ticks = self.source_profile()?;
        Some(
            *self
                .live_range
                .get_or_init(|| LifetimeRange::estimate(ticks, self.looping)),
        )
    }
    pub fn source_profile(&self) -> Option<&[LoadTick]> {
        // Keep diagnostics available when geometry exceeds export limits.
        // Bound the number of lifetime convolutions independently of site counts.
        if self
            .emitters
            .iter()
            .map(|e| {
                if e.stream.is_some() || e.clock.is_some() {
                    self.duration as usize
                } else {
                    e.schedule.ticks().len()
                }
            })
            .sum::<usize>()
            > 1_000_000
        {
            return None;
        }
        Some(self.profile.get_or_init(|| {
            let mut b = crate::budget::Budget::new(self.duration, self.looping);
            self.measure(&mut b, None);
            b.ticks
        }))
    }
    /// Lazily cache the requested layer only. Long sparse projects keep the global
    /// chart without allocating duration × layers worth of dense histories.
    pub fn layer_profile(&self, id: &str) -> Option<&[LoadTick]> {
        if let Some(out) = &self.output {
            return out.layers.get(id).map(Vec::as_slice);
        }
        let e = self.emitters.iter().find(|e| e.id == id)?;
        if self.duration as usize * self.emitters.len() > 1_000_000 {
            return None;
        }
        Some(e.profile.get_or_init(|| {
            let mut b = crate::budget::Budget::new(self.duration, self.looping);
            self.measure(&mut b, Some(e));
            b.ticks
        }))
    }
    /// One frame of a Studio row without allocating a combined timeline on every redraw.
    pub fn family_tick(&self, id: &str, t: u32) -> Option<LoadTick> {
        let mut row = *self.layer_profile(id)?.get(t as usize)?;
        let e = self.emitters.iter().find(|e| e.id == id)?;
        for child in &e.linked {
            if let Some(value) = self.layer_profile(child).and_then(|a| a.get(t as usize)) {
                row.add(*value);
            }
        }
        Some(row)
    }
    /// One Studio row owns a source and all of its resolved copies. Sum the
    /// per-queue floating point profiles before rounding the live population.
    pub fn family_profile(&self, id: &str) -> Option<std::borrow::Cow<'_, [LoadTick]>> {
        let mut ticks = std::borrow::Cow::Borrowed(self.layer_profile(id)?);
        let e = self.emitters.iter().find(|e| e.id == id)?;
        for copy in &e.linked {
            let linked = self.layer_profile(copy)?;
            for (a, b) in ticks.to_mut().iter_mut().zip(linked) {
                a.add(*b);
            }
        }
        Some(ticks)
    }
    /// The editor can sample the radius even on a tick without an emission.
    pub fn radius_at(&self, emitter: &str, tick: u32) -> Option<f64> {
        self.emitters
            .iter()
            .find(|r| r.id == emitter && tick < self.duration)
            .and_then(|r| r.geometry.radius.as_ref().map(|c| c.at(tick)))
    }
    /// First copy diagnostics use the identical solved samples as the pack.
    pub fn accents(&self, id: &str, t: u32) -> Option<&skeleton::plume::Report> {
        self.emitters
            .iter()
            .find(|r| r.id == id)?
            .accents
            .as_ref()?
            .reports
            .get(t as usize)
    }
    /// The first copy is the control geometry edited by the viewport.
    pub fn layer_map(&self, id: &str, tick: u32) -> Option<LayerMap> {
        self.emitters
            .iter()
            .find(|e| e.id == id)
            .map(|e| kinematics::world(e, &self.parents, &self.offsets, 0, tick).0)
    }
    /// Highest one-tick demand by emitter, without generating point positions.
    pub fn busiest(&self, tick: u32) -> Option<(&str, u64)> {
        if (self.focus.is_some() || self.contacts.is_some()) && self.output.is_none() {
            return self
                .layer_ids()
                .filter_map(|id| Some((id, self.layer_profile(id)?.get(tick as usize)?.requested)))
                .filter(|(_, n)| *n > 0)
                .max_by_key(|(_, n)| *n);
        }
        if let Some(out) = &self.output {
            return out
                .layers
                .iter()
                .filter_map(|(id, ticks)| Some((id.as_str(), ticks.get(tick as usize)?.requested)))
                .filter(|(_, n)| *n > 0)
                .max_by_key(|(_, n)| *n);
        }
        self.emitters
            .iter()
            .filter(|_| tick < self.duration)
            .map(|e| {
                let mut total = 0;
                e.runs(tick, |n, d| total += n as u64 * u64::from(d.count.max(1)));
                (e.id.as_str(), total)
            })
            .filter(|(_, n)| *n > 0)
            .max_by_key(|(_, n)| *n)
    }
    /// Map from the selected node's parent coordinates into the viewport.
    /// Whole effect has only the path, a group also inherits the whole transform.
    pub fn parent_map(&self, tick: u32, whole: bool, group: Option<&str>) -> Option<LayerMap> {
        if tick >= self.duration {
            return None;
        }
        let parent = if whole {
            LayerMap::identity()
        } else {
            let index = group.map(|id| self.parents.index(id)).transpose().ok()?;
            self.parents.at(index, tick).0
        };
        Some(parent.shift(self.offset(tick)))
    }
    pub fn layer_count(&self, id: &str) -> usize {
        self.emitters.iter().find(|e| e.id == id).map_or(0, |e| {
            if let Some(p) = &e.accents {
                return p.rows.iter().map(Vec::len).max().unwrap_or(0);
            }
            e.baked_rows().map_or_else(
                || e.geometry.samples.len() * e.placement.copies() as usize,
                |rows| rows.values().map(Vec::len).max().unwrap_or(0),
            )
        })
    }
    // Group analytics measure the visible body. A reassigned donor still
    // charges the original layer, but its water ring isn't a moving wing.
    fn body_frame(&self, tick: u32) -> Result<Vec<Site<'_>>> {
        let mut row = self.frame(tick)?;
        if let Some(plan) = &self.wakes {
            let mut skip = vec![false; row.len()];
            for i in plan.indices(tick) {
                if let Some(output) = &self.output {
                    if let Ok(slot) = output.kept[tick as usize].binary_search(&(i as u32)) {
                        skip[slot] = true;
                    }
                } else {
                    skip[i] = true;
                }
            }
            let mut i = 0;
            row.retain(|_| {
                let keep = !skip[i];
                i += 1;
                keep
            });
        }
        Ok(row)
    }
    pub fn frame(&self, tick: u32) -> Result<Vec<Site<'_>>> {
        let mut sites = self.local_frame(tick)?;
        let offset = self.offset(tick);
        for site in &mut sites {
            for (pos, d) in site.position.iter_mut().zip(offset) {
                *pos += d;
            }
        }
        Ok(sites)
    }
    pub fn path(&self) -> &[Vec3] {
        &self.offsets
    }
    pub(crate) fn offset(&self, tick: u32) -> Vec3 {
        self.offsets.get(tick as usize).copied().unwrap_or([0.; 3])
    }
    pub(crate) fn layer_ids(&self) -> impl ExactSizeIterator<Item = &str> {
        self.emitters.iter().map(|e| e.id.as_str())
    }
    pub(crate) fn local_frame(&self, tick: u32) -> Result<Vec<Site<'_>>> {
        let mut raw = self.raw_frame(tick, self.output.is_some())?;
        if let Some(out) = &self.output {
            crate::quality::retain(&mut raw, &out.kept[tick as usize]);
        }
        Ok(raw)
    }
    pub(crate) fn raw_frame(&self, tick: u32, optimized: bool) -> Result<Vec<Site<'_>>> {
        let mut raw = self.source_frame(tick, optimized)?;
        if let Some(plan) = &self.focus {
            plan.apply(tick, &mut raw, optimized);
        }
        self.temporal.apply(tick, &mut raw, false);
        if let Some(pass) = &self.finish_pass {
            pass.apply(tick, &mut raw);
        }
        self.apply_light_stage(tick, &mut raw);
        if let Some(plan) = &self.wakes {
            plan.apply(tick, &mut raw);
        }
        Ok(raw)
    }
    fn source_frame(&self, tick: u32, optimized: bool) -> Result<Vec<Site<'_>>> {
        if let Some(plan) = &self.contacts {
            return Ok(plan
                .rows
                .get(tick as usize)
                .context("tick outside timeline")?
                .iter()
                .map(|d| Site {
                    emitter: &self.emitters[d.layer].id,
                    index: d.index,
                    position: d.position,
                    dust: d.dust,
                })
                .collect());
        }
        self.base_frame(tick, optimized, None, &[], &[], None)
    }
    /// Source ordinals that survived contacts and can be matched after focus
    /// grading. Detached trails and event children may reuse a material index.
    fn material_frame(&self, t: u32) -> Result<(Vec<Site<'_>>, Vec<MaterialSlot>)> {
        if let Some(contact) = &self.contacts {
            let Some(ordinals) = contact.material.get(&t) else {
                return Ok((vec![], vec![]));
            };
            return Ok((self.raw_frame(t, true)?, ordinals.clone()));
        }
        let mut direct = vec![];
        let mut frame = self.base_frame(t, true, None, &[], &[], Some(&mut direct))?;
        if let Some(focus) = &self.focus {
            focus.apply(t, &mut frame, true)
        }
        Ok((frame, direct))
    }
    fn base_frame(
        &self,
        tick: u32,
        optimized: bool,
        changes: Option<&contact::Changes>,
        takeover: &[usize],
        hidden: &[usize],
        mut material: Option<&mut Vec<MaterialSlot>>,
    ) -> Result<Vec<Site<'_>>> {
        let limit = if optimized { 65536 } else { 16384 };
        ensure!(tick < self.duration, "tick outside timeline");
        let offset = self.offset(tick);
        let mut sites = Vec::new();
        for (layer, r) in self.emitters.iter().enumerate() {
            // Apply only to material sites, never detached particles that
            // carry the same source index (e.g. trail history).
            let change = |site: &Site<'_>| {
                changes.and_then(|edits| {
                    edits.get(&(layer, (site.index & !PROTECTED_INDEX) as usize, tick))
                })
            };
            let from = sites.len();
            if !takeover.contains(&layer) {
                self.stream_sites(r, tick, &mut sites, limit)?;
            }
            r.relay.append(&r.id, tick, offset, &mut sites, limit)?;
            if let Some(f) = r.finish {
                for s in &mut sites[from..] {
                    s.dust = f.paint(s.dust);
                }
            }
            r.secondary.append(&r.id, tick, offset, &mut sites, limit)?;
            if let Some(plan) = &r.accents {
                let row = &plan.rows[tick as usize];
                ensure!(sites.len() + row.len() <= limit, "随动特效超过本刻发射上限");
                for d in row {
                    let mut site = Site {
                        emitter: &r.id,
                        index: d.index,
                        position: kinematics::delta(d.position, offset),
                        dust: r.finish.map_or(d.dust, |f| f.paint(d.dust)),
                    };
                    if let Some(c) = change(&site)
                        && !c.apply(&mut site, offset)?
                    {
                        continue;
                    }
                    sites.push(site);
                }
                continue;
            }
            if let Some(rows) = r.baked_rows() {
                if let Some(frame) = rows.get(&tick) {
                    ensure!(sites.len() + frame.len() <= limit, "本刻总发射点超过上限");
                    sites.extend(frame.iter().enumerate().map(|(i, p)| Site {
                        emitter: &r.id,
                        index: i as u32,
                        position: p.position,
                        dust: r.finish.map_or(p.dust, |f| f.paint(p.dust)),
                    }));
                }
                continue;
            }
            let world = tick;
            let tick = if let Some(c) = &r.clock {
                let Some(local) = c.at(world) else { continue };
                local
            } else {
                tick
            };
            if hidden.contains(&layer) || !r.show_source() || !r.paints(tick) {
                continue;
            }
            let len = r.geometry.samples.len();
            let selection = r.selection(tick);
            if selection.total == 0 {
                continue;
            }
            ensure!(
                sites.len() + selection.total - r.relay.given(tick) <= limit,
                "tick {tick} 的总发射点数超过 {limit}，请减少份数或采样点"
            );
            let transform = r
                .placement
                .at_world(tick, world, self.parents.at(r.group, world));
            let appearance = ParticleIR {
                color: r.appearance.color.at(tick),
                scale: r.appearance.scale.at(tick),
                ..r.dust
            };
            let mut skip = r.relay.skip(tick, selection.total);
            let from = sites.len();
            for copy in 0..r.placement.copies() {
                let (map, rotation) = transform.map(copy);
                let mut dust = appearance;
                if dust.count == 0 {
                    dust.delta = rotation.point(dust.delta);
                }
                for slot in selection.indices(copy as usize) {
                    if skip() {
                        continue;
                    }
                    let index = r.geometry.order.get(slot).copied().unwrap_or(slot);
                    let p = &r.geometry.samples[index];
                    if r.geometry.gravity.is_some() && !dust.kind.dust() && dust.count == 0 {
                        dust.delta = rotation.point(p.radial);
                        dust.speed = 1.;
                    }
                    let repair = r
                        .repairs
                        .as_ref()
                        .and_then(|m| m.get(&(tick, index)))
                        .copied();
                    let local = if let (Some(s), Some(pen)) = (repair, &r.geometry.stroke) {
                        pen.point_at(tick, index, &r.geometry.samples, s)
                    } else {
                        r.local_point(tick, index)
                    };
                    let position = map.point(local);
                    ensure!(
                        position
                            .iter()
                            .zip(offset)
                            .all(|(v, d)| v.abs() <= 30_000_000. && (v + d).abs() <= 30_000_000.),
                        "{}: position out of range",
                        r.id
                    );
                    let mut index_id = copy * len as u32 + index as u32;
                    let mut dust = dust;
                    if let Some(sk) = &r.geometry.skeleton {
                        dust.scale = (dust.scale * sk.size[index]).clamp(0.01, 4.);
                        if sk.frames[tick as usize].keep[index] {
                            index_id |= PROTECTED_INDEX;
                        }
                    }
                    let mut site = Site {
                        emitter: &r.id,
                        index: index_id,
                        position,
                        dust: ParticleIR {
                            color: p.color.unwrap_or_else(|| {
                                r.geometry
                                    .surface
                                    .as_ref()
                                    .filter(|_| dust.kind.tint())
                                    .map_or(dust.color, |s| s.color_at(tick, index, dust.color))
                            }),
                            ..dust
                        },
                    };
                    if let Some(stroke) = &r.geometry.stroke
                        && stroke.appearance_at(tick, index, &mut site.dust, repair)
                    {
                        site.index |= PROTECTED_INDEX;
                    }
                    let edit = change(&site);
                    if let Some(c) = edit
                        && !c.apply(&mut site, offset)?
                    {
                        continue;
                    }
                    if let Some(ids) = material.as_mut()
                        && (r.adaptive() || r.geometry.stroke.is_some())
                    {
                        ids.push(MaterialSlot {
                            ordinal: sites.len(),
                            edited: edit.is_some() || repair.is_some(),
                        });
                    }
                    sites.push(site);
                }
            }
            if let Some(f) = r.finish {
                for s in &mut sites[from..] {
                    s.dust = f.paint(s.dust);
                }
            }
        }
        if !self.ride_plan.modulators.is_empty() {
            // Stream, baked and plain emitters all pass through here. Event
            // instances were modulated individually before merging their rows.
            let mut layers = self.emitters.iter();
            for group in sites.chunk_by_mut(|a, b| a.emitter == b.emitter) {
                let Some(layer) = layers.find(|e| e.id == group[0].emitter) else {
                    break;
                };
                if let Some(f) = layer.modulation.get(tick as usize) {
                    for s in group {
                        s.position = f.point(s.position);
                        ensure!(valid_vec(s.position), "调制后图层坐标越界");
                        s.dust = f.paint(s.dust);
                    }
                }
            }
        }
        component::apply(&self.placements, tick, &mut sites)?;
        Ok(sites)
    }
}
