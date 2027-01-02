use super::*;

impl Studio {
    pub(in crate::studio::ride::component) fn wake_lane(
        &mut self,
        ui: &mut Ui,
        h: f32,
        n: u32,
        c: &Definition,
    ) {
        let lane = window::Strip::new(
            self,
            ui,
            h,
            n,
            "运动事件时间条",
            ["触发时窗", "接触", "反馈"],
        );
        let d = &mut self.ride.component.wake;
        let Some(rule) = c.wakes.get(d.active) else {
            lane.label(1, "选「触水」等条件添加规则");
            lane.cursor(self.tick);
            return;
        };
        let active = d.active;
        let mut markers = Vec::new();
        let width = lane.dx().max(1.);
        if d.revision == self.snapshot {
            for hit in d.hits(rule) {
                let t = tick(&hit["tick"]);
                let (a, b) = (tick(&hit["start"]), tick(&hit["end"]));
                let points = tick(&hit["points"]);
                let tint = if points > 0 { SKY } else { RED };
                lane.paint
                    .circle_filled(pos2(lane.x(t), lane.y(1)), 4.5, tint);
                if a < n && b >= a {
                    let y = lane.y(2);
                    lane.paint.rect_filled(
                        Rect::from_min_max(
                            pos2(lane.x(a) - width * 0.5, y - lane.h() * 0.26),
                            pos2(lane.x(b) + width * 0.5, y + lane.h() * 0.26),
                        ),
                        2,
                        tint.gamma_multiply(0.42),
                    );
                    for t in [a, b] {
                        lane.paint.circle_filled(pos2(lane.x(t), y), 3.8, GOLD);
                        markers.push((2, t));
                    }
                }
                if let Some((row, at)) = lane.hover()
                    && ((row == 1 && (lane.x(at) - lane.x(t)).abs() < 6.)
                        || (row == 2 && (a..=b).contains(&at)))
                {
                    let names = hit["members"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("、");
                    lane.hint(format!("{names} · 第 {t} 刻触发\n反馈 {a}–{b} 刻，共 {points} 点。拖金点调整整条规则。"));
                }
            }
            if markers.is_empty() {
                lane.label(2, "该规则目前没有反馈时段")
            }
        }
        let action = lane.interact(
            ui,
            &self.snapshot,
            &mut d.slide,
            bounds(rule, n),
            0,
            &markers,
        );
        if d.slide.is_some() {
            self.running = false;
        }
        let mut next = rule.clone();
        match action {
            window::Action::Window(a, b) => {
                next.start = a;
                next.end = (b < n - 1).then_some(b);
                self.commit_wake(c, active, next);
            }
            window::Action::Seek(t) => self.jump(t),
            window::Action::Shift(i, delta) => {
                if i % 2 == 0 {
                    next.delay = rule.delay.saturating_add_signed(delta).min(320);
                } else {
                    next.duration = rule.duration.saturating_add_signed(delta).clamp(1, 320);
                }
                self.commit_wake(c, active, next);
            }
            _ => {}
        }
        lane.cursor(self.tick);
    }
}
