//! Parametric starters. The complete effect, scene and battle documents are
//! ordinary engine inputs. A recipe never needs a special runtime.
use crate::{
    battle::{Battle, Cast, Roster},
    planning::Priority,
    quality::Policy,
    scene::{Library, Scene, Source},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const TITLES: [&str; 7] = [
    "落点",
    "扇形预警",
    "直线预警",
    "命中火花",
    "治疗",
    "冲刺尾迹",
    "冲击波",
];
pub const IDS: [&str; 7] = ["circle", "sector", "lane", "spark", "mend", "dash", "wave"];
pub const COPIES: [usize; 5] = [1, 2, 4, 8, 16];

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub schema_version: u32,
    pub kind: usize,
    pub radius: f64,
    pub width: f64,
    pub angle: u32,
    pub points: u32,
    pub flash: u32,
    pub scale: f64,
    pub color: [f64; 3],
    pub every: u32,
    pub span: u32,
    pub delay: u32,
    pub yaw: i32,
    pub offset: [f64; 3],
    pub copies: usize,
    pub limit: u32,
    pub refill: u32,
    pub minimum: u8,
}

impl Recipe {
    pub fn preset(kind: usize) -> Self {
        let (radius, color, points, span, every) = match kind {
            1 => (3., [1., 0.34, 0.10], 36, 32, 4),
            2 => (4., [1., 0.23, 0.19], 36, 32, 4),
            3 => (1.15, [1., 0.85, 0.41], 18, 8, 1),
            4 => (0.56, [0.23, 1., 0.57], 17, 24, 4),
            5 => (3.6, [0.31, 0.8, 1.], 9, 14, 2),
            6 => (2.7, [0.78, 0.62, 1.], 24, 12, 3),
            _ => (2.5, [1., 0.48, 0.09], 32, 32, 4),
        };
        Self {
            schema_version: 1,
            kind,
            radius,
            color,
            points,
            span,
            every,
            width: 1.6,
            angle: 90,
            flash: 40,
            scale: 0.76,
            delay: 0,
            yaw: 0,
            offset: [0., 0.15, 0.],
            copies: 1,
            limit: 100,
            refill: 40,
            minimum: 0,
        }
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 8192, "作品文件过大");
        let r: Self = serde_json::from_slice(bytes)?;
        r.check()?;
        Ok(r)
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            self.schema_version == 1 && self.kind < TITLES.len() && COPIES.contains(&self.copies),
            "作品类型或版本无效"
        );
        ensure!(
            (0.25..=12.).contains(&self.radius)
                && (0.4..=6.).contains(&self.width)
                && (15..=300).contains(&self.angle)
                && (6..=128).contains(&self.points)
                && (6..=128).contains(&self.flash)
                && (0.2..=3.).contains(&self.scale)
                && self.color.iter().all(|x| (0.0..=1.).contains(x)),
            "形状或颜色无效"
        );
        ensure!(
            (4..=120).contains(&self.span)
                && (1..=12).contains(&self.every)
                && self.delay <= 100
                && (-180..=180).contains(&self.yaw)
                && self.offset.iter().all(|v| v.abs() <= 16.),
            "时间或位置无效"
        );
        ensure!(
            (1..=4096).contains(&self.limit)
                && (1..=self.limit).contains(&self.refill)
                && self.minimum <= 64,
            "预算或保底点数无效"
        );
        Ok(())
    }
    pub fn warning(&self) -> bool {
        self.kind < 3
    }
    pub fn event(&self) -> u32 {
        self.delay + if self.warning() { self.span } else { 0 }
    }
    pub fn end(&self) -> u32 {
        self.delay + self.span + 4
    }
    pub fn spacing(&self) -> f64 {
        (match self.kind {
            1 => self.radius * 2.,
            2 => self
                .radius
                .max(self.width)
                .hypot(self.radius.min(self.width)),
            5 => self.radius + 0.8,
            _ => self.radius * 2.,
        } + 1.)
            .max(3.)
    }
    // Sample the entire perimeter in order, so the contour pass covers the
    // two radial edges as well as the outer arc, even at reduced density.
    fn point(&self, i: u32, n: u32) -> [f64; 3] {
        let u = i as f64 / n as f64;
        let r = self.radius;
        let w = self.width;
        match self.kind {
            1 => {
                let a = (self.angle as f64).to_radians();
                let t = u * (2. + a);
                let theta = (t - 1.).clamp(0., a) - a / 2.;
                let len = r * t.min(1.).min(2. + a - t);
                [len * libm::sin(theta), 0., len * libm::cos(theta)]
            }
            2 => {
                let t = u * 2. * (r + w);
                let x = t.min(w) - (t - w - r).clamp(0., w);
                let z = (t - w).clamp(0., r) - (t - w * 2. - r).max(0.);
                [x - w / 2., 0., z - r / 2.]
            }
            3 => {
                let theta = 2.399963229728653 * i as f64;
                let d = r * (0.52 + 0.48 * (i * 13 % 19) as f64 / 18.);
                [
                    d * libm::cos(theta),
                    d * (0.4 + 0.95 * (i % 4) as f64 / 3.),
                    d * libm::sin(theta),
                ]
            }
            4 => {
                let m = n.div_ceil(2);
                if i < m {
                    [r * (2. * i as f64 / (m - 1) as f64 - 1.), r, 0.]
                } else {
                    [0., 2. * r * (i - m) as f64 / (n - m - 1) as f64, 0.]
                }
            }
            _ => {
                let x = 2. * i as f64 / (n - 1) as f64 - 1.;
                [x * 0.38, 0.05, -x.abs() * 0.42]
            }
        }
    }
    fn layer(&self, hit: bool) -> Value {
        let n = if hit { self.flash } else { self.points };
        let mut src = if matches!(self.kind, 0 | 6) {
            json!({"type":"generator","kind":"ring","settings":{"radius":{"const":self.radius},"count":{"const":n}}})
        } else {
            let coords = (0..n)
                .map(|i| json!({"position":self.point(i,n)}))
                .collect::<Vec<_>>();
            json!({"type":"points","points":coords})
        };
        let start = if hit { self.span } else { 0 };
        let end = if hit { start + 1 } else { self.span };
        let color = if hit { [1., 0.95, 0.8] } else { self.color };
        let size = if hit { self.scale * 1.25 } else { self.scale };
        let mut transform = json!({});
        // Include the last sample at the configured interval.
        let last = ((self.span - 1) / self.every * self.every).max(1);
        let between = |a: Value, b: Value| json!({"keyframes":[{"tick":0,"value":a},{"tick":last,"value":b}]});
        match self.kind {
            3 => transform["scale"] = between(json!([0.1, 0.1, 0.1]), json!([1., 1., 1.])),
            4 => transform["translation"] = between(json!([0., 0., 0.]), json!([0., 1.4, 0.])),
            5 => {
                transform["translation"] = between(
                    json!([0., 0., -self.radius / 2.]),
                    json!([0., 0., self.radius / 2.]),
                )
            }
            6 => src["settings"]["radius"] = between(json!(0.1), json!(self.radius)),
            _ => {}
        }
        json!({"id":if hit{"hit"}else{"edge"},"label":if hit{"命中闪光"}else{TITLES[self.kind]},
             "source":src,"transform":transform,
             "schedule":{"type":"repeating","start_tick":start,"end_tick":end,"interval_ticks":if hit{1}else{self.every}},
             "output":{"particle":"minecraft:dust","config":{"color":{"const":color},"scale":{"const":size}}}})
    }

    pub fn scene(&self) -> Result<(Scene, Library)> {
        self.check()?;
        let id = IDS[self.kind];
        let name = TITLES[self.kind];
        let mut emitters = vec![self.layer(false)];
        let mut hooks = vec![];
        if self.warning() {
            emitters.push(self.layer(true));
            hooks.push(json!({"id":"warn","tick":self.delay}));
        }
        hooks.push(json!({"id":if self.warning(){"hit"}else{"trigger"},"tick":self.event()}));
        let len = self.span + 4;
        let effect = json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8",
            "id":id,"label":name,"timeline":{"duration_ticks":len,"loop":false},"emitters":emitters});
        let source = Source::new(id, serde_json::to_vec_pretty(&effect)?, Policy::default())?;
        let scene = json!({"format":"mc-particle-scene","schema_version":1,"minecraft_version":"1.21.8",
           "id":id,"label":name,"duration_ticks":self.end(),"loop":false,
           "clips":[{"effect":id,"label":name,"lane":1,"start":self.delay,"length":len,"offset":self.offset,
           "rotation_deg":[0,self.yaw,0],"priority":"core"}],"runtime":{"hooks":hooks}});
        let scene = Scene::parse(&serde_json::to_vec(&scene)?)?;
        let lib = Library::from([(id.into(), source.into())]);
        scene.validate(&lib)?;
        Ok((scene, lib))
    }
    pub fn battle(&self, stress: bool) -> Result<(Battle, Roster)> {
        let (scene, lib) = self.scene()?;
        let id = scene.id.clone();
        let count = if stress { self.copies } else { 1 };
        let cols = if count >= 8 { 4 } else { count.min(2) };
        let rows = count / cols;
        let axis = |i: usize, n: usize| (i as f64 - (n - 1) as f64 * 0.5) * self.spacing();
        let mut doc = Battle {
            id: if stress {
                format!("{id}_test")
            } else {
                id.clone()
            },
            label: TITLES[self.kind].into(),
            ..Default::default()
        };
        if stress {
            doc.commands = self.limit;
            doc.requested = self.limit;
            doc.sustain = self.refill;
        }
        for i in 0..count {
            doc.casts.push(Cast {
                scene: id.clone(),
                label: format!("第{}区", i + 1),
                offset: [axis(i % cols, cols), 0., axis(i / cols, rows)],
                static_tier: 4,
                priority: Priority::Core,
                min_points: if stress { self.minimum } else { 0 },
                focus: if self.warning() {
                    Some([self.event() - 4, self.event() + 2])
                } else {
                    None
                },
                ..Default::default()
            });
        }
        Ok((doc, Roster::from([(id, (scene, lib))])))
    }
}
pub fn training() -> Result<(Battle, Roster)> {
    let mut doc = Battle {
        id: "training".into(),
        label: "实战基础特效合集".into(),
        commands: 180,
        requested: 180,
        sustain: 72,
        ..Default::default()
    };
    let mut roster = Roster::new();
    for (i, (x, z)) in [
        (0., -3.),
        (-6., -4.),
        (6., -3.),
        (-6., 3.),
        (-2., 3.),
        (2., 3.),
        (6., 3.),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Recipe::preset(i);
        let (mut b, lib) = r.battle(false)?;
        let mut c = b.casts.remove(0);
        c.label = TITLES[i].into();
        c.offset = [x, 0., z];
        c.min_points = if r.warning() { 8 } else { 0 };
        if !r.warning() {
            c.priority = Priority::Normal;
        }
        roster.extend(lib);
        doc.casts.push(c);
    }
    Ok((doc, roster))
}
