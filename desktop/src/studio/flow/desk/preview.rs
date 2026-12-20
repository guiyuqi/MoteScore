use super::*;
impl Desk {
    pub(super) fn canvas(&mut self, ui: &mut Ui, invert: bool) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if !self.handles(ui, &response) {
            self.camera.navigate(&response, invert);
        }
        if response.double_clicked() {
            self.reset_camera();
        }
        let multi = self.multi();
        let (doc, run) = if multi {
            (&self.test, &self.test_run)
        } else {
            (&self.scene, &self.run)
        };
        let cam = self.camera;
        let painting = ui.painter_at(rect);
        let project = |v| cam.project(rect, v).0;
        if !self.large {
            let n = (14. / cam.zoom).ceil().clamp(10., 96.) as i32;
            let j = if multi && cam.zoom < 0.18 {
                4
            } else if multi && cam.zoom < 0.38 {
                2
            } else {
                1
            };
            for i in (-n..=n).filter(|i| i % j == 0) {
                let a = i as f32;
                let b = n as f32;
                let color = if i == 0 {
                    Color32::from_rgb(42, 62, 81)
                } else {
                    Color32::from_rgb(24, 39, 56)
                };
                for [x, y] in [[[a, 0., -b], [a, 0., b]], [[-b, 0., a], [b, 0., a]]] {
                    painting.line_segment([project(x), project(y)], (0.8, color));
                }
            }
        }
        if let Err(e) = self.player.battle(doc, &self.lib, run, self.t) {
            self.error = Some(format!("{e:#}"));
        }
        let atlas = self
            .atlas
            .get_or_insert_with(|| Atlas::upload(ui.ctx(), None));
        self.player.paint(ui, rect, cam, atlas);
        if self.large {
            return;
        }
        // The cross is an editor overlay. Never synthesize a missing contour.
        let r = &self.doc;
        let frame = if self.t < r.delay {
            self.t
        } else if r.warning() && self.t >= r.event() {
            r.event()
        } else {
            r.delay + (self.t - r.delay).min(r.span - 1) / r.every * r.every
        };
        // Mark only samples that survived scheduling. In a gap, retain the
        // last scheduled sample until the next emission boundary.
        if multi {
            let mut contours = vec![vec![]; doc.casts.len()];
            if let Err(e) = run.visit_frame(doc, &self.lib, frame, |slot, point| {
                if point.emitter != "strike" {
                    contours[slot].push((point.index, project(point.position.map(|x| x as f32))));
                }
            }) {
                self.error = Some(e.to_string());
            }
            let [red, green, blue] = r.color.map(|c| (c * 255.) as u8);
            let color = if r.warning() && frame == r.event() {
                PAPER
            } else {
                Color32::from_rgb(red, green, blue)
            };
            for mut points in contours {
                if r.warning() && points.len() >= 3 {
                    points.sort_unstable_by_key(|p| p.0);
                    painting.add(egui::Shape::closed_line(
                        points.iter().map(|p| p.1).collect(),
                        (1., color.gamma_multiply(0.32)),
                    ));
                }
                for (_, center) in points {
                    painting.circle_filled(center, 4.2, color.gamma_multiply(0.22));
                    painting.rect_filled(
                        Rect::from_center_size(center, Vec2::splat(3.5)),
                        0.5,
                        color,
                    );
                }
            }
        }
        let missed = &run.rows[frame as usize].missed;
        for (i, cast) in doc.casts.iter().enumerate() {
            if cast.anchor.is_some() {
                overlay(&painting, cam, rect, cast, self.t, !multi);
                continue;
            }
            let origin = std::array::from_fn(|j| (cast.offset[j] + r.offset[j]) as f32);
            let center = project(origin);
            let hidden = missed.contains(&(i + 1));
            for axis in [vec2(1., 0.), vec2(0., 1.)] {
                let d = if hidden {
                    vec2(1., axis.x - axis.y) * 6.
                } else {
                    axis * 4.
                };
                painting.line_segment(
                    [center - d, center + d],
                    (1.8, if hidden { AMBER } else { DIM }),
                );
            }
            if hidden {
                painting.text(
                    center + vec2(0., 12.),
                    Align2::CENTER_TOP,
                    format!("{}", i + 1),
                    FontId::proportional(13.),
                    AMBER,
                );
            }
            if !multi && r.kind == 0 && self.task == 0 && self.tools[0] == 0 {
                let end = project([origin[0] + r.radius as f32, origin[1], origin[2]]);
                painting.extend(egui::Shape::dashed_line(&[center, end], (1., DIM), 4., 4.));
                painting.text(
                    center + (end - center) * 0.5 - vec2(0., 10.),
                    Align2::CENTER_BOTTOM,
                    format!(
                        "{} 格",
                        egui::emath::format_with_minimum_decimals(r.radius, 0)
                    ),
                    FontId::proportional(15.),
                    PAPER,
                );
            }
        }
    }
    pub(super) fn strip(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui
                .add_sized(
                    [76., 31.],
                    Button::new(if self.playing { "暂停" } else { "播放" }).fill(TILE),
                )
                .on_hover_text("空格")
                .clicked()
            {
                self.play();
            }
            ui.label(
                RichText::new(format!("{} t  /  {:.2} 秒", self.t, self.t as f32 / 20.)).size(16.),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let event = self.doc.event();
                if ui
                    .button(format!(
                        "{}   {event} t",
                        if self.doc.warning() {
                            "命中"
                        } else {
                            "触发"
                        }
                    ))
                    .clicked()
                {
                    self.seek(event);
                }
                if let Some(t) = self.doc.binding.as_ref().and_then(|b| b.lock)
                    && ui.button(format!("锁定  {t} t")).clicked()
                {
                    self.seek(t);
                }
                if ui.small_button("起点").clicked() {
                    self.seek(0);
                }
            });
        });
        ui.add_space(5.);
        let (rect, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::click_and_drag());
        let len = self.doc.end();
        if (res.clicked() || res.dragged())
            && let Some(p) = res.interact_pointer_pos()
        {
            self.seek(((p.x - rect.left()) / rect.width() * len as f32) as u32);
        }
        let r = &self.doc;
        let x = |t: u32| rect.left() + rect.width() * t as f32 / len as f32;
        let paint = ui.painter();
        paint.rect_filled(rect, 5., TILE);
        paint.rect_filled(
            Rect::from_min_max(
                pos2(x(r.delay), rect.top()),
                pos2(x(r.delay + r.span), rect.bottom()),
            ),
            3.,
            Color32::from_rgb(68, 55, 43),
        );
        let run = if self.multi() {
            &self.test_run
        } else {
            &self.run
        };
        for t in 0..len {
            let row = &run.rows[t as usize];
            if row.demand > 0 {
                let color = if !row.missed.is_empty() {
                    Color32::from_rgb(255, 124, 91)
                } else if r.warning() && t == r.event() {
                    PAPER
                } else {
                    AMBER
                };
                paint.vline(x(t), rect.y_range(), (2., color));
            }
        }
        if let Some(t) = r.binding.as_ref().and_then(|b| b.lock) {
            paint.vline(x(t), rect.y_range(), (3., Color32::from_rgb(142, 188, 255)));
        }
        let p = pos2(x(self.t), rect.top());
        paint.vline(p.x, rect.y_range(), (2., MINT));
        paint.add(egui::Shape::convex_polygon(
            vec![p - vec2(6., 0.), p + vec2(6., 0.), p + vec2(0., 7.)],
            MINT,
            Stroke::NONE,
        ));
        ui.horizontal(|ui| {
            ui.colored_label(DIM, "0 t");
            if self.multi() && run.summary["missed_frames"] != 0 {
                ui.colored_label(AMBER, "红线为停发时刻");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.colored_label(DIM, format!("{len} t   ·   {:.2} 秒", len as f32 / 20.));
            });
        });
    }
}
