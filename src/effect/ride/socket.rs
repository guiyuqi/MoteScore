//! Socket samples are calculated on the authoring clock, independently of
//! source visibility and the final cadence of particle commands.
use super::super::{Source, morph, skeleton::Skeleton, stroke::Stroke};
use super::*;

fn axes(tangent: Vec3, normal: Vec3) -> LayerMap {
    let x = unit(tangent).unwrap_or([1., 0., 0.]);
    let z = unit(cross(x, normal))
        .or_else(|| unit(cross(x, [0., 0., 1.])))
        .unwrap_or([0., 1., 0.]);
    LayerMap::basis([x, cross(z, x), z])
}

impl Socket {
    fn frames(&self, e: &Emitter, n: u32, work: &mut usize) -> Result<Vec<LayerMap>> {
        let kind = |wanted: &str| match &e.source {
            Source::Generator { kind, settings } if kind == wanted => Ok(settings.clone()),
            _ => anyhow::bail!("挂点需要 {wanted} 图层"),
        };
        let mut charge = |amount: usize| -> Result<()> {
            *work = work
                .checked_sub(amount.saturating_mul(n as usize))
                .context("挂点计算量过大，请减少挂点或时长")?;
            Ok(())
        };
        if let Some(arc) = self.arc {
            ensure!((0.0..=1.).contains(&arc), "笔触位置越界");
            let p: Stroke = serde_json::from_value(kind("ink_stroke")?)?;
            p.validate(n)?;
            ensure!(
                p.bind.is_none() && p.drives.is_empty(),
                "弧长挂点需要独立笔触，请先解除柔性父子关联与共享风场"
            );
            charge(
                129 + p.points.len() * 16 + p.rig.as_ref().map_or(0, |rig| rig.joints.len() * 129),
            )?;
            return Ok((0..n)
                .map(|t| {
                    let samples = p.centerline_at(t, 129);
                    let s = arc * 128.;
                    let k = (s as usize).min(127);
                    axes(sub(samples[k + 1], samples[k]), [0., 1., 0.])
                        .shift(samples[k].between(samples[k + 1], s - k as f64))
                })
                .collect());
        }
        if let Some(uv) = self.uv {
            ensure!(uv.iter().all(|u| (0.0..=1.).contains(u)), "UV 越界");
            let s: morph::Settings = serde_json::from_value(kind("surface")?)?;
            ensure!(e.seam.is_none(), "请在连接前的独立曲面上设置 UV 挂点");
            charge(64)?;
            let s = s.lower(n)?;
            return Ok((0..n)
                .map(|t| {
                    let net = s.controls(t);
                    let d = |i: usize| {
                        let mut a = uv;
                        let mut b = uv;
                        a[i] = (uv[i] - 0.001).max(0.);
                        b[i] = (uv[i] + 0.001).min(1.);
                        sub(morph::patch(&net, b), morph::patch(&net, a))
                    };
                    axes(d(0), cross(d(1), d(0))).shift(morph::patch(&net, uv))
                })
                .collect());
        }
        if let Some(i) = self.joint {
            let rig: Skeleton = serde_json::from_value(kind("skeleton")?)?;
            rig.validate(n)?;
            ensure!(i < rig.joints.len(), "骨架挂点关节不存在");
            charge(rig.joints.len() * 64)?;
            return Ok(rig.joint_poses(n, i));
        }
        Ok(vec![])
    }
}

impl Plan {
    pub(super) fn register(
        &mut self,
        r: &Response,
        track: &Track,
        layers: &[Emitter],
        n: u32,
        work: &mut usize,
    ) -> Result<Option<Vec<Pose>>> {
        let s = r.socket.clone().unwrap_or_default();
        let selectors = s.uv.is_some() as u32 + s.joint.is_some() as u32 + s.arc.is_some() as u32;
        ensure!(
            valid_vec(s.offset) && selectors <= 1 && (selectors == 0 || s.layer.is_some()),
            "挂点位置或部位无效"
        );
        let mut frames = Vec::with_capacity(n as usize);
        if let Some(id) = &s.layer {
            ensure!(
                track.members.iter().any(|m| &m.layer == id),
                "挂点必须属于来源轨迹成员"
            );
            let binding = self.bindings.get(id).context("挂点未绑定")?;
            let e = layers
                .iter()
                .find(|e| e.id == *id)
                .context("缺少挂点图层")?;
            ensure!(e.modifiers.is_empty(), "挂点需要单个成员，请先展开环形阵列");
            e.transform.validate(n)?;
            let parts = s.frames(e, n, work)?;
            for t in 0..n {
                let (pos, axes) = binding.at(t);
                let local = self.clocks.get(id).map_or(t, |c| c.local(t, n));
                let base = axes.shift(pos).compose(e.transform.maps(local, [0.; 3]).0);
                frames.push(parts.get(local as usize).map_or(base, |p| base.compose(*p)));
            }
        } else {
            frames.extend(
                self.paths[&r.source]
                    .iter()
                    .map(|p| p.axes.shift(p.position)),
            );
        }
        let points = r.socket.as_ref().map(|_| {
            frames
                .iter()
                .map(|ax| Pose {
                    position: ax.point(s.offset),
                    axes: *ax,
                })
                .collect()
        });
        self.sockets.insert(r.id.clone(), frames.into());
        Ok(points)
    }
}
