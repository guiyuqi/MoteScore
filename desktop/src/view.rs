use eframe::{
    egui::{self, Color32, Pos2, Rect, Vec2},
    egui_wgpu,
};
use mcfx::effect::Effect;

mod pose;
pub(crate) use pose::Pose;

pub type V = [f32; 3];
pub const AXES: [V; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
pub const COLORS: [Color32; 3] = [
    Color32::from_rgb(239, 130, 114),
    Color32::from_rgb(134, 213, 153),
    Color32::from_rgb(105, 172, 255),
];
pub fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
pub fn scale(a: V, k: f32) -> V {
    a.map(|x| x * k)
}
pub fn rotate([x, y, z]: V, angles: V) -> V {
    let [(sx, cx), (sy, cy), (sz, cz)] = angles.map(|a| a.to_radians().sin_cos());
    let (y, z) = (cx * y - sx * z, sx * y + cx * z);
    let (x, z) = (cy * x + sy * z, -sy * x + cy * z);
    [cz * x - sz * y, sz * x + cz * y, z]
}

const MAX_SITES: usize = 65536;
type Sprite = [f32; 8];

pub struct Pipeline {
    draw: wgpu::RenderPipeline,
    instances: wgpu::Buffer,
}
impl Pipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("view.wgsl"));
        let draw = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("MCFX / dust"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Sprite>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x4],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("MCFX / instances"),
            size: (MAX_SITES * std::mem::size_of::<Sprite>()) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        });
        Self { draw, instances }
    }
}
struct Points(Vec<Sprite>, u32);
impl egui_wgpu::CallbackTrait for Points {
    fn prepare(
        &self,
        _: &wgpu::Device,
        queue: &wgpu::Queue,
        _: &egui_wgpu::ScreenDescriptor,
        _: &mut wgpu::CommandEncoder,
        res: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let gpu = res.get::<Pipeline>().unwrap();
        queue.write_buffer(
            &gpu.instances,
            u64::from(self.1) * std::mem::size_of::<Sprite>() as u64,
            bytemuck::cast_slice(&self.0),
        );
        vec![]
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        res: &egui_wgpu::CallbackResources,
    ) {
        let gpu = res.get::<Pipeline>().unwrap();
        pass.set_pipeline(&gpu.draw);
        pass.set_vertex_buffer(0, gpu.instances.slice(..));
        pass.draw(0..6, self.1..self.1 + self.0.len() as u32);
    }
}

