//! Parametric starters. The complete effect, scene and battle documents are
//! ordinary engine inputs. A recipe never needs a special runtime.
use crate::{
    anchor::{Anchor, Binding, Impact, Region},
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<Binding>,
    #[serde(default = "height", skip_serializing_if = "standard_height")]
    pub height: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub on_hit: String,
}

fn height() -> f64 {
    1.5
}
fn standard_height(h: &f64) -> bool {
    *h == height()
}
pub const HUNT_NAMES: [&str; 5] = ["追踪落雷", "扇形横扫", "直线突刺", "灵魂链接", "守护光环"];
pub const HUNT_IDS: [&str; 5] = ["bolt", "sweep", "thrust", "link", "aura"];
impl Recipe {
    pub fn hunt(index: usize) -> Self {
        use crate::anchor::{Heading, Origin};
        let mut r = Self::preset([0, 1, 2, 7, 8][index]);
        let mut b = Binding::default();
        r.span = 30;
        r.every = 2;
        r.minimum = 6;
        r.copies = 4;
        r.limit = 120;
        r.refill = 72;
        r.points = 24;
        r.flash = 28;
        match index {
            0 => {
                b.origin = Origin::Target;
                b.heading = Heading::World;
                r.radius = 1.6;
                r.color = [0.42, 0.74, 1.];
                b.target = [[-3., 0.], [3., 0.]];
            }
            1 => {
                r.radius = 4.5;
                r.angle = 110;
            }
            2 => {
                r.radius = 6.;
                r.width = 1.5;
                b.heading = Heading::Target;
                r.color = [1., 0.28, 0.35];
            }
            3 => {
                b.lock = None;
                b.heading = Heading::Target;
                b.caster = [[-3., -1.], [-1., 2.]];
                b.target = [[3., 1.], [2., -2.]];
                r.color = [0.77, 0.56, 1.];
                r.points = 12;
                r.offset[1] = 1.;
                r.scale = 0.58;
            }
            _ => {
                b.lock = None;
                b.caster = [[-2., -1.], [2., 1.]];
                r.radius = 1.4;
                r.color = [0.3, 1., 0.64];
                r.points = 18;
            }
        }
        r.binding = Some(b);
        r
    }
    pub fn title(&self) -> &'static str {
        if self.binding.is_some() && (self.warning() || self.kind >= 7) {
            HUNT_NAMES[self.kind.min(3) + usize::from(self.kind == 8)]
        } else {
            TITLES[self.kind]
        }
    }
    pub fn id(&self) -> &'static str {
        if self.binding.is_some() && (self.warning() || self.kind >= 7) {
            HUNT_IDS[self.kind.min(3) + usize::from(self.kind == 8)]
        } else {
            IDS[self.kind]
        }
    }
    pub fn region(&self) -> Region {
        match self.kind {
            1 => Region::Sector {
                radius: self.radius,
                angle: self.angle,
            },
            2 => Region::Lane {
                length: self.radius,
                width: self.width,
            },
            _ => Region::Circle {
                radius: self.radius,
            },
        }
    }
    pub fn anchor(&self) -> Option<Anchor> {
        let bind = self.binding.clone()?;
        Some(Anchor {
            bind,
            link: self.kind == 7,
            impact: self.warning().then(|| Impact {
                tick: self.event(),
                region: self.region(),
                height: self.height,
                on_hit: self.on_hit.clone(),
            }),
        })
    }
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
            binding: None,
            height: height(),
            on_hit: String::new(),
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
            self.schema_version == 1
                && self.kind < TITLES.len() + 2
                && COPIES.contains(&self.copies),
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
        ensure!(
            self.kind < 7 || self.binding.is_some(),
            "连线与光环需要绑定"
        );
        if let Some(a) = self.anchor() {
            ensure!(
                self.yaw == 0 && self.offset[0] == 0. && self.offset[2] == 0.,
                "锚定时请用实体路径控制水平位移与朝向"
            );
            a.check(self.end(), 1.)?;
        }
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
        if let Some(b) = &self.binding {
            let travel = b
                .caster
                .iter()
                .chain(&b.target)
                .flatten()
                .map(|v| v.abs())
                .fold(0., f64::max);
            return 2. * (travel + if self.kind == 7 { 0. } else { self.radius }) + 1.;
        }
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
        match self.kind {
            1 | 2 => {
                let mut p = self.region().edge(u);
                if self.kind == 2 && self.binding.is_none() {
                    p[2] -= r / 2.;
                }
                p
            }
            7 => [0., 0., i as f64 / (n - 1) as f64],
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
        let mut src = if matches!(self.kind, 0 | 6 | 8) {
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
        json!({"id":if hit{"hit"}else{"edge"},"label":if hit{"命中闪光"}else{self.title()},
             "source":src,"transform":transform,
             "schedule":{"type":"repeating","start_tick":start,"end_tick":end,"interval_ticks":if hit{1}else{self.every}},
             "output":{"particle":"minecraft:dust","config":{"color":{"const":color},"scale":{"const":size}}}})
    }

    pub fn scene(&self) -> Result<(Scene, Library)> {
        self.check()?;
        let id = self.id();
        let name = self.title();
        let mut emitters = vec![self.layer(false)];
        let mut hooks = vec![];
        if self.warning() {
            emitters.push(self.layer(true));
            if self.kind == 0 && self.binding.is_some() {
                let mut bolt = self.layer(true);
                bolt["id"] = json!("strike");
                bolt["label"] = json!("落雷");
                bolt["source"] = json!({"type":"points","points":(0..14).map(|i|json!({"position":[(i*7%5) as f64*0.11-0.22,i as f64*0.36,0.]})).collect::<Vec<_>>()});
                emitters.push(bolt);
            }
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
            label: self.title().into(),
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
                anchor: self.anchor(),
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

/// Two rows: one group tries to evade, the other stays inside at impact.
pub fn hunt() -> Result<(Battle, Roster)> {
    let mut doc = Battle {
        id: "hunt".into(),
        label: "实战基础特效合集Ⅱ · 追猎".into(),
        commands: 192,
        requested: 192,
        sustain: 108,
        ..Default::default()
    };
    let mut all = Roster::new();
    for i in 0..5 {
        let r = Recipe::hunt(i);
        let (mut b, roster) = r.battle(false)?;
        let mut c = b.casts.remove(0);
        c.label = format!("{} · 移动", r.title());
        c.min_points = if r.warning() { 6 } else { 0 };
        if !r.warning() {
            c.priority = Priority::Normal;
        }
        c.offset = [(i as f64 - 2.) * 8., 0., -4.];
        let mut still = c.clone();
        still.label = format!("{} · 留场", r.title());
        still.offset[2] = 4.;
        let bind = &mut still.anchor.as_mut().unwrap().bind;
        bind.target = [[0., 1.], [0.5, 1.]];
        bind.yaw = [-30, 30];
        all.extend(roster);
        doc.casts.extend([c, still]);
    }
    Ok((doc, all))
}
