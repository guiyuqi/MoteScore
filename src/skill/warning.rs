//! A zone owns its dimensions. Its warning hands the final pose to the zone
//! through the existing same-tick End event, including on repeated contacts.
use super::*;
use crate::{anchor::Region, style::Role};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Animation {
    Outline,
    #[default]
    Contract,
    Expand,
    Scan,
    Dashes,
    Pulse,
    Countdown,
    Chase,
}
impl Animation {
    pub const ALL: [Self; 8] = [
        Self::Outline,
        Self::Contract,
        Self::Expand,
        Self::Scan,
        Self::Dashes,
        Self::Pulse,
        Self::Countdown,
        Self::Chase,
    ];
    pub fn title(self) -> &'static str {
        [
            "静态边界",
            "向内收束",
            "向外扩散",
            "扇形扫描",
            "虚线闪烁",
            "呼吸",
            "倒计时填充",
            "边界流光",
        ][self as usize]
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    #[default]
    Plane,
    Center,
    Drape,
    Ledge,
}
impl Surface {
    pub const ALL: [Self; 4] = [Self::Plane, Self::Center, Self::Drape, Self::Ledge];
    pub fn title(self) -> &'static str {
        ["固定平面", "中心贴地", "轮廓贴地", "高差标记"][self as usize]
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Warning {
    pub area: String,
    pub lead: u32,
    pub interval: u32,
    pub points: u32,
    pub animation: Animation,
    pub surface: Surface,
    pub color: V,
    pub accent: V,
    /// Multiplier for decorative points only.
    pub scale: f64,
    pub lift: f64,
}
impl Default for Warning {
    fn default() -> Self {
        Self {
            area: String::new(),
            lead: 16,
            interval: 2,
            points: 28,
            animation: Animation::Contract,
            surface: Surface::Plane,
            color: [1., 0.48, 0.1],
            accent: [1., 0.88, 0.45],
            scale: 1.,
            lift: 0.09,
        }
    }
}
pub fn extent(region: Region) -> f64 {
    match region {
        Region::Circle { radius } | Region::Sector { radius, .. } => radius,
        Region::Lane { length, width } => length.max(width * 0.5),
    }
}
impl Warning {
    /// Aim for roughly 0.6 blocks between boundary sites and eight refreshes.
    pub fn automatic(area: &str, z: &Zone, lead: u32) -> Self {
        let (perimeter, animation) = match z.region {
            Region::Circle { radius } => (std::f64::consts::TAU * radius, Animation::Contract),
            Region::Lane { length, width } => (2. * (length + width), Animation::Expand),
            Region::Sector { radius, angle } => {
                ((2. + (angle as f64).to_radians()) * radius, Animation::Scan)
            }
        };
        Self {
            area: area.into(),
            lead,
            animation,
            points: ((perimeter / 2.4).ceil() as u32 * 4).clamp(8, 64),
            interval: lead.div_ceil(8).clamp(1, 10),
            ..Default::default()
        }
    }
    pub fn due(&self, t: u32) -> bool {
        t <= self.lead && (t == self.lead || t.is_multiple_of(self.interval.max(1)))
    }
    pub fn valid(&self) -> bool {
        (1..=160).contains(&self.lead)
            && (1..=10).contains(&self.interval)
            && (8..=64).contains(&self.points)
            && (0.1..=2.).contains(&self.scale)
            && (-4.0..=4.).contains(&self.lift)
            && self
                .color
                .iter()
                .chain(&self.accent)
                .all(|v| (0.0..=1.0).contains(v))
    }
    pub fn samples(&self, z: &Zone, t: u32) -> Vec<Site<'static>> {
        let mut out = Vec::new();
        if !self.due(t) {
            return out;
        }
        let u = t as f64 / self.lead as f64;
        let n = self.points;
        let mut emit = |mut pos: V, core: bool, sz: f64| {
            pos[1] += z.offset_y + self.lift;
            let mut p = zone::dot(pos, if core { self.color } else { self.accent }, sz);
            p.dust.role = if core { Role::Main } else { Role::Spark };
            p.index = out.len() as u32;
            p.emitter = if core { "boundary" } else { "ornament" };
            out.push(p);
        };
        // Even on the last pulse and during blinks, the main ring never shrinks.
        for i in 0..n {
            let bright = match self.animation {
                Animation::Dashes => (i / 2 + t / self.interval.max(1)).is_multiple_of(2),
                Animation::Pulse => libm::cos(u * std::f64::consts::TAU * 2.) > 0.,
                _ => t == self.lead,
            };
            emit(
                z.region.edge(i as f64 / n as f64),
                true,
                if bright { 1.03 } else { 0.71 },
            );
        }
        let count = (n / 2).max(6);
        for i in 0..count {
            let v = i as f64 / count as f64;
            let (p, d) = match self.animation {
                Animation::Outline | Animation::Dashes | Animation::Pulse => break,
                Animation::Contract => (z.region.edge(v), 1. - 0.92 * u),
                Animation::Expand => (z.region.edge(v), 0.08 + 0.92 * u),
                Animation::Countdown if v <= u => (z.region.edge(v), 0.80),
                Animation::Countdown => break,
                Animation::Chase => (z.region.edge((u + 0.2 * v).fract()), 0.91),
                Animation::Scan => {
                    let p = match z.region {
                        Region::Sector { angle, radius } => {
                            let (s, c) = libm::sincos((angle as f64 * (u - 0.5)).to_radians());
                            [s * radius, 0., c * radius]
                        }
                        Region::Lane { width, length } => [width * (v - 0.5), 0., length * u],
                        _ => z.region.edge(u),
                    };
                    (
                        p,
                        if matches!(z.region, Region::Lane { .. }) {
                            1.
                        } else {
                            v
                        },
                    )
                }
            };
            emit(p.map(|x| x * d * self.scale), false, 0.57);
        }
        out
    }
}
impl Skill {
    pub fn area(&self, id: &str) -> Result<&Zone> {
        self.tracks
            .iter()
            .find_map(|k| match &k.action {
                Action::Zone(z) if k.id == id => Some(z),
                _ => None,
            })
            .with_context(|| format!("缺少作用区域 {id}"))
    }
    pub fn warning_for(&self, area: &str) -> Option<usize> {
        self.tracks
            .iter()
            .position(|k| matches!(&k.action,Action::Warning(w) if w.area==area))
    }
    /// Insert a lead-in without changing the absolute hit time when the
    /// original delay allows it. When delay is zero the caller chooses lead.
    pub fn warn(&mut self, area: &str, lead: u32) -> Result<String> {
        let warning = Warning::automatic(area, self.area(area)?, lead);
        ensure!(self.warning_for(area).is_none(), "该区域已有预警");
        ensure!(
            (1..=160).contains(&lead) && self.tracks.len() < 48,
            "预警时间 1–160 刻，需要一个空轨道"
        );
        let key = (1..=49)
            .map(|n| format!("guide{n}"))
            .find(|id| !self.tracks.iter().any(|t| t.id == *id))
            .unwrap();
        let i = self.index(area);
        let z = &mut self.tracks[i];
        let mut k = Track::new(
            &key,
            "危险边界",
            z.delay.saturating_sub(lead),
            Action::Warning(warning),
        );
        k.contour = Some(fidelity::Contour {
            points: 8,
            priority: 3,
        });
        k.after = z.after.replace(key.clone());
        k.on = std::mem::replace(&mut z.on, Signal::End);
        z.delay = 0;
        self.quality.get_or_insert_with(Default::default);
        self.tracks.insert(i, k);
        Ok(key)
    }
    pub fn remove_warning(&mut self, area: &str) -> Result<String> {
        let i = self.warning_for(area).context("该区域未生成预警")?;
        let k = &self.tracks[i];
        let Action::Warning(w) = &k.action else {
            unreachable!()
        };
        ensure!(k.delay + w.lead <= 320, "移除后延迟超过 320 刻");
        ensure!(
            !self
                .tracks
                .iter()
                .any(|child| child.id != area && child.after.as_ref() == Some(&k.id)),
            "请先移开预警上的其他子轨"
        );
        let (delay, on, after) = (k.delay + w.lead, k.on, k.after.clone());
        let j = self.index(area);
        let z = &mut self.tracks[j];
        z.on = on;
        z.after = after;
        z.delay = delay;
        Ok(self.tracks.remove(i).id)
    }
    pub(super) fn check_warning(&self, k: &Track) -> Result<()> {
        if let Some(id) = &k.fit {
            ensure!(
                matches!(k.action, Action::Visual { .. }),
                "仅装饰轨可引用区域倍率"
            );
            self.area(id)?;
        }
        if let Action::Warning(w) = &k.action {
            self.area(&w.area)?;
            let z = &self.tracks[self.index(&w.area)];
            ensure!(
                w.valid() && k.min_power == 0,
                "预警参数无效，威力条件请在结算轨上设置"
            );
            ensure!(
                z.after.as_ref() == Some(&k.id) && z.on == Signal::End && z.delay == 0,
                "{} 应在 {} 结束时立即结算",
                z.label,
                k.label
            );
        }
        Ok(())
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Coverage {
    pub boundary: u32,
    pub masked: u32,
    pub visible: u32,
    pub protected: u32,
    pub minimum: u32,
    pub missed: u32,
    pub projected: u32,
    pub probes: u32,
    pub clipped: u32,
    pub sent: u32,
}
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub pos: V,
    pub core: bool,
    pub hidden: bool,
    pub shift: f64,
    pub probes: u32,
}
pub const PROBES: u32 = 4096;
impl Warning {
    pub(crate) fn map(
        &self,
        stage: Option<&crate::trial::space::Stage>,
        job: &fidelity::Job,
        sites: &[Site<'_>],
        z: &Zone,
    ) -> Vec<Mark> {
        let mut pivot = job.pos;
        pivot[1] += z.offset_y;
        sites
            .iter()
            .map(|p| {
                let mut pos = job.world(p.position);
                let mut shift = 0.;
                let mut probes = 0;
                let mut hidden = false;
                if let Some(st) = stage {
                    let map = &st.field.space;
                    let base = st.world(pivot);
                    let mut feet = st.world(pos);
                    feet[1] = base[1];
                    if self.surface != Surface::Plane {
                        let mut test = if self.surface == Surface::Center {
                            base
                        } else {
                            feet
                        };
                        if self.surface != Surface::Center {
                            test[0] += 0.000001;
                            test[2] += 0.000001;
                        }
                        for layer in -2..=8 {
                            test[1] = base[1].floor() - layer as f64 - 1.;
                            probes += 1;
                            if map.solid(test).is_some() {
                                hidden = (layer as f64).abs() > z.height;
                                shift = test[1] + 1. - base[1];
                                feet[1] += shift;
                                pos[1] += shift;
                                if self.surface == Surface::Ledge && layer != 0 {
                                    pos[1] += 0.28;
                                    feet[1] += 0.28;
                                }
                                break;
                            }
                        }
                    }

                    if !hidden && st.field.rule(&st.input.skill).cover {
                        let (hit, steps) = map.trace(base, feet);
                        probes += steps;
                        hidden = hit.is_some();
                    }
                }
                Mark {
                    pos,
                    core: p.emitter == "boundary",
                    hidden,
                    shift,
                    probes,
                }
            })
            .collect()
    }
}