pub struct Scene<'a> {
    pub effect: &'a Effect,
    pub layers: Option<&'a std::collections::BTreeSet<String>>,
    pub child: Option<(&'a str, usize, Option<usize>)>,
    pub isolated: Option<usize>,
    pub painting: bool,
    pub finishing_window: Option<u32>,
    pub cohort: Option<(&'a str, u32)>,
    pub tick: u32,
    pub trail: bool,
    pub guide: bool,
    pub pose: Option<&'a Pose>,
    pub elapsed: u64,
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub target: V,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            target: [0.; 3],
            yaw: 0.45,
            pitch: 0.63,
            zoom: 1.0,
        }
    }
}
impl Camera {
    pub fn nova() -> Self {
        Self {
            target: [0.; 3],
            yaw: 0.58,
            pitch: 0.30,
            zoom: 1.18,
        }
    }
    pub fn view(&self, [x, y, z]: V) -> (Vec2, f32) {
        let (s, c) = self.yaw.sin_cos();
        let (u, v) = self.pitch.sin_cos();
        let (x, z) = (x * c - z * s, x * s + z * c);
        (Vec2::new(x, z * u - y * v), y * u + z * v)
    }
    pub fn depth(&self, p: V) -> f32 {
        self.view(add(p, scale(self.target, -1.))).1
    }
    pub fn base(&self, rect: Rect) -> f32 {
        rect.width().min(rect.height()) * self.zoom / 8.
    }
    pub fn project(&self, rect: Rect, p: V) -> (Pos2, f32) {
        let (xy, depth) = self.view(add(p, scale(self.target, -1.)));
        let scale = self.base(rect) / (1.0 - depth / 25.0).clamp(0.4, 2.0);
        (rect.center() + xy * scale, scale)
    }
    pub fn plane(&self, delta: Vec2) -> V {
        let (s, c) = self.yaw.sin_cos();
        let (u, v) = self.pitch.sin_cos();
        add(
            scale([c, 0., -s], delta.x),
            scale([s * u, -v, c * u], delta.y),
        )
    }
    fn drag(&mut self, delta: Vec2, invert_x: bool) {
        self.yaw += delta.x * if invert_x { -0.009 } else { 0.009 };
        self.pitch = (self.pitch + delta.y * 0.009).clamp(-1.56, 1.57);
    }
    pub fn navigate(&mut self, response: &egui::Response, invert_x: bool) {
        if response.dragged_by(egui::PointerButton::Primary) {
            self.drag(response.drag_delta(), invert_x);
        } else if response.dragged() {
            self.target = add(
                self.target,
                self.plane(-response.drag_delta() / self.base(response.rect)),
            );
        }
        if response.hovered() {
            self.zoom = (self.zoom
                * response
                    .ctx
                    .input(|i| (i.smooth_scroll_delta.y * 0.0025).exp()))
            .clamp(0.08, 12.);
        }
    }
    pub fn arrangement(
        &self,
        ui: &egui::Ui,
        rect: Rect,
        doc: &mcfx::scene::Scene,
        lib: &mcfx::scene::Library,
        playback: (
            u32,
            &std::collections::VecDeque<mcfx::scene::runtime::Cursor>,
        ),
        view: mcfx::planning::View,
    ) -> anyhow::Result<bool> {
        let painter = ui.painter_at(rect);
        for n in -10..=10 {
            let a = n as f32;
            for segment in [[[a, 0., -10.], [a, 0., 10.]], [[-10., 0., a], [10., 0., a]]] {
                let shade = if n == 0 {
                    Color32::from_rgb(54, 77, 99)
                } else {
                    Color32::from_rgb(28, 40, 55)
                };
                painter.line_segment(segment.map(|v| self.project(rect, v).0), (1., shade));
            }
        }
        let mut sprites = vec![];
        let mut limited = false;
        let (tick, history) = playback;
        for age in 0..5 {
            let t = if !history.is_empty() {
                let Some(c) = history.get(age as usize) else {
                    break;
                };
                c.pos
            } else if let Some(t) = tick.checked_sub(age) {
                t
            } else if doc.looping {
                (tick + doc.duration_ticks - age % doc.duration_ticks) % doc.duration_ticks
            } else {
                break;
            };
            let sites = if let Some(c) = history.get(age as usize) {
                doc.instance_frame(lib, c, view, None)?
            } else {
                doc.frame_at(lib, t, view)?
            };
            if sprites.len() + sites.len() > MAX_SITES {
                limited = true;
                break;
            }
            for site in sites {
                let (p, k) = self.project(rect, site.position.map(|x| x as f32));
                let xy = (p - rect.center()) * 2. / rect.size();
                let sz = (k * site.dust.scale as f32 * 0.19).clamp(8., 64.);
                let [r, g, b] = site.dust.color.map(|n| n as f32);
                sprites.push([
                    xy.x,
                    -xy.y,
                    sz / rect.width(),
                    sz / rect.height(),
                    r,
                    g,
                    b,
                    if age == 0 {
                        1.
                    } else {
                        0.59 - 0.095 * age as f32
                    },
                ]);
            }
        }
        if !sprites.is_empty() {
            sprites.reverse();
            painter.add(egui_wgpu::Callback::new_paint_callback(
                rect,
                Points(sprites, 0),
            ));
        }
        Ok(limited)
    }
    pub fn show(&self, ui: &egui::Ui, rect: Rect, scene: Scene<'_>) -> anyhow::Result<()> {
        let Scene {
            effect,
            layers,
            cohort,
            isolated,
            painting,
            finishing_window,
            child,
            tick,
            trail,
            guide,
            pose,
            elapsed,
        } = scene;
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0, Color32::from_rgb(12, 17, 25));
        for n in -16..=16 {
            let col = if n == 0 {
                Color32::from_rgb(56, 76, 90)
            } else if n % 2 == 0 {
                Color32::from_rgb(33, 44, 57)
            } else {
                Color32::from_rgb(22, 31, 43)
            };
            let p = n as f32 / 2.;
            for line in [[[p, 0., -8.], [p, 0., 8.]], [[-8., 0., p], [8., 0., p]]] {
                painter.line_segment(line.map(|v| self.project(rect, v).0), (1., col));
            }
        }
        let path = effect.path();
        if guide && isolated.is_none() && !path.is_empty() {
            let screen = |p: &[f64; 3]| self.project(rect, p.map(|n| n as f32)).0;
            let mut pts: Vec<_> = path
                .iter()
                .step_by(path.len().div_ceil(1200))
                .map(screen)
                .collect();
            pts.push(screen(path.last().unwrap()));
            if effect.closed_path {
                pts.push(screen(&path[0]));
            }
            painter.add(egui::Shape::line(
                pts,
                (1.8, Color32::from_rgb(48, 143, 149)),
            ));
            painter.circle_stroke(screen(&path[tick as usize]), 7., (1.5, Color32::WHITE));
            let center = self.project(rect, [0.; 3]).0;
            painter.circle_stroke(center, 6., (1.5, Color32::GOLD));
            painter.text(
                center + Vec2::new(0., 10.),
                egui::Align2::CENTER_TOP,
                if pose.is_some() { "" } else { "锚点" },
                egui::FontId::proportional(13.),
                Color32::GOLD,
            );
        }
        let mesh = pose
            .map(|p| p.project(self, rect, elapsed))
            .unwrap_or_default();
        let mut front = Vec::new();
        let mut back = Vec::new();
        let mut count = 0;
        let mut limited = false;
        let mut recent = std::collections::HashMap::new();
        for age in 0..finishing_window.unwrap_or(if trail { 10 } else { 1 }) {
            let Some(t) = tick.checked_sub(age) else {
                break;
            };
            // The inspector draws the selected trajectory and body directly,
            // including physical samples which visual LOD has culled.
            if isolated.is_some() {
                break;
            }
            let mut sites = if let Some((id, batch, origin)) = child {
                effect
                    .child_samples(id, t)
                    .iter()
                    .filter(|s| s.batch == batch && origin.is_none_or(|n| s.origin == n))
                    .map(|s| mcfx::effect::Site {
                        emitter: id,
                        index: s.ray as u32,
                        position: s.position,
                        dust: s.dust,
                    })
                    .collect()
            } else if let Some((id, b)) = cohort {
                for p in effect.batch_positions(id, b, t) {
                    let (xy, _) = self.project(rect, p.map(|x| x as f32));
                    painter.circle_filled(
                        xy,
                        if age == 0 { 4. } else { 2. },
                        Color32::from_rgb(239, 184, 82),
                    );
                }
                continue;
            } else {
                effect.frame(t)?
            };
            if let Some(ids) = layers {
                sites.retain(|s| ids.contains(s.emitter));
            }
            if t == tick {
                count = sites.len();
            }
            // Interleaved strokes may be absent from the current tick. Show
            // one complete emission per layer, retaining all duplicate sites
            // in that emission. This is an edit aid, never a playback cache.
            if finishing_window.is_some() {
                sites.retain(|s| *recent.entry(s.emitter).or_insert(t) == t);
            }
            if sites.len() + front.len() + back.len() > MAX_SITES {
                limited = true;
                break;
            }
            for site in sites {
                let point = site.position.map(|v| v as f32);
                let (p, scale) = self.project(rect, point);
                if age == 0 && !site.dust.kind.dust() && site.dust.count == 0 && site.index < 384 {
                    let q = std::array::from_fn(|i| point[i] + site.dust.delta[i] as f32 * 6.);
                    painter.line_segment(
                        [p, self.project(rect, q).0],
                        (1., Color32::from_rgba_unmultiplied(167, 214, 254, 110)),
                    );
                }
                let sprites = if pose.is_some() && mesh.behind(p, self.depth(point)) {
                    &mut back
                } else {
                    &mut front
                };
                let xy = (p - rect.center()) * 2. / rect.size();
                let sz = if finishing_window.is_some() {
                    (scale * site.dust.scale as f32 * 0.38).clamp(5., 95.)
                } else {
                    (scale * site.dust.scale as f32 * 0.24).clamp(10., 82.)
                };
                let [r, g, b] = site.dust.color.map(|v| v as f32);
                let alpha = if age == 0 || finishing_window.is_some() {
                    1.
                } else {
                    0.66 * (1. - age as f32 / 10.)
                };
                sprites.push([
                    xy.x,
                    -xy.y,
                    sz / rect.width(),
                    sz / rect.height(),
                    r,
                    g,
                    b,
                    alpha,
                ]);
            }
        }
        let draw = |mut sprites: Vec<Sprite>, start| {
            if !sprites.is_empty() {
                sprites.reverse();
                painter.add(egui_wgpu::Callback::new_paint_callback(
                    rect,
                    Points(sprites, start),
                ));
            }
        };
        let combined = front.len() + back.len();
        let split = back.len() as u32;
        draw(back, 0);
        mesh.paint(&painter);
        draw(front, split);
        let font = egui::FontId::proportional(14.);
        let text = Color32::from_rgb(144, 166, 185);
        painter.text(
            rect.left_top() + Vec2::splat(18.),
            egui::Align2::LEFT_TOP,
            if let Some(id) = isolated {
                format!("独奏   /   粒子 #{id}")
            } else if let Some(n) = finishing_window.filter(|n| *n > 1) {
                let suffix = if limited { " · 显示已截断" } else { "" };
                format!("本刻 {count} 点   ·   近 {n} 刻各层最新一批共 {combined} 点{suffix}")
            } else {
                format!(
                    "透视   /   当前 {count} 个发射点{}",
                    if limited {
                        "   ·   残影已截断"
                    } else {
                        ""
                    }
                )
            },
            font.clone(),
            text,
        );
        if !painting {
            painter.text(
                rect.left_bottom() + Vec2::new(18., -15.),
                egui::Align2::LEFT_BOTTOM,
                "空白旋转   ·   右键平移   ·   滚轮缩放   ·   每格 1 方块",
                font.clone(),
                text,
            );
        }
        let center = rect.right_bottom() - Vec2::splat(55.);
        for (i, name) in ["X", "Y", "Z"].into_iter().enumerate() {
            let c = COLORS[i];
            let delta = self.view(AXES[i]).0;
            painter.line_segment([center, center + delta * 26.], (2., c));
            painter.text(
                center + delta * 36.,
                egui::Align2::CENTER_CENTER,
                name,
                font.clone(),
                c,
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn horizontal_inversion_keeps_pitch() {
        let mut a = Camera::default();
        let mut b = Camera::default();
        let yaw = a.yaw;
        a.drag(Vec2::new(20., 10.), false);
        b.drag(Vec2::new(20., 10.), true);
        assert!(a.yaw > yaw && b.yaw < yaw);
        assert_eq!(a.pitch, b.pitch);
        assert_eq!(a.zoom, b.zoom);
    }
}
