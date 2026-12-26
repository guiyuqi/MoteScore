//! Emitter and member edits live in the source. Picking, solo, and expansion
//! are editor state only and never alter the exported animation.
use super::*;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Selection {
    pub track: usize,
    pub keys: BTreeSet<Key>,
    pub expanded: Option<usize>,
    pub paths: bool,
    pub solo: bool,
    pub compact: bool,
}
impl Selection {
    pub fn select(&mut self, track: usize, k: Key, multi: bool) {
        if !multi || self.track != track {
            self.keys.clear()
        }
        self.track = track;
        if !self.keys.insert(k) {
            self.keys.remove(&k);
        }
    }
    pub fn has(&self, i: usize, k: Key) -> bool {
        self.track == i && self.keys.contains(&k)
    }
    pub fn member<'a>(&self, r: &'a Report, i: usize) -> Option<&'a Member> {
        r.members
            .iter()
            .filter(|m| m.track == i && m.grade.active())
            .max_by_key(|m| (self.has(i, m.key), m.key.tick))
    }
}
pub(super) fn label(g: Grade) -> &'static str {
    match g {
        Grade::Full => "完整",
        Grade::Reduced => "精简",
        Grade::Outline => "轮廓",
        Grade::Point => "单点",
        Grade::Hidden => "已隐藏",
        Grade::Capacity => "并发已满",
        Grade::Budget => "预算不足",
    }
}
fn range(ui: &mut Ui, name: &str, pair: &mut [f64; 2], min: f64, max: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        let [lo, hi] = pair;
        ui.add(DragValue::new(lo).speed(0.001).range(min..=*hi));
        ui.label("至");
        ui.add(DragValue::new(hi).speed(0.001).range(*lo..=max));
    });
}
pub(super) fn panel(
    ui: &mut Ui,
    ed: &mut Editor,
    a: &mut Track,
    t: u32,
    d: u32,
    report: Option<&Report>,
) {
    if a.stream().is_none() {
        if a.motif.is_none() && button(ui, "转为连续发射") {
            a.mode = Follow::Locked;
            let x = a.instance.get_or_insert_with(Default::default);
            let mut r = Stream::default();
            if let Some(b) = x.depart.take() {
                r.timing = Timing::Marker;
                if let Err(i) = a.markers.binary_search(&b) {
                    a.markers.insert(i, b)
                }
            } else {
                x.charge = 0;
            }
            x.charge = x.charge.min(128);
            x.stream = Some(r);
        } else {
            return;
        }
    }
    let i = ed.selected;
    let pick = &mut ed.members;
    if i != pick.track {
        pick.keys.clear();
        pick.track = i;
        pick.solo = false
    }
    let x = a.instance.as_mut().unwrap();
    let r = x.stream.as_mut().unwrap();
    let current: Vec<_> = report
        .into_iter()
        .flat_map(|p| p.members.iter())
        .filter(|m| m.track == i)
        .collect();
    let active = current.iter().filter(|m| m.grade.active()).count();
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(MINT, format!("实例 {active} / {}", r.max_live));
        ui.toggle_value(&mut pick.paths, "轨迹");
        let open = pick.expanded == Some(i);
        if hit(ui.selectable_label(open, "展开实例"), "展开实例") {
            pick.expanded = (!open).then_some(i)
        }
    });
    menu(
        ui,
        "发射",
        &mut r.timing,
        &[
            (Timing::Continuous, "连续 · 每秒"),
            (Timing::Pulse, "间隔脉冲"),
            (Timing::Burst, "单次爆发"),
            (Timing::Distance, "等距"),
            (Timing::Motion, "运动触发"),
            (Timing::Marker, "动作标记"),
        ],
    );
    match r.timing {
        Timing::Continuous => {
            ui.small("每秒发射次数 · 起始 / 中点 / 结束");
            ui.horizontal_wrapped(|ui| {
                for v in &mut r.rate {
                    ui.add(DragValue::new(v).range(0.0..=640.).speed(0.1));
                }
            });
        }
        Timing::Distance => number(ui, "间距 · 格", &mut r.spacing, 0.001, 1024.),
        Timing::Pulse | Timing::Motion => {
            if r.timing == Timing::Motion {
                if a.drive == Drive::Marker {
                    a.drive = Drive::Always
                }
                menu(
                    ui,
                    "条件",
                    &mut a.drive,
                    &[
                        (Drive::Always, "向下速度"),
                        (Drive::Speed, "移动速度"),
                        (Drive::Spin, "旋转速度"),
                        (Drive::Turn, "转向角"),
                        (Drive::Contact, "下穿高度"),
                    ],
                );
                number(ui, "阈值", &mut a.threshold, -1e6, 1e6);
            }
            ui.add(
                DragValue::new(&mut a.interval)
                    .prefix(if r.timing == Timing::Pulse {
                        "间隔 "
                    } else {
                        "冷却 "
                    })
                    .suffix(" 刻")
                    .range(1..=72000),
            );
        }
        Timing::Marker => {
            if button(ui, "切换本刻标记") {
                match a.markers.binary_search(&t) {
                    Ok(k) => {
                        a.markers.remove(k);
                    }
                    Err(k) => a.markers.insert(k, t),
                }
            }
            ui.small(format!("双击轨道增删标记  {:?}", a.markers));
        }
        Timing::Burst => {
            ui.small(format!("仅在第 {} 刻触发一次", a.start));
        }
    }
    ui.horizontal_wrapped(|ui| {
        let [min, max] = &mut r.count;
        ui.add(DragValue::new(min).prefix("每次 ").range(1..=*max));
        ui.add(DragValue::new(max).prefix("至 ").range(*min..=32));
        ui.add(
            DragValue::new(&mut r.max_live)
                .prefix("并发 ")
                .range(1..=64),
        );
    });
    menu(
        ui,
        "分布",
        &mut r.region,
        &[
            (Region::Point, "单点"),
            (Region::Cone, "锥形"),
            (Region::Sphere, "球体"),
            (Region::Disk, "圆盘"),
            (Region::Line, "线段"),
            (Region::Contour, "沿骨架轮廓"),
        ],
    );
    if r.region == Region::Contour {
        ui.small("启用「接续选点」并在视口选择相邻关节或造型点。");
        if a.route.len() < 2 {
            ui.colored_label(Color32::GOLD, "还需要一个端点");
        }
    } else if r.region != Region::Point {
        number(ui, "半径 · 格", &mut r.radius, 0., 128.);
        if r.region == Region::Cone {
            number(ui, "半锥角 °", &mut r.cone, 0., 180.);
        }
    }
    range(ui, "附加速度", &mut r.speed, 0., 32.);
    ui.collapsing("随机与寿命", |ui| {
        ui.small("发射时抽取一次，独立于播放顺序和预算。");
        ui.horizontal_wrapped(|ui| {
            ui.add(DragValue::new(&mut r.seed).prefix("种子 "));
            if button(ui, "换一组") {
                r.seed = r.seed.wrapping_add(1);
            }
        });
        range(ui, "尺寸倍数", &mut r.scale, 0.01, 16.);
        number(ui, "翻转偏差 °/刻", &mut r.spin, 0., 360.);
        number(ui, "混入底色", &mut r.tint, 0., 1.);
        ui.add(
            DragValue::new(&mut r.shorter)
                .prefix("寿命最多减 ")
                .range(0..=127)
                .suffix(" 刻"),
        );
    });
    if current
        .iter()
        .any(|m| m.grade == Grade::Budget || m.grade == Grade::Capacity)
    {
        ui.colored_label(Color32::GOLD, "本刻有实例未入场。展开实例查看原因。");
    }
    if current
        .iter()
        .any(|m| m.end == d && m.key.tick + a.life > d)
    {
        ui.colored_label(Color32::GOLD, "部分飞行可能超出作品长度。");
    }
    if !pick.keys.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("选中 {} 个", pick.keys.len()));
            ui.toggle_value(&mut pick.solo, "独看");
            if button(ui, "取消选择") {
                pick.keys.clear();
                pick.solo = false
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (n, title) in ["锁定随机", "优先保留", "隐藏实例", "还原实例"]
                .iter()
                .enumerate()
            {
                if button(ui, title) {
                    for &key in &pick.keys {
                        match n {
                            0 => {
                                let seed = r.seed_for(key);
                                r.edit(key).seed.get_or_insert(seed);
                            }
                            1 => r.edit(key).protect = true,
                            2 => r.edit(key).hidden = true,
                            _ => r.edits.retain(|e| e.key != key),
                        }
                    }
                }
            }
        });
        if let Some(&key) = pick.keys.first().filter(|_| pick.keys.len() == 1) {
            ui.collapsing(
                format!("第 {} 刻 · #{} 的覆盖", key.tick, key.ordinal + 1),
                |ui| {
                    let mut edit = r
                        .edits
                        .iter()
                        .find(|e| e.key == key)
                        .cloned()
                        .unwrap_or(Edit {
                            key,
                            ..Default::default()
                        });
                    let before = edit.clone();
                    axes(ui, "世界偏移", &mut edit.offset, 0.01);
                    axes(ui, "局部初速修正", &mut edit.velocity, 0.002);
                    axes(ui, "姿态 °", &mut edit.angle, 0.5);
                    let mut scale = edit.scale.unwrap_or(1.);
                    number(ui, "尺寸倍数", &mut scale, 0.01, 16.);
                    if scale != before.scale.unwrap_or(1.) {
                        edit.scale = Some(scale);
                    }
                    ui.checkbox(&mut edit.hidden, "隐藏");
                    ui.checkbox(&mut edit.protect, "优先保留");
                    if edit.seed.is_some() && ui.small_button("解锁随机").clicked() {
                        edit.seed = None;
                    }
                    if edit != before {
                        *r.edit(key) = edit;
                    }
                },
            );
        }
    } else {
        ui.small("拖动发射点、蓝色速度柄或紫色半径柄。Ctrl 点选多个实例。");
    }
    if ui.small_button("改为单实例").clicked() {
        x.stream = None;
        pick.keys.clear();
    }
}
