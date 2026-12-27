use super::*;

pub(super) fn delete(q: &mut Guidance, point: &mut usize) -> bool {
    if q.points.len() <= 2 || *point >= q.points.len() {
        return false;
    }
    let old = q.points.remove(*point);
    if !q.points.windows(2).any(|p| {
        p[0].iter()
            .zip(p[1])
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            > 1e-16
    }) {
        q.points.insert(*point, old);
        return false;
    }
    *point = (*point).min(q.points.len() - 1);
    true
}

pub(super) fn route(ui: &mut Ui, q: &mut Guidance, desk: &mut Desk) {
    if q.points.is_empty() {
        ui.small("正在沿原有轨迹运动。可加一条引导线，保留避让设置。");
        if button(ui, "添加引导线") {
            q.points = vec![[-1.5, 0., 0.], [0., 0.25, 0.5], [1.5, 0., 0.]];
            desk.point = 1;
        }
        return;
    }
    let len = q.points.len();
    let point = &mut desk.point;
    *point = (*point).min(len - 1);
    ui.horizontal_wrapped(|ui| {
        if hit(
            ui.add_enabled(*point > 0, egui::Button::new("上点")),
            "上个引导点",
        ) {
            *point -= 1;
        }
        ui.monospace(format!("{}/{}", *point + 1, len));
        if hit(
            ui.add_enabled(*point + 1 < len, egui::Button::new("下点")),
            "下个引导点",
        ) {
            *point += 1;
        }
        if hit(
            ui.add_enabled(len < 128, egui::Button::new("插点")),
            "插入引导点",
        ) {
            let end = (*point + 1).min(len - 1);
            let p = std::array::from_fn(|i| (q.points[end - 1][i] + q.points[end][i]) * 0.5);
            q.points.insert(end, p);
            *point = end;
        }
        if hit(
            ui.add_enabled(q.points.len() > 2, egui::Button::new("删点")),
            "删除引导点",
        ) {
            delete(q, point);
        }
    });
    xyz(ui, "节点", &mut q.points[*point], -64., 64.);
    ui.horizontal_wrapped(|ui| {
        float(ui, "跟随", &mut q.weight, 0., 1.);
        float(ui, "队距", &mut q.spacing, 0., 16.);
        ui.small(format!("全长 {:.2} 格", q.length()));
    });
    ui.small("拖白点，Shift 拖动吸附 0.1 格。Shift 点空白处向末尾加点，Delete 删点。");
    if button(ui, "清空路线") {
        q.points.clear();
        *point = 0;
    }
}

pub(super) fn rhythm(ui: &mut Ui, q: &mut Guidance, origin: u32) -> Option<u32> {
    let mut jump = None;
    if q.points.is_empty() {
        ui.small("尚未加路线。可先调整原有运动的转向。");
    } else {
        ui.horizontal_wrapped(|ui| {
            control(ui, "起刻", &mut q.start, 0, q.end - 1);
            control(ui, "止刻", &mut q.end, q.start + 1, LAST);
            if button(ui, "到起刻") {
                jump = Some(origin + q.start);
            }
            if button(ui, "到止刻") {
                jump = Some(origin + q.end);
            }
        });
        menu(
            ui,
            "行进",
            &mut q.mode,
            &[
                (TravelMode::Hold, "走完停留"),
                (TravelMode::Loop, "首尾成环"),
                (TravelMode::PingPong, "折返"),
                (TravelMode::Return, "回到原轨迹"),
            ],
        );
        menu(
            ui,
            "进度",
            &mut q.ease,
            &[
                (CurveEase::Linear, "等弧长"),
                (CurveEase::Smooth, "平滑"),
                (CurveEase::EaseIn, "加速"),
                (CurveEase::EaseOut, "减速"),
                (CurveEase::Step, "末刻跳转"),
            ],
        );
        ui.horizontal_wrapped(|ui| {
            float(ui, "速度倍数", &mut q.speed, 0.05, 16.);
            control(ui, "错拍", &mut q.delay, 0, 64);
            control(ui, "衔接", &mut q.blend, 0, 64);
            hit(ui.checkbox(&mut q.reverse, "反向"), "反向行进");
            hit(ui.checkbox(&mut q.alternate, "交替反向"), "交替反向");
        });
        ui.small(format!(
            "{}t 内走 {:.2} 倍路径，错拍每席延后 {}t。",
            q.end - q.start,
            q.speed,
            q.delay
        ));
    }
    menu(
        ui,
        "姿态",
        &mut q.heading,
        &[
            (GuideHeading::Keep, "沿用原朝向"),
            (GuideHeading::Upright, "保持竖直"),
            (GuideHeading::Velocity, "随运动转向"),
        ],
    );
    if q.heading == GuideHeading::Velocity {
        ui.horizontal_wrapped(|ui| {
            control(ui, "平滑刻数", &mut q.smooth, 0, 16);
            float(ui, "度/刻", &mut q.turn, 0., 180.);
            float(ui, "倾角上限", &mut q.bank, 0., 60.);
        });
    }
    jump
}

