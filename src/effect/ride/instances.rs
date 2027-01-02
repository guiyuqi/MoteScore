//! Reusable event instances on the authored flight clock. The editor and the
//! compiler use the same identity, admission and clipping logic.
use super::super::contact::independent::InstanceEdit;
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Socket {
    pub layer: Option<String>,
    pub offset: Vec3,
    pub arc: Option<f64>,
    pub joint: Option<usize>,
    pub uv: Option<[f64; 2]>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Repeat {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub only_key: Option<String>,
    pub every: u32,
    pub max: u32,
    pub total: u32,
    pub peak: u32,
    pub merge: f64,
    pub window: u32,
    pub input: String,
    pub curve: Vec<[f64; 2]>,
    pub heading: bool,
    pub inherit_color: f64,
    pub channel: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub looks: BTreeMap<String, Touchup>,
    /// Explicit opt-in per identity. At a crowded tick only these participants
    /// may exchange unprotected samples within this response.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub shares: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub frozen: BTreeMap<String, param::Motion>,
    pub edits: Vec<InstanceEdit>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Touchup {
    pub tilt: f64,
    pub grain: f64,
}
impl Default for Touchup {
    fn default() -> Self {
        Self {
            tilt: 0.,
            grain: 1.,
        }
    }
}
impl Default for Repeat {
    fn default() -> Self {
        Self {
            only_key: None,
            every: 1,
            max: 16,
            total: 0,
            peak: 0,
            merge: 0.,
            window: 0,
            input: "speed".into(),
            curve: vec![],
            heading: false,
            inherit_color: 0.,
            channel: "scale".into(),
            looks: BTreeMap::new(),
            shares: BTreeMap::new(),
            frozen: BTreeMap::new(),
            edits: vec![],
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Instance {
    pub event: String,
    pub occurrence: u32,
    pub key: String,
    pub contact: Hit,
    pub start: u32,
    pub target: String,
    pub active: bool,
    pub clipped: bool,
    pub scale: f64,
    pub gain: f64,
    pub offset: Vec3,
    pub tint: Vec3,
    pub angle: f64,
    pub locked: bool,
    pub limit: u32,
    pub assigned: u32,
    pub reason: String,
    #[serde(skip_serializing_if = "param::Motion::neutral")]
    pub motion: param::Motion,
    #[serde(skip)]
    pub span: u32,
}
impl Repeat {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            (0.0..=1.).contains(&self.inherit_color)
                && matches!(
                    self.channel.as_str(),
                    "scale" | "height" | "stretch" | "size"
                )
                && self.frozen.len() <= 1024
                && self.frozen.iter().all(|(k, v)| valid_id(k) && v.valid())
                && self.shares.len() <= 128
                && self
                    .shares
                    .iter()
                    .all(|(k, w)| valid_id(k) && (0.1..=1.).contains(w))
                && self.looks.len() <= 1024
                && self.looks.iter().all(|(k, v)| valid_id(k)
                    && v.tilt.abs() <= 180.
                    && (0.01..=16.).contains(&v.grain)),
            "参数联动或局部外观无效"
        );
        ensure!(
            self.only_key.as_deref().is_none_or(valid_id)
                && (1..=128).contains(&self.every)
                && (1..=128).contains(&self.max)
                && self.total <= 1_000_000
                && self.peak <= 16384
                && (0.0..=16.).contains(&self.merge)
                && self.window <= 72000,
            "重复触发步长、实例数、合并范围或预算越界"
        );
        ensure!(
            matches!(
                self.input.as_str(),
                "speed" | "vertical" | "horizontal" | "angle" | "order"
            ) && self.curve.len() <= 64
                && self
                    .curve
                    .iter()
                    .all(|[a, b]| (0.0..=1e6).contains(a) && (0.01..=16.).contains(b))
                && self.curve.windows(2).all(|p| p[0][0] < p[1][0]),
            "输入曲线需要递增的横坐标和有效倍率"
        );
        ensure!(
            self.edits.iter().all(|e| e.hidden.is_empty()),
            "单次图层请用 muted 隐藏"
        );
        super::super::contact::independent::Score {
            edits: self.edits.clone(),
            ..Default::default()
        }
        .validate()
    }
    fn factor(&self, h: Hit, order: u32) -> f64 {
        let [x, y, z] = h.velocity;
        let horizontal = libm::hypot(x, z);
        let v = match self.input.as_str() {
            "vertical" => y.abs(),
            "horizontal" => horizontal,
            "angle" => libm::atan2(y.abs(), horizontal).to_degrees(),
            "order" => order as f64,
            _ => length(h.velocity),
        };
        let i = self.curve.partition_point(|p| p[0] <= v);
        if self.curve.is_empty() {
            1.
        } else if i == 0 {
            self.curve[0][1]
        } else if i == self.curve.len() {
            self.curve[i - 1][1]
        } else {
            let [a, u] = self.curve[i - 1];
            let [b, w] = self.curve[i];
            u + (w - u) * (v - a) / (b - a)
        }
    }
}

impl Track {
    // Identity follows the destination control of the swept segment, including
    // a retimed key. A removed earlier hit must not shift later overrides.
    fn segment_keys(&self, n: u32) -> Vec<u32> {
        let mut end: Vec<f64> = self.keys.iter().map(|k| k.tick as f64).collect();
        if self.uniform {
            let span = end[end.len() - 1] - end[0];
            let mut d = vec![0.];
            for pair in self.keys.windows(2) {
                d.push(d.last().unwrap() + length(sub(pair[1].value, pair[0].value)));
            }
            let total = *d.last().unwrap();
            if total > 1e-10 {
                let start = end[0];
                for (i, e) in end.iter_mut().enumerate() {
                    *e = start + span * d[i] / total;
                }
            }
        }
        (0..n)
            .map(|t| {
                let i = end
                    .partition_point(|&x| x < t as f64 - 1e-8)
                    .min(end.len() - 1);
                self.keys[i].uid.unwrap_or(self.keys[i].tick)
            })
            .collect()
    }
}

impl Plan {
    pub(super) fn admit(
        &mut self,
        r: &Response,
        track: &Track,
        hits: &[Hit],
        enabled: bool,
        n: u32,
        stamps: Option<&HashSet<&str>>,
    ) -> Result<()> {
        let first = self.instances.len();
        let mut ids = track.segment_keys(n);
        if let Some(clock) = self.clocks.get(&track.id) {
            ids = (0..n).map(|t| ids[clock.local(t, n) as usize]).collect();
        }
        let mut seen = BTreeMap::<u32, u32>::new();
        for h in hits {
            *seen.entry(ids[h.tick as usize]).or_default() += 1;
        }
        let default = Repeat::default();
        let cfg = r.repeat.as_ref().unwrap_or(&default);
        cfg.validate()?;
        let clip = self.groups.get(&r.id).map(|i| &self.clips[*i]);
        let mut count = 0;
        for (i, &h) in hits.iter().enumerate() {
            let i = i as u32;
            let control = ids[h.tick as usize];
            let stamped = format!("k{control}_t{}", h.tick);
            let key = if seen[&control] > 1
                || stamps.is_some_and(|s| s.contains(stamped.as_str()))
                || cfg.edits.iter().any(|x| x.key == stamped)
                || cfg.only_key.as_ref() == Some(&stamped)
                || clip.is_some_and(|c| {
                    c.edits.iter().any(|e| e.key == stamped) || c.detached.contains(&stamped)
                })
                || cfg.frozen.contains_key(&stamped)
                || clip.is_some_and(|c| {
                    c.params.iter().any(|p| p.overrides.contains_key(&stamped))
                        || c.time_overrides.contains_key(&stamped)
                })
                || cfg.looks.contains_key(&stamped)
                || cfg.shares.contains_key(&stamped)
            {
                stamped
            } else {
                format!("k{control}")
            };
            if let Some(wanted) = &cfg.only_key {
                if *wanted != key {
                    continue;
                }
            } else if i < r.occurrence
                || (r.repeat.is_none() && i != r.occurrence)
                || !(i - r.occurrence).is_multiple_of(cfg.every)
            {
                continue;
            }
            ensure!(
                self.instances.len() < 4096,
                "单个作品触发过多，请缩短区间或增加冷却"
            );
            let edit = cfg.edits.iter().find(|e| e.key == key);
            let blended = clip
                .map(|c| c.blend(&r.id, &key, edit.cloned().unwrap_or_default()))
                .transpose()?;
            let edit = blended.as_ref().or(edit);
            let tf = edit.map(|e| e.transform.clone()).unwrap_or_default();
            let mut motion = cfg.frozen.get(&key).cloned().unwrap_or_default();
            if let Some(c) = clip {
                let pos = |t| {
                    self.socket(&r.id, t)
                        .map(|m| m.point(r.socket.as_ref().map_or([0.; 3], |s| s.offset)))
                };
                let accel = if h.tick >= 2
                    && let (Some(p), Some(q)) = (pos(h.tick - 1), pos(h.tick - 2))
                {
                    length(sub(h.velocity, sub(p, q)))
                } else {
                    0.
                };
                motion = param::Motion::resolve(
                    c,
                    &r.id,
                    param::Contact {
                        key: &key,
                        hit: h,
                        occurrence: i + 1,
                        acceleration: accel,
                        duration: n,
                    },
                    motion,
                )?;
            }
            let raw = i64::from(h.tick)
                + i64::from(r.delay)
                + i64::from(tf.delay)
                + motion.delay.round() as i64;
            let start = raw.max(0) as u32;
            let locked = edit.is_some_and(|e| e.locked);
            let merged = !locked
                && cfg.merge > 0.
                && self.instances[first..]
                    .iter()
                    .rev()
                    .take_while(|x| h.tick - x.contact.tick <= cfg.window)
                    .any(|x| x.active && length(sub(h.position, x.contact.position)) <= cfg.merge);
            let reason = if !r.enabled || !enabled {
                "disabled"
            } else if edit.is_some_and(|e| e.muted) {
                "muted"
            } else if raw < 0 || start >= n {
                "clipped"
            } else if merged {
                "merged"
            } else if count >= cfg.max {
                "limit"
            } else {
                ""
            };
            if reason.is_empty() {
                count += 1;
            }
            let angle = if cfg.heading {
                libm::atan2(-h.velocity[2], h.velocity[0]).to_degrees()
            } else {
                0.
            };
            self.instances.push(Instance {
                event: r.id.clone(),
                target: r.target.clone(),
                key,
                contact: h,
                occurrence: i + 1,
                start,
                active: reason.is_empty(),
                clipped: reason == "clipped",
                reason: reason.into(),
                scale: motion.scale
                    * if cfg.channel == "scale" {
                        cfg.factor(h, i + 1) * tf.scale
                    } else {
                        tf.scale
                    },
                gain: cfg.factor(h, i + 1),
                offset: tf.offset,
                tint: tf.tint,
                angle: angle + tf.angle + motion.turn,
                motion,
                span: 0,
                locked,
                limit: 0,
                assigned: 0,
            });
        }
        if let Some(c) = clip
            && c.events.first() == Some(&r.id)
        {
            let mut extras = std::collections::BTreeSet::new();
            extras.extend(c.time_overrides.keys());
            for p in &c.params {
                extras.extend(p.overrides.keys());
            }
            for k in extras {
                if !c.edits.iter().any(|e| &e.key == k)
                    && !self.instances[first..].iter().any(|e| &e.key == k)
                {
                    self.missing.push((c.id.clone(), k.clone()));
                }
            }
            for row in &c.edits {
                if !self.instances[first..].iter().any(|e| e.key == row.key) {
                    self.missing.push((c.id.clone(), row.key.clone()));
                }
            }
        }
        for row in &cfg.edits {
            if !self.instances[first..].iter().any(|e| e.key == row.key) {
                self.missing.push((r.id.clone(), row.key.clone()));
            }
        }
        for k in cfg
            .looks
            .keys()
            .chain(cfg.shares.keys().filter(|k| !cfg.looks.contains_key(*k)))
        {
            if !cfg.edits.iter().any(|v| &v.key == k)
                && !self.instances[first..].iter().any(|x| &x.key == k)
            {
                self.missing.push((r.id.clone(), k.clone()));
            }
        }
        Ok(())
    }
}
