//! Cues move groups by a common delta. Times in a quality envelope are
//! relative to one iteration of the clip (independent of source trim).
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cue {
    pub id: String,
    pub label: String,
    pub tick: u32,
    #[serde(default)]
    pub window: Option<[u32; 2]>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub cue: String,
    #[serde(default)]
    pub offset: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualityKey {
    pub tick: u32,
    /// None restores the underlying clip quality.
    pub quality: Option<Quality>,
}

impl Clip {
    pub fn quality_at(&self, tick: u32) -> Option<Quality> {
        let end = self.quality_keys.partition_point(|k| k.tick <= tick);
        self.quality_keys[..end]
            .last()
            .and_then(|k| k.quality)
            .or(self.quality)
    }
    pub fn set_key(&mut self, key: QualityKey) {
        match self
            .quality_keys
            .binary_search_by_key(&key.tick, |k| k.tick)
        {
            Ok(i) => self.quality_keys[i] = key,
            Err(i) => self.quality_keys.insert(i, key),
        }
    }
    /// Carry the active override across a trim. Preserve an explicit reset.
    pub fn trim_keys(&mut self, delta: i32) {
        if delta > 0 {
            let carry = self
                .quality_keys
                .iter()
                .rev()
                .find(|k| k.tick <= delta as u32)
                .copied();
            self.quality_keys.retain(|k| k.tick > delta as u32);
            if let Some(k) = carry {
                self.quality_keys.insert(
                    0,
                    QualityKey {
                        tick: delta as u32,
                        ..k
                    },
                );
            }
        }
        for k in &mut self.quality_keys {
            k.tick = k.tick.saturating_add_signed(-delta);
        }
        self.quality_keys.retain(|k| k.tick < self.length);
    }
}
impl Scene {
    pub fn members(&self, id: &str) -> Vec<usize> {
        self.clips
            .iter()
            .enumerate()
            .filter_map(|(i, c)| c.link.as_ref().filter(|l| l.cue == id).map(|_| i))
            .collect()
    }
    /// All linked spans, including muted tracks, must fit the master clock.
    pub fn cue_bounds(&self, id: &str) -> Result<[u32; 2]> {
        let mut low = 0i64;
        let mut high = i64::from(self.duration_ticks) - 1;
        for c in &self.clips {
            if let Some(l) = c.link.as_ref().filter(|l| l.cue == id) {
                let off = i64::from(l.offset);
                low = low.max(-off);
                high = high.min(i64::from(self.duration_ticks) - i64::from(c.span()) - off);
            }
        }
        ensure!(low <= high, "事件 {id} 关联片段超出场景");
        Ok([low as u32, high as u32])
    }
    pub(super) fn check_cues(&self) -> Result<()> {
        ensure!(self.cues.len() <= 64, "最多 64 个事件");
        let mut cues = BTreeMap::new();
        for cue in &self.cues {
            ensure!(
                safe_id(&cue.id)
                    && cue.label.chars().count() <= 128
                    && cues.insert(&cue.id, cue.tick).is_none(),
                "事件 ID 非法或重复，或名称过长"
            );
            let [lo, hi] = self.cue_bounds(&cue.id)?;
            ensure!(
                (lo..=hi).contains(&cue.tick),
                "事件 {} 超出可用时段",
                cue.id
            );
            if let Some([a, b]) = cue.window {
                ensure!(
                    lo <= a && a <= cue.tick && cue.tick <= b && b <= hi,
                    "事件 {} 错峰范围须在 {lo}..{hi}",
                    cue.id
                );
            }
        }
        for (i, c) in self.clips.iter().enumerate() {
            if let Some(link) = &c.link {
                let t = cues
                    .get(&link.cue)
                    .with_context(|| format!("缺少事件 {}", link.cue))?;
                ensure!(
                    c.window.is_none()
                        && i64::from(*t) + i64::from(link.offset) == i64::from(c.start),
                    "第 {} 轨必须按事件 {} 和偏移出场，不能另设错峰范围",
                    i + 1,
                    link.cue
                );
            }
            ensure!(
                c.quality_keys.len() <= 128
                    && c.quality_keys.iter().all(|k| k.tick < c.length)
                    && c.quality_keys.windows(2).all(|p| p[0].tick < p[1].tick),
                "第 {} 轨画质节点须在单次长度内按时间递增，不能重叠，最多 128 个",
                i + 1
            );
        }
        Ok(())
    }
    /// Explicit authoring operation. The window limits automatic scheduling.
    pub fn move_cue(&mut self, id: &str, tick: u32) -> Result<()> {
        let [lo, hi] = self.cue_bounds(id)?;
        ensure!((lo..=hi).contains(&tick), "事件可移动至 {lo}..{hi} t");
        let cue = self
            .cues
            .iter_mut()
            .find(|q| q.id == id)
            .context("缺少事件")?;
        if let Some([a, b]) = cue.window {
            ensure!((a..=b).contains(&tick), "超出事件错峰范围 {a}..{b} t");
        }
        cue.tick = tick;
        for c in &mut self.clips {
            if let Some(link) = c.link.as_ref().filter(|l| l.cue == id) {
                c.start = tick
                    .checked_add_signed(link.offset)
                    .context("出场时间非法")?;
            }
        }
        Ok(())
    }
    pub fn bind(&mut self, index: usize, id: &str, offset: i32) -> Result<()> {
        let tick = self
            .cues
            .iter()
            .find(|c| c.id == id)
            .context("事件未找到")?
            .tick;
        let mut d = self.clone();
        let c = d.clips.get_mut(index).context("片段未找到")?;
        c.window = None;
        c.link = Some(Link {
            cue: id.to_owned(),
            offset,
        });
        c.start = tick.checked_add_signed(offset).context("偏移超出场景")?;
        d.check()?;
        *self = d;
        Ok(())
    }
    pub fn apply_starts(&mut self, starts: &[u32]) -> Result<()> {
        ensure!(self.clips.len() == starts.len(), "排期片段数不符");
        let mut d = self.clone();
        for cue in &self.cues {
            if let Some(&i) = self.members(&cue.id).first() {
                let tick =
                    i64::from(cue.tick) + i64::from(starts[i]) - i64::from(self.clips[i].start);
                if tick != i64::from(cue.tick) {
                    ensure!(cue.window.is_some(), "不能移动锁定事件");
                    d.move_cue(&cue.id, u32::try_from(tick)?)?;
                }
            }
        }
        for (c, &t) in d.clips.iter_mut().zip(starts) {
            ensure!(
                c.start == t || (c.link.is_none() && c.window.is_some() && c.enabled),
                "排期违反锁定或相对时间"
            );
            c.start = t;
        }
        d.check()?;
        *self = d;
        Ok(())
    }
    pub(super) fn units(&self) -> Vec<(Vec<usize>, [u32; 2])> {
        let mut moves = vec![];
        for (i, c) in self.clips.iter().enumerate() {
            if !c.enabled {
                continue;
            }
            if let Some([a, b]) = c.window {
                if a < b {
                    moves.push((vec![i], [a, b]));
                }
            } else if let Some(link) = &c.link {
                let members = self.members(&link.cue);
                if members.iter().copied().find(|j| self.clips[*j].enabled) != Some(i) {
                    continue;
                }
                if let Some([a, b]) = self
                    .cues
                    .iter()
                    .find(|q| q.id == link.cue)
                    .and_then(|q| q.window)
                    && a < b
                {
                    let offset = self.clips[members[0]].link.as_ref().unwrap().offset;
                    moves.push((
                        members,
                        [
                            a.saturating_add_signed(offset),
                            b.saturating_add_signed(offset),
                        ],
                    ));
                }
            }
        }
        moves
    }
}