pub(super) const MODES: [(Avoidance, &str); 5] = [
    (Avoidance::Auto, "自动"),
    (Avoidance::Side, "侧移"),
    (Avoidance::Lift, "抬升"),
    (Avoidance::Time, "调速"),
    (Avoidance::Off, "关闭"),
];

pub(super) fn avoid(ui: &mut Ui, q: &mut Guidance, local: Option<u32>, origin: u32) -> Option<u32> {
    menu(ui, "避让方式", &mut q.avoid, &MODES);
    ui.horizontal_wrapped(|ui| {
        float(ui, "安全间距", &mut q.clearance, 0.01, 16.);
        float(ui, "最大偏离", &mut q.limit, 0., 16.);
    });
    ui.small("按中心距离避让。若要两者有意交叠，锁住一段交会时间。");
    if hit(
        ui.add_enabled(
            q.locks.len() < 32 && local.is_some(),
            egui::Button::new("锁定交会"),
        ),
        "锁定交会",
    ) && let Some(t) = local
    {
        q.locks.push([t.saturating_sub(1), (t + 1).min(LAST)]);
    }
    let mut remove = None;
    let mut jump = None;
    for (i, [a, b]) in q.locks.iter_mut().enumerate() {
        ui.push_id(("lock", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                control(ui, "从", a, 0, *b);
                control(ui, "至", b, *a, LAST);
                if button(ui, "定位") {
                    jump = Some(origin + *a);
                }
                if hit(ui.button("解锁"), &format!("解锁交会{i}")) {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        q.locks.remove(i);
    }
    ui.small("锁定只暂停自动避让。转向、跟随和手动偏移仍生效。");
    jump
}

pub(in crate::studio::contact) fn excursion(
    key: String,
    tick: u32,
    window: u32,
    offset: V,
) -> Detour {
    // Leave at least one interior sample even at the extremes of the clock.
    let start = tick.saturating_sub(window).min(LAST - 2);
    let end = (tick + window).min(LAST).max(start + 2);
    Detour {
        key,
        start,
        end,
        offset,
    }
}

pub(super) fn member(
    ui: &mut Ui,
    q: &mut Guidance,
    x: &Instance,
    local: Option<u32>,
    origin: u32,
    window: &mut u32,
) -> Option<u32> {
    let mut jump = None;
    let mut remove = None;
    let at = local.filter(|t| (x.start..=x.end).contains(&(origin + t)) && (1..LAST).contains(t));
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("#{}", x.track));
        control(ui, "前后刻", window, 1, 64);
        if hit(
            ui.add_enabled(
                q.detours.len() < 128 && at.is_some(),
                egui::Button::new("添加偏移"),
            ),
            "添加偏移",
        ) && let Some(t) = at
        {
            q.detours
                .push(excursion(x.key.clone(), t, *window, [0., 0.5, 0.]));
        }
    });
    if at.is_none() {
        ui.colored_label(WARN, "请定位到该成员在场的簇内第 1 至 4094 刻。");
    }
    ui.small("拖动视口中成员的圆心，让它临时离队后归队。偏移为世界坐标，在中点达到峰值。");
    for (i, d) in q
        .detours
        .iter_mut()
        .enumerate()
        .filter(|(_, d)| d.key == x.key)
    {
        ui.push_id(("detour", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                control(ui, "离队", &mut d.start, 0, d.end - 1);
                control(ui, "归队", &mut d.end, d.start + 1, LAST);
                if button(ui, "峰值") {
                    jump = Some(origin + u32::midpoint(d.start, d.end));
                }
                if hit(ui.button("删除"), &format!("移除偏移{i}")) {
                    remove = Some(i);
                }
            });
            xyz(ui, "偏移量", &mut d.offset, -16., 16.);
        });
    }
    if let Some(i) = remove {
        q.detours.remove(i);
    }
    jump
}
