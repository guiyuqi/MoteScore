use super::{Coverage, Vec3};
use crate::effect::vision;

const N: usize = u32::BITS as usize;
/// A bit is set when the disk of any surviving birth reaches that probe.
/// Union is idempotent, so repeated dots do not fill neighbouring gaps.
#[derive(Clone, Copy, Default)]
pub(super) struct Mask([u32; 4]);

impl Mask {
    pub(super) fn add(&mut self, other: Self) {
        for (bits, more) in self.0.iter_mut().zip(other.0) {
            *bits |= more;
        }
    }
    pub(super) fn accumulate(self, out: &mut Coverage, copies: usize, closed: bool) {
        for (axis, bits) in self.0.into_iter().enumerate() {
            out.gap[axis] += bits.count_zeros() as f64 / (copies * N) as f64;
            let mut uncovered = !bits;
            // For a ring the two ends of the bitset are adjacent. An entirely
            // empty mask is one 32-probe gap, handled by the loop below.
            let mut longest = if closed && bits != 0 {
                bits.leading_zeros() + bits.trailing_zeros()
            } else {
                0
            };
            while uncovered != 0 {
                uncovered >>= uncovered.trailing_zeros();
                let run = uncovered.trailing_ones();
                longest = longest.max(run);
                uncovered = uncovered.checked_shr(run).unwrap_or(0);
            }
            out.longest[axis] = out.longest[axis].max(longest as f64 / N as f64);
        }
    }
}

pub(super) struct Trace {
    at: Vec3,
    calibrated: Option<f64>,
    scale: f64,
}

impl Trace {
    pub(super) fn new(vision: Option<&vision::Plan>, scale: f64, at: Vec3) -> Self {
        let calibrated = vision
            .and_then(|v| v.p.calibration.as_ref())
            .map(|c| c.radius * scale / c.scale);
        Self {
            at,
            calibrated,
            scale,
        }
    }
    fn sample(&self, age: usize, survival: f64) -> (Vec3, f64) {
        let mut center = self.at;
        let age = age as f64;
        center[1] += 0.01 * (1. - libm::pow(0.96, age)) / 0.04;
        let life = (16. * self.scale)
            .max(1.3 * age)
            .min(40. * self.scale)
            .max(1.);
        let radius = self
            .calibrated
            .unwrap_or_else(|| 0.1125 * self.scale * (1. - 0.46 * (age / life).min(1.)));
        // Observer's screen-space matching tolerates a narrow band around
        // the line. Use a fixed 1/20 block allowance for this world proxy.
        (center, (radius + 0.05) * libm::sqrt(survival))
    }
}

// Orthographic directions use independent arclengths. Projecting already
// resampled 3D points would overweight segments pointing at the viewer.
pub(super) struct Ribbon {
    probes: [[Vec3; N]; 4],
    valid: bool,
    pub(super) closed: bool,
}
fn squared(axis: usize, a: Vec3, b: Vec3) -> f64 {
    let [x, y, z] = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    match axis {
        0 => x * x + y * y + z * z,
        1 => x * x + y * y,
        2 => y * y + z * z,
        _ => x * x + z * z,
    }
}
impl Ribbon {
    pub(super) fn new(mut line: Vec<Vec3>, closed: bool) -> Self {
        let closed = closed && line.len() >= 3;
        if closed {
            line.push(line[0]);
        }
        let mut probes = [[[0.; 3]; N]; 4];
        for (axis, points) in probes.iter_mut().enumerate() {
            if line.is_empty() {
                break;
            }
            let mut length = 0.;
            let mut ends = Vec::with_capacity(line.len());
            for pair in line.windows(2) {
                length += libm::sqrt(squared(axis, pair[0], pair[1]));
                ends.push(length);
            }
            if length < 1e-9 {
                points.fill(line[0]);
                continue;
            }
            let mut i = 0;
            for (k, p) in points.iter_mut().enumerate() {
                let d = length * (k as f64 + 0.5) / N as f64;
                while ends[i] < d {
                    i += 1;
                }
                let start = if i == 0 { 0. } else { ends[i - 1] };
                let u = (d - start) / (ends[i] - start);
                *p = std::array::from_fn(|j| line[i][j] + u * (line[i + 1][j] - line[i][j]));
            }
        }
        Self {
            probes,
            valid: !line.is_empty(),
            closed,
        }
    }

    pub(super) fn project(&self, trace: &Trace, age: usize, survival: f64) -> Mask {
        if !self.valid {
            return Mask([u32::MAX; 4]);
        }
        let (p, r) = trace.sample(age, survival);
        let mut mask = Mask::default();
        for (axis, points) in self.probes.iter().enumerate() {
            let mut bits = 0;
            for (k, &q) in points.iter().enumerate() {
                if squared(axis, p, q) <= r * r {
                    bits |= 1u32 << k;
                }
            }
            mask.0[axis] = bits;
        }
        mask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_triangle_samples_the_return_edge_in_each_projection() {
        let points = vec![[0., 0., 0.], [3., 0., 0.], [3., 4., 0.]];
        let open = Ribbon::new(points.clone(), false);
        let ring = Ribbon::new(points, true);
        // The final midpoint is half a probe spacing short of the seam.
        // The four perimeters are 12, 12, 8 and 6 respectively.
        assert_eq!(open.probes[0][31], [3., 4. - 7. / 64., 0.]);
        for axis in [0, 1] {
            let p = ring.probes[axis][31];
            assert!((p[0] - 0.1125).abs() < 1e-12);
            assert!((p[1] - 0.15).abs() < 1e-12);
        }
        assert_eq!(ring.probes[2][31][1], 8. / 64.);
        assert_eq!(ring.probes[3][31][0], 6. / 64.);
        assert!(!Ribbon::new(vec![], true).closed);
    }

    #[test]
    fn closed_gap_wraps_once_without_counting_missing_probes_twice() {
        // Three empty low bits and two high bits touch only on a ring.
        let mask = Mask([0x3fff_fff8, 0, u32::MAX, 1 << 15]);
        let mut open = Coverage::default();
        let mut ring = Coverage::default();
        mask.accumulate(&mut open, 1, false);
        mask.accumulate(&mut ring, 1, true);
        assert_eq!(open.gap, ring.gap);
        assert_eq!(open.longest, [3. / 32., 1., 0., 16. / 32.]);
        assert_eq!(ring.longest, [5. / 32., 1., 0., 31. / 32.]);
    }
}
