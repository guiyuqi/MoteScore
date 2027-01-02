//! Shared inspection windows. Gestures change the authored interval only on release.
use super::*;
use crate::studio::{assembly::hit, key_selection::Span};
use egui::{Painter, pos2};

pub(super) const SKY: Color32 = Color32::from_rgb(112, 193, 252);
pub(super) const RED: Color32 = Color32::from_rgb(255, 132, 121);
#[derive(Clone, Copy)]
enum Grip {
    Seek,
    Start,
    End,
    Body,
    Marker(usize),
}
pub(super) struct Drag {
    source: Vec<u8>,
    r: Rect,
    anchor: u32,
    grip: Grip,
    dt: i32,
}
pub(super) enum Action {
    None,
    Seek(u32),
    Window(u32, u32),
    Shift(usize, i32),
}
pub(super) struct Strip {
    r: Rect,
    left: f32,
    w: f32,
    top: f32,
    band: f32,
    view: Span,
    n: u32,
    resp: egui::Response,
    pub paint: Painter,
}
impl Strip {
    pub fn new(
        app: &mut Studio,
        ui: &mut Ui,
        h: f32,
        n: u32,
        label: &str,
        rows: [&str; 3],
    ) -> Self {
        let (r, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), h), egui::Sense::click_and_drag());
        hit(resp.clone(), label);
        let left = r.left() + 76.;
        let w = (r.right() - left - 8.).max(1.);
        let body = Rect::from_min_max(pos2(left, r.top()), r.max);
        if !app.ride.component.dragging() {
            app.tools.wheel(ui, body);
        }
        let view = app.tools.view;
        let p = ui.painter_at(r);
        p.rect_filled(r, 5, Color32::from_rgb(18, 26, 38));
        let out = Self {
            r,
            left,
            w,
            top: r.top() + 18.,
            band: ((h - 18.) / 3.).max(6.),
            view,
            n,
            resp,
            paint: p.with_clip_rect(body),
        };
        let font = FontId::proportional(12.);
        for (i, name) in rows.iter().enumerate() {
            p.text(
                pos2(r.left() + 7., out.y(i)),
                Align2::LEFT_CENTER,
                *name,
                font.clone(),
                if i == 0 { MINT } else { DIM },
            );
            out.paint.hline(
                body.x_range(),
                out.y(i) + out.band / 2.,
                (1., DIM.gamma_multiply(0.16)),
            );
        }
        let count = (view.len() - 1).clamp(1, (w / 54.).clamp(1., 7.) as u32);
        for j in 0..=count {
            let t = view.first + j * (view.len() - 1) / count;
            let x = out.x(t);
            out.paint
                .vline(x, r.y_range(), (1., DIM.gamma_multiply(0.14)));
            out.paint.text(
                pos2(
                    x.clamp(left + 12., (left + w - 12.).max(left + 12.)),
                    r.top() + 9.,
                ),
                Align2::CENTER_CENTER,
                t.to_string(),
                font.clone(),
                DIM,
            );
        }
        out
    }
    pub fn x(&self, t: u32) -> f32 {
        self.view.x(t, self.left, self.w)
    }
    pub fn y(&self, row: usize) -> f32 {
        self.top + self.band * (row as f32 + 0.5)
    }
    pub fn h(&self) -> f32 {
        self.band
    }
    pub fn dx(&self) -> f32 {
        self.w / (self.view.len() - 1).max(1) as f32
    }
    pub fn hover(&self) -> Option<(usize, u32)> {
        let p = self
            .resp
            .hover_pos()
            .filter(|p| p.x >= self.left && p.y >= self.top)?;
        Some((((p.y - self.top) / self.band).floor() as usize, self.at(p)))
    }
    pub fn hint(&self, msg: String) {
        self.resp.clone().on_hover_text(msg);
    }
    pub fn cursor(&self, t: u32) {
        self.paint.vline(self.x(t), self.r.y_range(), (1.5, GOLD));
    }
    pub fn label(&self, row: usize, text: &str) {
        self.paint.text(
            pos2(self.left + 5., self.y(row)),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(12.),
            DIM,
        );
    }
    fn at(&self, p: Pos2) -> u32 {
        self.view.time(p.x, self.left, self.w).min(self.n - 1)
    }
    // Markers are (row,tick), whose indices are returned to the caller.
    pub fn interact(
        &self,
        ui: &Ui,
        source: &[u8],
        drag: &mut Option<Drag>,
        span: (u32, u32),
        min: u32,
        markers: &[(usize, u32)],
    ) -> Action {
        let (mut a, mut b) = span;
        let mut result = Action::None;
        let stopped = self.resp.drag_stopped();
        let pos = self.resp.interact_pointer_pos();
        if ui.input(|i| !i.focused || i.key_pressed(egui::Key::Escape))
            || drag.as_ref().is_some_and(|d| {
                d.source != source
                    || d.r != self.r
                    || (!stopped && !ui.input(|i| i.pointer.primary_down()))
            })
        {
            *drag = None
        } else if let Some(p) = pos
            && self.resp.clicked()
        {
            let t = markers
                .iter()
                .find(|(row, t)| p.distance(pos2(self.x(*t), self.y(*row))) < 8.)
                .map_or(self.at(p), |m| m.1);
            result = Action::Seek(t);
        } else if let Some(p) = pos
            && self.resp.drag_started()
        {
            let p = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
            let grip = if p.x < self.left {
                Grip::Seek
            } else if (p.y - self.y(0)).abs() <= self.band / 2. {
                let (l, r) = (self.x(a), self.x(b));
                if (p.x - l).abs() < 8. && (p.x - l).abs() <= (p.x - r).abs() {
                    Grip::Start
                } else if (p.x - r).abs() < 8. {
                    Grip::End
                } else if (l..r).contains(&p.x) {
                    Grip::Body
                } else {
                    Grip::Seek
                }
            } else if let Some(i) = markers
                .iter()
                .position(|(row, t)| p.distance(pos2(self.x(*t), self.y(*row))) < 10.)
            {
                Grip::Marker(i)
            } else {
                Grip::Seek
            };
            *drag = Some(Drag {
                source: source.to_vec(),
                r: self.r,
                anchor: self.at(p),
                grip,
                dt: 0,
            });
        }
        if let Some(g) = drag {
            if let Some(p) = pos {
                g.dt = self.at(p) as i32 - g.anchor as i32;
            }
            let delta = g.dt;
            let before = (a, b);
            let min = min.min(b - a);
            match g.grip {
                Grip::Start => a = a.saturating_add_signed(delta).min(b - min),
                Grip::End => b = b.saturating_add_signed(delta).clamp(a + min, self.n - 1),
                Grip::Body => {
                    let len = b - a;
                    a = a.saturating_add_signed(delta).min(self.n - 1 - len);
                    b = a + len;
                }
                Grip::Seek => {
                    result = Action::Seek(g.anchor.saturating_add_signed(delta).min(self.n - 1))
                }
                Grip::Marker(i) => {
                    if let Some(&(row, t)) = markers.get(i) {
                        let at = t.saturating_add_signed(delta).min(self.n - 1);
                        self.paint
                            .circle_stroke(pos2(self.x(at), self.y(row)), 7., (2., GOLD));
                        if stopped && delta != 0 {
                            result = Action::Shift(i, delta)
                        }
                    }
                }
            }
            if stopped {
                *drag = None;
                if before != (a, b) {
                    result = Action::Window(a, b)
                }
            }
        }
        let rect = Rect::from_min_max(
            pos2(self.x(a), self.y(0) - self.band * 0.36),
            pos2(self.x(b).max(self.x(a) + 2.), self.y(0) + self.band * 0.36),
        );
        self.paint.rect_filled(rect, 3, MINT.gamma_multiply(0.32));
        for x in [rect.left(), rect.right()] {
            self.paint.vline(x, rect.y_range(), (2.5, MINT));
        }
        if rect.width() > 70. || drag.is_some() {
            self.paint.text(
                pos2(
                    rect.center()
                        .x
                        .clamp(self.left, (self.left + self.w).max(self.left)),
                    rect.center().y,
                ),
                Align2::CENTER_CENTER,
                format!("{a} – {b}"),
                FontId::monospace(11.),
                MINT,
            );
        }
        result
    }
}
