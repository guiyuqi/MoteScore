use super::*;
use mcfx::project::Project;
const OUTPUTS: [(Output, &str); 6] = [
    (Output::Light, "亮度"),
    (Output::Size, "造型尺寸"),
    (Output::Grain, "颗粒大小"),
    (Output::Tail, "尾迹长度"),
    (Output::Density, "点数比例"),
    (Output::Rate, "动画倍速"),
];
fn curve(ui: &mut Ui, b: &mut Response, reading: Option<f64>) {
    let (rect, r) = ui.allocate_exact_size(
        vec2(ui.available_width().max(40.), 94.),
        Sense::click_and_drag(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3., Color32::from_rgb(12, 22, 32));
    let area = rect.shrink(9.);
    let pos = |x: f64, y: f64| {
        Pos2::new(
            area.left() + area.width() * x as f32,
            area.bottom() - area.height() * y as f32 / 4.,
        )
    };
    for i in 1..=3 {
        painter.hline(
            area.x_range(),
            pos(0., i as f64).y,
            (1., Color32::from_gray(52)),
        );
    }
    let pts = [
        pos(0., b.values[0]),
        pos(b.knee, b.values[1]),
        pos(1., b.values[2]),
    ];
    if let Some(cursor) = r
        .interact_pointer_pos()
        .filter(|_| r.clicked() || r.dragged())
    {
        let id = r.id.with("node");
        let i = ui.data_mut(|m| {
            if r.drag_started() || r.clicked() || m.get_temp::<usize>(id).is_none() {
                let from = cursor - r.drag_delta();
                m.insert_temp(
                    id,
                    (0..3)
                        .min_by(|&a, &c| pts[a].distance(from).total_cmp(&pts[c].distance(from)))
                        .unwrap(),
                );
            }
            m.get_temp::<usize>(id).unwrap()
        });
        if i == 1 {
            b.knee = ((cursor.x - area.left()) / area.width()).clamp(0.01, 0.99) as f64;
            b.knee = b.knee.clamp(0.01, 0.99);
        }
        b.values[i] = f64::from(((area.bottom() - cursor.y) / area.height() * 4.).clamp(0., 4.));
    }
    for w in pts.windows(2) {
        painter.line_segment([w[0], w[1]], (1.8, MINT));
    }
    for p in pts {
        painter.circle_filled(p, 4., Color32::GOLD);
    }
    if let Some(x) = reading {
        let u = ((x - b.range[0]) / (b.range[1] - b.range[0])).clamp(0., 1.);
        let now = pos(u, b.eval(x));
        painter.vline(now.x, area.y_range(), (1., Color32::WHITE));
        painter.circle_filled(now, 3., Color32::WHITE);
        ui.small(format!("输入 {x:.3}     输出 {:.2} 倍", b.eval(x)));
    }
}
fn bindings(ui: &mut Ui, x: &mut Instance, signal: Option<&Signal>) {
    ui.small("拖金点调整曲线，白线标记当前输入。脱离后沿用离开瞬间的读数。");
    let mut remove = None;
    for (i, b) in x.bindings.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal_wrapped(|ui| {
                menu(
                    ui,
                    "输入",
                    &mut b.input,
                    &[
                        (Input::Speed, "速度"),
                        (Input::Acceleration, "加速度"),
                        (Input::Spin, "角速度"),
                        (Input::Turn, "转向角"),
                        (Input::Bend, "关节弯角"),
                        (Input::Height, "高度"),
                    ],
                );
                ui.strong(OUTPUTS.iter().find(|(o, _)| *o == b.output).unwrap().1);
                if ui.small_button("移除").clicked() {
                    remove = Some(i);
                }
            });
            ui.horizontal_wrapped(|ui| {
                let [min, max] = &mut b.range;
                ui.add(
                    DragValue::new(min)
                        .prefix("从 ")
                        .speed(0.01)
                        .range(-1e6..=*max - 0.00001),
                );
                ui.add(
                    DragValue::new(max)
                        .prefix("到 ")
                        .speed(0.01)
                        .range(*min + 0.00001..=1e6),
                );
            });
            curve(
                ui,
                b,
                signal.map(|v| Instance::value(b.input, &v.sample, v.pose.map_or(0., |p| p.bend))),
            );
            ui.horizontal_wrapped(|ui| {
                for v in &mut b.values {
                    ui.add(DragValue::new(v).speed(0.01).range(0.0..=4.).suffix(" 倍"));
                }
            });
        });
    }
    if let Some(i) = remove {
        x.bindings.remove(i);
    }
    ui.horizontal_wrapped(|ui| {
        for (output, name) in OUTPUTS {
            if !x.bindings.iter().any(|r| r.output == output)
                && ui.button(format!("+ {name}")).clicked()
            {
                x.bindings.push(Response {
                    output,
                    ..Default::default()
                });
            }
        }
    });
}
pub(super) fn instance(
    ui: &mut Ui,
    ed: &mut Editor,
    a: &mut Track,
    t: u32,
    d: u32,
    project: Option<&Project>,
    reading: Option<&Signal>,
) {
    let Some(x) = a.instance.as_mut() else { return };
    if let Some(c) = &mut x.pattern {
        let id = c.source["id"].as_str().unwrap_or_default().to_owned();
        ui.label(format!(
            "{}    {}",
            c.source["label"].as_str().unwrap_or(&id),
            if c.linked {
                "工程引用"
            } else {
                "独立副本"
            }
        ));
        ui.horizontal_wrapped(|ui| {
            if button(ui, "编辑源图案") {
                ed.open = Some(ed.selected);
            }
            if c.linked && button(ui, "解除关联") {
                c.linked = false;
            }
            if let Some(p) = project {
                if ui
                    .button(if c.linked {
                        "同步源"
                    } else {
                        "按 ID 关联"
                    })
                    .clicked()
                {
                    match p.read(&id).and_then(|v| Ok(serde_json::from_slice(&v)?)) {
                        Ok(src) => {
                            c.source = src;
                            c.linked = true;
                            ed.message = "已同步源，保留本轨参数".into();
                        }
                        Err(e) => ed.message = format!("{e:#}"),
                    }
                }
                if !c.linked && !p.effects.contains(&id) && ui.button("存入工程并关联").clicked()
                {
                    match p.fresh().and_then(|mut fresh| {
                        fresh.save(&id, &crate::studio::source_bytes(&c.source)?, None)
                    }) {
                        Ok(()) => {
                            c.linked = true;
                            ed.refresh = true;
                            ed.message = format!("已另存 {id}")
                        }
                        Err(e) => ed.message = format!("{e:#}"),
                    }
                }
            }
        });
    }
    if x.stream.is_none() {
        let end = a.end.unwrap_or(d);
        ui.horizontal_wrapped(|ui| {
            if button(ui, "本刻脱离") {
                x.depart = Some(t.clamp(a.start, end - 1));
                a.drive = Drive::Always;
                a.interval = 1;
            }
            if let Some(when) = &mut x.depart {
                ui.add(
                    DragValue::new(when)
                        .prefix("最早 ")
                        .range(a.start..=end - 1),
                );
                if ui.small_button("始终跟随").clicked() {
                    x.depart = None;
                }
            }
        });
        if let Some(at) = x.depart {
            if at + a.life > d {
                ui.colored_label(Color32::GOLD, "作品结束会截断飞行，请提前脱离或缩短寿命。");
            }
            ui.small("最早脱离刻后首次满足驱动条件时离开。");
        }
    }
    let max_charge = if x.stream.is_some() { d.min(128) } else { d };
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut x.charge)
                .prefix("蓄能 ")
                .range(0..=max_charge),
        );
        ui.add(
            DragValue::new(&mut x.fade_ticks)
                .prefix("淡出 ")
                .range(0..=128),
        );
        ui.add(DragValue::new(&mut x.trail).prefix("尾迹 ").range(0..=24));
        ui.add(DragValue::new(&mut x.burst).prefix("碎光 ").range(0..=16));
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut x.size)
                .prefix("尺寸 ")
                .speed(0.01)
                .range(0.001..=64.),
        );
        ui.add(
            DragValue::new(&mut x.rate)
                .prefix("倍速 ")
                .speed(0.01)
                .range(0.0..=16.),
        );
        ui.add(
            DragValue::new(&mut x.phase)
                .prefix("相位 ")
                .range(0..=71999),
        );
    });
    ui.collapsing("运动联动曲线", |ui| bindings(ui, x, reading));
    ui.collapsing("姿态、风与翻转", |ui| {
        axes(ui, "局部旋转 °", &mut x.angles, 0.5);
        axes(ui, "翻转 °/刻", &mut x.tumble, 0.1);
        axes(ui, "世界加速度", &mut x.wind, 0.0001);
        number(ui, "横向摆幅", &mut x.sway, -32., 32.);
    });
}
