//! The client's relative arrival schedule. This never changes a compiled effect.
use super::*;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MainPeaks {
    pub run_queue_ms: Option<f64>,
    pub max_run_queue_ms: Option<f64>,
    pub max_cpu_ms: Option<f64>,
    pub max_allocated_bytes: Option<u64>,
    pub max_blocked_ms: Option<f64>,
    pub max_waited_ms: Option<f64>,
    pub max_before_marker_ms: Option<f64>,
    pub max_marker_ms: Option<f64>,
    pub max_particle_ms: Option<f64>,
    pub max_ticks_per_frame: Option<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MainSample {
    pub tick_ms: f64,
    pub cpu_ms: Option<f64>,
    pub allocated_bytes: Option<u64>,
    pub blocked_ms: Option<f64>,
    pub waited_ms: Option<f64>,
    pub before_marker_ms: Option<f64>,
    pub marker_ms: Option<f64>,
    pub particle_ms: f64,
    pub commands: u32,
}
impl MainPeaks {
    pub(super) fn valid(&self) -> bool {
        [
            self.run_queue_ms,
            self.max_run_queue_ms,
            self.max_cpu_ms,
            self.max_blocked_ms,
            self.max_waited_ms,
            self.max_before_marker_ms,
            self.max_marker_ms,
            self.max_particle_ms,
        ]
        .into_iter()
        .flatten()
        .all(|v| v.is_finite() && v >= 0.)
    }
}
impl MainSample {
    pub(super) fn valid(&self) -> bool {
        [
            Some(self.tick_ms),
            self.cpu_ms,
            self.blocked_ms,
            self.waited_ms,
            self.before_marker_ms,
            self.marker_ms,
            Some(self.particle_ms),
        ]
        .into_iter()
        .flatten()
        .all(|v| v.is_finite() && v >= 0.)
    }
}
#[derive(Deserialize)]
struct Stamp {
    tick: usize,
    #[serde(rename = "elapsedMs")]
    ms: f64,
}
#[derive(Deserialize)]
struct Recorded {
    fences: Vec<Stamp>,
}
#[derive(Clone, Debug)]
pub struct Cadence {
    us: Vec<u64>,
}
impl Cadence {
    fn parse(bytes: &[u8], len: usize) -> Result<Self> {
        let data: Recorded = serde_json::from_slice(bytes)?;
        ensure!(len > 0 && data.fences.len() == len, "实测刻数不符");
        let mut us = Vec::with_capacity(len);
        let base = data.fences[0].ms;
        let mut prev = base;
        for (i, t) in data.fences.into_iter().enumerate() {
            ensure!(
                t.tick == i && (0.0..=3_600_000.).contains(&t.ms) && t.ms >= prev,
                "实测时钟不连续或超出范围"
            );
            prev = t.ms;
            us.push(((t.ms - base) * 1000.).round() as u64);
        }
        Ok(Self { us })
    }
    /// Number of full transitions in the interval and elapsed time to consume.
    /// Equal timestamps are a genuine burst; never interpolate or smooth them.
    pub fn advance(&self, from: u32, micros: u64, last: u32) -> (u32, u64) {
        let start = from as usize;
        let end = (last as usize).min(self.us.len() - 1);
        if end <= start {
            return (0, 0);
        }
        let left = self.us[start];
        let n = self.us[start + 1..=end].partition_point(|&v| v <= left.saturating_add(micros));
        (n as u32, self.us[start + n] - left)
    }
    pub fn interval_ms(&self, tick: usize) -> Option<f64> {
        Some((*self.us.get(tick)? - *self.us.get(tick.checked_sub(1)?)?) as f64 / 1000.)
    }
}
impl Profile {
    pub fn cadence(&mut self, idx: usize, trial: usize) -> Result<Cadence> {
        let row = self.report.rows.get(idx).context("没有这个机位")?;
        ensure!(
            trial >= 1 && trial <= self.report.plan.runs,
            "请先采集实时轮次"
        );
        let name = format!("{}/{}/live-{trial}/raw.json", row.key, row.view);
        Cadence::parse(
            &read(&mut self.archive, &name, 32 << 20)?,
            self.report.plan.length,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cadence_preserves_holds_and_bursts() -> Result<()> {
        let c=Cadence::parse(br#"{"fences":[{"tick":0,"elapsedMs":7},{"tick":1,"elapsedMs":57},{"tick":2,"elapsedMs":590},{"tick":3,"elapsedMs":590},{"tick":4,"elapsedMs":590.01}]}"#,5)?;
        assert_eq!(c.advance(1, 532999, 4), (0, 0));
        assert_eq!(c.advance(1, 533000, 4), (2, 533000));
        assert_eq!(c.advance(1, 533000, 2), (1, 533000));
        assert_eq!(c.advance(3, u64::MAX, 4), (1, 10));
        assert_eq!(c.interval_ms(2), Some(533.));
        assert!(
            Cadence::parse(
                br#"{"fences":[{"tick":0,"elapsedMs":2},{"tick":1,"elapsedMs":1}]}"#,
                2
            )
            .is_err()
        );
        assert!(Cadence::parse(br#"{"fences":[{"tick":1,"elapsedMs":7}]}"#, 1).is_err());
        Ok(())
    }
}
