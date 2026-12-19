//! Whole-effect translation relative to a runtime anchor.
use super::{
    Vec3,
    geometry::{bezier, check_pos, distance, lerp},
};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::f64::consts::TAU;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Motion {
    Orbit {
        radius: f64,
        height: f64,
        phase_deg: f64,
        turns: i32,
    },
    Bezier {
        start: Vec3,
        control1: Vec3,
        control2: Vec3,
        end: Vec3,
        ping_pong: bool,
    },
    Polyline {
        points: Vec<Vec3>,
        ping_pong: bool,
    },
}
impl Motion {
    pub(super) fn offsets(self, duration: u32) -> Result<Vec<Vec3>> {
        ensure!(duration >= 2, "motion needs at least two ticks");
        let path = |points: &[Vec3], ping_pong: bool| -> Result<Vec<Vec3>> {
            ensure!(
                (2..=4096).contains(&points.len()),
                "expected 2..4096 path points"
            );
            ensure!(
                !ping_pong || duration >= 3,
                "ping_pong needs at least three ticks"
            );
            let mut lengths = vec![0.];
            let mut total = 0.;
            for pair in points.windows(2) {
                check_pos(pair[0])?;
                check_pos(pair[1])?;
                let segment = distance(pair[0], pair[1]);
                ensure!(segment > 0., "consecutive identical path points");
                total += segment;
                lengths.push(total);
            }
            Ok((0..duration)
                .map(|t| {
                    // The wrap from the last tick to zero is itself one time step.
                    let progress = if ping_pong {
                        let middle = duration / 2;
                        if t <= middle {
                            f64::from(t) / f64::from(middle)
                        } else {
                            f64::from(duration - t) / f64::from(duration - middle)
                        }
                    } else {
                        f64::from(t) / f64::from(duration - 1)
                    };
                    let target = total * progress;
                    let j = lengths
                        .partition_point(|d| *d < target)
                        .clamp(1, points.len() - 1);
                    lerp(
                        points[j - 1],
                        points[j],
                        (target - lengths[j - 1]) / (lengths[j] - lengths[j - 1]),
                    )
                })
                .collect())
        };
        match self {
            Self::Orbit {
                radius,
                height,
                phase_deg,
                turns,
            } => {
                ensure!(
                    radius > 0.
                        && radius <= 1e6
                        && height.abs() <= 1e6
                        && phase_deg.abs() <= 1e6
                        && turns != 0
                        && turns.unsigned_abs() < duration,
                    "invalid orbit radius, height, phase or turns"
                );
                Ok((0..duration)
                    .map(|t| {
                        let angle = phase_deg.to_radians()
                            + TAU * f64::from(turns) * f64::from(t) / f64::from(duration);
                        let (s, c) = libm::sincos(angle);
                        [radius * c, height, radius * s]
                    })
                    .collect())
            }
            Self::Bezier {
                start,
                control1,
                control2,
                end,
                ping_pong,
            } => {
                let control = [start, control1, control2, end];
                for p in control {
                    check_pos(p)?;
                }
                path(&bezier(control, 1025)?, ping_pong)
            }
            Self::Polyline { points, ping_pong } => path(&points, ping_pong),
        }
    }
}
