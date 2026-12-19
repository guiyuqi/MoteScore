//! Read-only companion for content/poses. Keep the same pivots and signs as poses.js.
use super::{Camera, V, add, rotate, scale};
use anyhow::{Result, ensure};
use eframe::egui::{Color32, Mesh as Triangles, Painter, Pos2, Rect};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Stand {
    show_arms: bool,
    no_base_plate: bool,
    invisible: bool,
    marker: bool,
    small: bool,
}

#[derive(Deserialize)]
struct Frame {
    ticks: u32,
    #[serde(default)]
    pose: BTreeMap<String, V>,
}

#[derive(Deserialize)]
pub(crate) struct Pose {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    stand: Stand,
    #[serde(default)]
    rotation: f32,
    #[serde(default)]
    equipment: serde_json::Value,
    frames: Vec<Frame>,
    #[serde(skip)]
    ends: Vec<u64>,
}

impl Pose {
    pub fn parse(id: &str, data: &[u8]) -> Result<Self> {
        let mut pose: Self = serde_json::from_slice(data)?;
        ensure!(pose.id == id, "姿势 ID 与文件名不匹配");
        ensure!(!pose.frames.is_empty(), "姿势至少需要一帧");
        ensure!(pose.rotation.is_finite(), "朝向角度无效");
        let mut end = 0;
        for frame in &pose.frames {
            ensure!(frame.ticks > 0, "姿势帧时长必须是正整数");
            ensure!(
                frame.pose.values().flatten().all(|angle| angle.is_finite()),
                "关节角度无效"
            );
            end += u64::from(frame.ticks);
            pose.ends.push(end);
        }
        Ok(pose)
    }

    pub fn frame(&self, tick: u64) -> usize {
        let t = tick % self.ends.last().unwrap();
        self.ends.partition_point(|&end| end <= t)
    }

    pub fn span(&self, tick: u64) -> (usize, u64) {
        let frame = self.frame(tick);
        let left = self.ends[frame] - tick % self.ends.last().unwrap();
        (frame, left)
    }

    pub fn status(&self, tick: u64) -> String {
        let hint = if self.stand.marker || self.stand.invisible {
            " · 隐身参考线"
        } else {
            ""
        };
        format!(
            "{}   {}/{} 帧{hint}",
            self.label,
            self.frame(tick) + 1,
            self.frames.len()
        )
    }

    fn parts(&self, tick: u64) -> Vec<[V; 8]> {
        let pose = &self.frames[self.frame(tick)].pose;
        let k = if self.stand.small { 0.5 } else { 1. } / 16.;
        let mut boxes = vec![];
        let mut part = |name: &str, pivot: V, offset: V, size: V| {
            let [x, y, z] = pose.get(name).copied().unwrap_or_default();
            boxes.push(std::array::from_fn(|i| {
                let local = std::array::from_fn(|j| {
                    offset[j] + size[j] * if i & (1 << j) == 0 { -0.5 } else { 0.5 }
                });
                let p = add(rotate(local, [x, -y, -z]), pivot);
                scale(rotate(p, [0., -self.rotation, 0.]), k)
            }));
        };
        let head = [0., 22., 0.];
        let body = [0., 23., 0.];
        part("Head", head, [0., 3.5, 0.], [2., 7., 2.]);
        if self.equipment["head"].is_object() {
            part("Head", head, [0., 5., 0.], [10.; 3]);
        }
        part("Body", body, [0., -11., 0.], [8., 2., 2.]);
        part("Body", body, [0., -1.5, 0.], [12., 3., 3.]);
        for (side, arm, leg) in [(1., "LeftArm", "LeftLeg"), (-1., "RightArm", "RightLeg")] {
            part("Body", body, [side * 2., -6.5, 0.], [2., 7., 2.]);
            if self.stand.show_arms {
                part(arm, [side * 6., 21., 0.], [0., -4., 0.], [2., 12., 2.]);
            }
            part(leg, [side * 2., 11., 0.], [0., -5.5, 0.], [2., 11., 2.]);
        }
        if !self.stand.no_base_plate {
            part("", [0.; 3], [0., -0.5, 0.], [12., 1., 12.]);
            part("", [0.; 3], [0., -0.5, 10.], [2., 1., 4.]);
        }
        boxes
    }

