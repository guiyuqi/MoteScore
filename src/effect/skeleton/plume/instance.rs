//! Shared pose integration for single and repeating Pattern instances. The source clock
//! starts on mount, crosses the release fence once and never consults LOD.
use super::*;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    Speed,
    Acceleration,
    Spin,
    Turn,
    Bend,
    Height,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Output {
    Light,
    Size,
    Grain,
    Tail,
    Density,
    Rate,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub input: Input,
    pub output: Output,
    pub range: [f64; 2],
    /// Three ordinates at 0, knee and 1. Linear segments, clamped endpoints.
    pub knee: f64,
    pub values: Vec3,
}
impl Default for Response {
    fn default() -> Self {
        Self {
            input: Input::Speed,
            output: Output::Light,
            range: [0., 0.3],
            knee: 0.5,
            values: [0.45, 0.9, 1.4],
        }
    }
}
impl Response {
    pub fn eval(&self, raw: f64) -> f64 {
        let x = ((raw - self.range[0]) / (self.range[1] - self.range[0])).clamp(0., 1.);
        let [l, m, r] = self.values;
        if x < self.knee {
            l + (m - l) * x / self.knee
        } else {
            m + (r - m) * (x - self.knee) / (1. - self.knee)
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    pub linked: bool,
    pub source: serde_json::Value,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Instance {
    pub pattern: Option<Pattern>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<Stream>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physics: Option<Program>,
    /// First permitted trigger on the parent clock. None means stay attached.
    pub depart: Option<u32>,
    pub charge: u32,
    pub fade_ticks: u32,
    pub trail: u32,
    pub burst: u32,
    pub angles: Vec3,
    pub size: f64,
    pub flip: bool,
    pub rate: f64,
    pub phase: u32,
    pub wind: Vec3,
    pub tumble: Vec3,
    pub sway: f64,
    pub bindings: Vec<Response>,
}
impl Default for Instance {
    fn default() -> Self {
        Self {
            pattern: None,
            stream: None,
            physics: None,
            depart: None,
            charge: 8,
            fade_ticks: 10,
            trail: 0,
            burst: 0,
            angles: [0.; 3],
            size: 1.,
            flip: false,
            rate: 1.,
            phase: 0,
            wind: [0.; 3],
            tumble: [0.; 3],
            sway: 0.,
            bindings: vec![],
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct InstancePose {
    pub motion: physics::Reading,
    pub center: Vec3,
    pub source_tick: u32,
    pub released: Option<u32>,
    pub size: f64,
    pub light: f64,
    pub grain: f64,
    pub density: f64,
    pub trail: usize,
    pub visible: bool,
    pub axes: LayerMap,
    pub progress: f64,
    pub bend: f64,
}
impl Instance {
    pub(super) fn check(&self, track: &Track, d: u32) -> Result<()> {
        ensure!(
            track.mode == Follow::Locked
                && track.motif.is_none()
                && self
                    .depart
                    .is_none_or(|v| v >= track.start && v < track.end.unwrap_or(d))
                && self.charge <= 72000
                && self.fade_ticks <= 128
                && self.trail <= 24
                && self.burst <= 16
                && self.angles.iter().all(|k| k.abs() <= 3600.)
                && (0.001..=64.).contains(&self.size)
                && (0.0..=16.).contains(&self.rate)
                && self.phase < 72000
                && self.wind.iter().all(|k| k.abs() <= 4.)
                && self.tumble.iter().all(|k| k.abs() <= 360.)
                && self.sway.abs() <= 32.
                && self.bindings.len() <= 6,
            "随动实例参数或脱离刻无效"
        );
        if let Some(r) = &self.stream {
            r.check(self, d)?;
        }
        for (i, c) in self.bindings.iter().enumerate() {
            ensure!(
                c.range.iter().all(|v| v.abs() <= 1e6)
                    && c.range[1] - c.range[0] >= 1e-6
                    && (0.01..=0.99).contains(&c.knee)
                    && c.values.iter().all(|v| (0.0..=4.).contains(v))
                    && !self.bindings[..i].iter().any(|v| v.output == c.output),
                "联动需要递增区间，每个输出只能绑定一次"
            );
        }
        Ok(())
    }
    pub fn capture(&self, quota: usize) -> Result<Motif> {
        if let Some(p) = &self.pattern {
            let v = &p.source;
            ensure!(
                !crate::effect::contact::independent::has_events(v),
                "子图案不能嵌套独立粒子事件"
            );
            for e in v["emitters"].as_array().context("源图案没有图层")? {
                ensure!(
                    e.pointer("/source/settings/plume")
                        .is_none_or(|x| x.is_null())
                        && e.pointer("/emission/events/rules")
                            .and_then(|v| v.as_array())
                            .is_none_or(|rules| rules.iter().all(|r| r.get("pattern").is_none())),
                    "挂载图案不能继续挂载或生成子图案，请先解除嵌套"
                );
            }
            let bytes = serde_json::to_vec(v)?;
            ensure!(bytes.len() <= 1_000_000, "单个随动图案源超过 1 MB");
            Motif::capture(&bytes, quota)
        } else {
            Ok(Motif {
                id: "dot".into(),
                frames: vec![vec![([0.; 3], [1.; 3], 1.)]],
            })
        }
    }
    pub fn value(input: Input, m: &MotionSample, bend: f64) -> f64 {
        match input {
            Input::Speed => m.speed(),
            Input::Acceleration => kinematics::norm(m.acceleration),
            Input::Turn => m.turn,
            Input::Spin => m.spin,
            Input::Height => m.position[1],
            Input::Bend => bend,
        }
    }
    pub(super) fn bend(a: &Track, s: &Skeleton, f: &Frame) -> f64 {
        let j = *a.route.last().unwrap();
        let joint = if a.points { s.points[j].joint } else { j };
        let Some(p) = s.joints[joint].parent else {
            return 0.;
        };
        let Some(q) = s.joints[p].parent else {
            return 0.;
        };
        kinematics::angle(
            sub(f.pivots[joint], f.pivots[p]),
            sub(f.pivots[p], f.pivots[q]),
        )
    }
    pub(super) fn pose(
        &self,
        a: &Track,
        t: u32,
        sample: &MotionSample,
        trace: &[Signal],
        bend: f64,
        frames: usize,
    ) -> InstancePose {
        let last = trace.last().and_then(|r| r.pose);
        let fired = self
            .depart
            .is_some_and(|start| t >= start && a.fires(t, sample, trace.last().map(|s| &s.sample)));
        let released = last.and_then(|r| r.released).or_else(|| fired.then_some(t));
        let age = released.map_or(0, |r| t - r);
        let birth = if age == 0 {
            sample
        } else {
            &trace[released.unwrap() as usize].sample
        };
        // Freeze the driving joint's readings on departure. Source time continues.
        let frozen = if age > 0 {
            trace[released.unwrap() as usize].pose.unwrap().bend
        } else {
            bend
        };
        self.evaluate(
            a,
            t,
            birth,
            released,
            last.map(|p| p.progress),
            frozen,
            frames,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn evaluate(
        &self,
        a: &Track,
        t: u32,
        birth: &MotionSample,
        released: Option<u32>,
        previous: Option<f64>,
        frozen: f64,
        frames: usize,
    ) -> InstancePose {
        let age = released.map_or(0, |r| t - r);
        let k = age as f64;
        let dt = 0.5 * k * k;
        let v = birth.basis.vector(a.vector);
        let wave = libm::sin(k * TAU / a.period as f64);
        let center = std::array::from_fn(|i| {
            birth.position[i]
                + k * (v[i] + birth.velocity[i] * a.inherit)
                + dt * (self.wind[i] - if i == 1 { a.gravity } else { 0. })
                + if i == 0 { self.sway * wave } else { 0. }
        });
        let factor = |target| {
            self.bindings
                .iter()
                .find(|r| r.output == target)
                .map_or(1., |r| r.eval(Self::value(r.input, birth, frozen)))
        };
        let progress = if t <= a.start {
            self.phase as f64
        } else {
            previous.unwrap() + self.rate * factor(Output::Rate)
        };
        let charge = if let Some(at) = self.depart.filter(|_| self.charge > 0) {
            smooth(1. - at.saturating_sub(t).min(self.charge) as f64 / self.charge as f64)
                * libm::exp(-k / 10.)
        } else {
            0.
        };
        let fade = if self.fade_ticks == 0 || released.is_none() {
            1.
        } else {
            smooth((a.life.saturating_sub(age) as f64 / self.fade_ticks.min(a.life) as f64).min(1.))
        };
        let size = self.size * factor(Output::Size) * (1. + charge * 0.18) * (0.4 + 0.6 * fade);
        let angles = std::array::from_fn(|i| self.angles[i] + k * self.tumble[i]);
        let axes = birth
            .basis
            .compose(LayerMap::rotation(angles))
            .resized(size)
            .compose(LayerMap::basis([
                [1., 0., 0.],
                [0., 1., 0.],
                [0., 0., if self.flip { -1. } else { 1. }],
            ]));
        let visible = a.enabled
            && t >= a.start
            && released.map_or_else(|| a.end.is_none_or(|end| t < end), |_| age < a.life);
        InstancePose {
            motion: Default::default(),
            center,
            source_tick: progress.floor() as u32 % frames as u32,
            released,
            axes,
            progress,
            size,
            visible,
            bend: frozen,
            light: factor(Output::Light) * (1. + charge * 0.7) * fade,
            grain: factor(Output::Grain) * (1. + charge * 0.3) * fade,
            density: factor(Output::Density),
            trail: ((self.trail as f64 * factor(Output::Tail)).round() as usize).min(24),
        }
    }
}

impl InstancePose {
    /// The inspector also measures legacy motion and the attached phase.
    /// A departure opens a new clock. Never count the attachment jump as speed.
    pub(super) fn measure(&mut self, previous: Option<Self>) {
        if let Some(last) =
            previous.filter(|p| p.visible && self.visible && p.released == self.released)
        {
            self.motion.velocity = sub(self.center, last.center);
            self.motion.turn =
                crate::effect::kinematics::angle(last.motion.velocity, self.motion.velocity);
        }
    }

    pub(super) fn integrate(
        &mut self,
        solver: &mut Solver,
        program: &Program,
        t: u32,
        life: u32,
        src: &MotionSample,
        zones: &[physics::Zone],
    ) {
        let Some(b) = self.released else { return };
        if !self.visible {
            return;
        }
        solver.step(
            program,
            self.center,
            Step {
                t,
                age: t - b,
                life,
                source: physics::Frame {
                    center: src.position,
                    basis: src.basis,
                },
                shared: zones,
            },
        );
        self.center = solver.center;
        self.axes = solver.oriented(self.axes, program.align);
        self.size *= solver.size;
        self.light *= solver.light;
        self.grain *= solver.size;
        self.motion = solver.reading;
    }
}