    pub(super) fn project(&self, camera: &Camera, rect: Rect, tick: u64) -> Mesh {
        let mut mesh = Mesh {
            wire: self.stand.marker || self.stand.invisible,
            ..Default::default()
        };
        let boxes = self.parts(tick);
        for (i, corners) in boxes.iter().enumerate() {
            let stone = !self.stand.no_base_plate && i + 2 >= boxes.len();
            let screen = corners.map(|p| camera.project(rect, p).0);
            for j in 0..3 {
                let a = 1 << ((j + 1) % 3);
                let b = 1 << ((j + 2) % 3);
                for side in [0, 1 << j] {
                    let mut ids = [side, side | a, side | a | b, side | b];
                    if side == 0 {
                        ids.reverse();
                    }
                    let quad = ids.map(|k| screen[k]);
                    let ab = quad[1] - quad[0];
                    let ad = quad[3] - quad[0];
                    if ab.x * ad.y - ab.y * ad.x >= 0. {
                        continue;
                    }
                    let edge = add(corners[1 << j], scale(corners[0], -1.));
                    let len = edge.iter().map(|v| v * v).sum::<f32>().sqrt();
                    let [x, y, z] = scale(edge, if side == 0 { -1. / len } else { 1. / len });
                    let light = (0.70 + 0.31 * y - 0.20 * x + 0.14 * z).clamp(0.34, 1.);
                    let base = if stone {
                        Color32::from_rgb(171, 194, 214)
                    } else {
                        Color32::from_rgb(250, 195, 121)
                    };
                    let depth = ids.map(|k| camera.depth(corners[k])).iter().sum::<f32>() / 4.;
                    mesh.faces.push(Face {
                        quad,
                        depth,
                        color: Color32::from_rgb(
                            (base.r() as f32 * light) as u8,
                            (base.g() as f32 * light) as u8,
                            (base.b() as f32 * light) as u8,
                        ),
                    });
                }
            }
        }
        mesh.faces.sort_by(|a, b| a.depth.total_cmp(&b.depth));
        mesh
    }
}

struct Face {
    quad: [Pos2; 4],
    depth: f32,
    color: Color32,
}

#[derive(Default)]
pub(super) struct Mesh {
    wire: bool,
    faces: Vec<Face>,
}

impl Mesh {
    // Split the glow pass at the local depth of the stand, including partially covered sprites.
    pub fn behind(&self, p: Pos2, depth: f32) -> bool {
        !self.wire
            && self.faces.iter().rev().any(|f| {
                f.depth > depth
                    && (0..4).all(|i| {
                        let a = f.quad[i];
                        let d = f.quad[(i + 1) % 4] - a;
                        d.x * (p.y - a.y) <= d.y * (p.x - a.x)
                    })
            })
    }
    pub fn paint(self, painter: &Painter) {
        for f in self.faces {
            // Projected side faces can be almost edge-on. Open segments avoid long
            // miter spikes at acute angles, while the two triangles stay inside the quad.
            let stroke = if self.wire {
                (1., Color32::from_rgb(93, 156, 184))
            } else {
                let mut fill = Triangles::default();
                for p in f.quad {
                    fill.colored_vertex(p, f.color);
                }
                fill.add_triangle(0, 1, 2);
                fill.add_triangle(0, 2, 3);
                painter.add(fill);
                (0.65, Color32::from_black_alpha(95))
            };
            for i in 0..4 {
                painter.line_segment([f.quad[i], f.quad[(i + 1) % 4]], stroke);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn particle_depth_and_invisible_reference() -> Result<()> {
        let mut pose = Pose::parse("p", br#"{"id":"p","frames":[{"ticks":1}]}"#)?;
        let camera = Camera {
            yaw: 0.,
            pitch: 0.,
            ..Default::default()
        };
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(800., 600.));
        let p = camera.project(rect, [0., 21. / 16., 0.]).0;
        let mesh = pose.project(&camera, rect, 0);
        assert!(mesh.behind(p, -1.));
        assert!(!mesh.behind(p, 1.));
        assert!(!mesh.behind(rect.left_top(), -1.));
        pose.stand.invisible = true;
        assert!(!pose.project(&camera, rect, 0).behind(p, -1.));
        Ok(())
    }

    #[test]
    fn pose_duration_rotation_and_visibility() -> Result<()> {
        let data = br#"{"id":"pose","rotation":90,"stand":{"small":true,"show_arms":true,"no_base_plate":true},
          "frames":[{"ticks":2},{"ticks":3,"pose":{"Head":[90,0,0]}}]}"#;
        let pose = Pose::parse("pose", data)?;
        assert_eq!(
            [0, 1, 2, 4, 5, 12].map(|t| pose.frame(t)),
            [0, 0, 1, 1, 0, 1]
        );
        let boxes = pose.parts(2);
        assert_eq!(boxes.len(), 9);
        let center = scale(add(boxes[0][0], boxes[0][7]), 0.5);
        assert!(
            center
                .iter()
                .zip([-3.5 / 32., 22. / 32., 0.])
                .all(|(a, b)| (a - b).abs() < 1e-5)
        );
        assert!(Pose::parse("other", data).is_err());
        for bad in [
            r#"[]"#,
            r#"[{"ticks":0}]"#,
            r#"[{"ticks":1,"pose":{"Head":[1,2]}}]"#,
        ] {
            assert!(
                Pose::parse(
                    "pose",
                    format!(r#"{{"id":"pose","frames":{bad}}}"#).as_bytes()
                )
                .is_err()
            );
        }
        Ok(())
    }
}
