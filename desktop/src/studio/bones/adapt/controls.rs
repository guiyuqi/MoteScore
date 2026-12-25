use super::*;
use egui::Color32;

fn joint(ui: &mut Ui, label: &str, bones: &[Bind], id: &mut usize) {
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(label)
            .selected_text(format!("{}  {}", *id + 1, bones[*id].name))
            .width(146.)
            .show_ui(ui, |ui| {
                for (i, j) in bones.iter().enumerate() {
                    ui.selectable_value(id, i, format!("{}  {}", i + 1, j.name));
                }
            });
    });
}
const GOLD: Color32 = Color32::from_rgb(255, 193, 93);
impl Bench {
    pub(super) fn pair(&mut self) {
        if let Some(map) = &mut self.mapping {
            self.status = match map.pair(self.input, self.output, self.mirror) {
                Ok(()) => format!(
                    "{} 到 {} · 待应用",
                    map.source[self.input].name, map.target[self.output].name
                ),
                Err(e) => e.to_string(),
            };
            self.review = None;
        }
    }
    pub(super) fn matching(&mut self, ui: &mut Ui, s: &Skeleton, d: u32) {
        let Some(map) = self.mapping.as_ref() else {
            ui.label("先选择源动作。可在「动作库」保存任意骨架的姿态，回到此处刷新库。");
            ui.small("只有点线造型时，可先在「绘制权重」绑定。");
            return;
        };
        let motion = self.motion.as_ref().unwrap();
        let (dst, src, low) = map.coverage();
        let missing = map.unmapped_goals(motion);
        ui.label(format!(
            "已映射  {dst}/{}  ·  用到源关节  {src}/{}",
            map.rows.len(),
            map.source.len()
        ));
        if missing > 0 {
            ui.colored_label(GOLD, format!("{missing} 个目标缺少对应链，C 无法应用"));
        }
        if low > 0 || dst < map.target.len() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(GOLD, format!("{low} 项待确认"));
                if button(ui, "下一处待查") {
                    let i = (1..=map.rows.len())
                        .map(|n| (n + self.output) % map.rows.len())
                        .find(|&i| map.rows[i].confidence < 80)
                        .unwrap_or(0);
                    self.output = i;
                    if let Some(driver) = map.rows[i].drivers.first() {
                        self.input = driver.joint;
                    }
                }
            });
        }
        ui.small("从源关节拖线到目标，或逐一选择。拖空白处旋转。");
        joint(ui, "源关节", &map.source, &mut self.input);
        joint(ui, "目标关节", &map.target, &mut self.output);
        let (mut set, mut clear, mut reset) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            set = button(ui, "配对");
            clear = button(ui, "解除");
            reset = button(ui, "自动匹配");
            ui.checkbox(&mut self.mirror, "联动镜像");
        });
        if set {
            self.pair()
        }
        if reset && let Ok(m) = Mapping::auto_for_duration(self.motion.as_ref().unwrap(), s, d) {
            self.mapping = Some(m);
            self.review = None;
            self.anchor = None;
            self.status = "已重新匹配 · 待应用".into();
        }
        let map = self.mapping.as_mut().unwrap();
        if clear {
            map.rows[self.output] = Default::default();
            self.review = None;
            self.status = "解除后保留原目标轨".into();
        }
        let row = &mut map.rows[self.output];
        ui.horizontal_wrapped(|ui| {
            if row.drivers.is_empty() {
                ui.small("未映射");
            } else {
                ui.colored_label(
                    if row.confidence < 80 { GOLD } else { MINT },
                    format!("匹配 {}%", row.confidence),
                );
                for e in &mut row.drivers {
                    ui.label(&map.source[e.joint].name);
                    if ui
                        .add(
                            DragValue::new(&mut e.weight)
                                .speed(0.01)
                                .range(0.001..=1.)
                                .max_decimals(3),
                        )
                        .changed()
                    {
                        row.confidence = 100;
                        self.review = None;
                    }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if button(ui, "记为链首") {
                self.anchor = Some((self.input, self.output));
            }
            if let Some((a, b)) = self.anchor {
                ui.small(format!("{} 到 {}", a + 1, b + 1));
                if button(ui, "分配到此节") {
                    self.status = match map.distribute([a, self.input], [b, self.output]) {
                        Ok(()) => {
                            let _ = map.pair(a, b, false);
                            self.anchor = None;
                            self.review = None;
                            "已按骨长分配 · 待应用".into()
                        }
                        Err(e) => e.to_string(),
                    };
                }
            }
        });
        let last = (map.strength, map.root_scale);
        number(ui, "转角强度", &mut map.strength, 0., 2.);
        number(ui, "位移比例 B/C", &mut map.root_scale, 0.01, 4.);
        if (map.strength, map.root_scale) != last {
            self.review = None;
            self.status = "参数已调整 · 待应用".into();
        }
    }
    pub(super) fn weights(&mut self, ui: &mut Ui, s: &mut Skeleton) {
        let joints = Bind::capture(s);
        joint(ui, "绘制关节", &joints, &mut self.output);
        let b = &mut self.brush;
        ui.small("金色表示高权重。点击骨节切换，拖过造型点上色，Esc 取消本笔。");
        ui.horizontal_wrapped(|ui| {
            hit(ui.checkbox(&mut b.enabled, "画笔"), "权重画笔");
            ui.checkbox(&mut b.smooth, "平滑");
        });
        number(ui, "半径 px", &mut b.radius, 4., 96.);
        number(ui, "目标权重", &mut b.value, 0., 1.);
        number(ui, "笔力", &mut b.force, 0.01, 1.);
        number(ui, "过渡范围 / 格", &mut b.spread, 0.01, 2.);
        ui.horizontal_wrapped(|ui| {
            if button(ui, "骨段自动绑定") {
                s.bind_segments(b.spread);
                self.status = "已按骨段投影绑定 · 每点最多四个关节".into();
            }
            if button(ui, "全体平滑") {
                s.blur_weights(&(0..s.points.len()).collect::<Vec<_>>(), b.force);
            }
            for (name, positive) in [("+Z 到 -Z", true), ("-Z 到 +Z", false)] {
                if button(ui, name) {
                    let n = s.mirror_weights(positive, 0.08);
                    self.status = format!("已镜像 {n} 点 · 跳过缺失配对");
                }
            }
        });
        b.dot = b.dot.min(s.points.len() - 1);
        selector(ui, "检查点", &mut b.dot, s.points.len());
        ui.horizontal_wrapped(|ui| {
            for w in s.influences(b.dot) {
                if ui
                    .small_button(format!("{}  {:.1}%", joints[w.joint].name, 100. * w.weight))
                    .clicked()
                {
                    self.output = w.joint;
                    b.value = w.weight;
                }
            }
        });
        if button(ui, "写入此点") {
            s.paint_weight(b.dot, self.output, b.value);
        }
        ui.small("镜像以根关节的 XY 平面为准，容差 0.08 格。自动绑定与全体平滑可撤销。");
    }
    pub(super) fn assets(
        &mut self,
        ui: &mut Ui,
        s: &mut Skeleton,
        root: &Path,
        d: u32,
    ) -> Result<()> {
        let shelf = &mut self.shelf;
        ui.small("工程 / content / mcfx-rigs");
        ui.horizontal(|ui| {
            ui.label("资产 ID");
            hit(
                ui.add(
                    egui::TextEdit::singleline(&mut shelf.key)
                        .hint_text("小写字母、数字、下划线")
                        .desired_width(158.),
                ),
                "骨架资产 ID",
            );
        });
        ui.horizontal(|ui| {
            ui.label("名称");
            ui.add(egui::TextEdit::singleline(&mut shelf.label).desired_width(158.));
        });
        let key = shelf.key.trim().to_owned();
        let label = if shelf.label.trim().is_empty() {
            &key
        } else {
            shelf.label.trim()
        };
        if button(ui, "新存骨架与外观") {
            RigAsset::capture(&key, label, s).save_new(root)?;
            shelf.refresh(root)?;
            shelf.rig = key;
            self.status = "已保存绑定姿态、点线、权重和限位".into();
            return Ok(());
        }
        if let Some(m) = &self.mapping
            && button(ui, "新存映射")
        {
            MapAsset {
                format: "mcfx-map-v1".into(),
                id: key.clone(),
                label: label.into(),
                mapping: m.clone(),
            }
            .save_new(root)?;
            shelf.refresh(root)?;
            shelf.map = key;
            self.status = "已保存映射、转角和位移比例".into();
        }
        ui.small("插入为独立副本，重名不会覆盖。更换外观保留当前动作。");
        if !shelf.rigs.is_empty() && button(ui, "用上方骨架替换外观") {
            RigAsset::open(root, &shelf.rig)?.replace_skin(s, d)?;
            self.status = "已替换外观与绑定".into();
        }
        if !shelf.maps.is_empty() {
            pick(ui, "工程映射", &shelf.maps, &mut shelf.map);
            if button(ui, "恢复映射") {
                let m = MapAsset::open(root, &shelf.map)?.mapping;
                anyhow::ensure!(
                    self.motion.as_ref().is_some_and(|src| m.matches(src, s)),
                    "请先选择与映射同源、同目标的骨架"
                );
                self.mapping = Some(m);
                self.page = 0;
                self.review = None;
                self.status = "已恢复映射 · 待应用".into();
            }
        }
        Ok(())
    }
    pub(super) fn analysis(
        &mut self,
        ui: &mut Ui,
        s: &mut Skeleton,
        t: u32,
        d: u32,
    ) -> Option<u32> {
        let mut seek = None;
        ui.small("按当前图层局部坐标计算。选择指标跳到峰值刻。");
        if let Some(map) = &self.mapping {
            if button(ui, "逐刻检查") {
                match map.review_against(
                    self.motion.as_ref().unwrap(),
                    self.source.as_ref().unwrap(),
                    s,
                    d,
                ) {
                    Ok(r) => {
                        self.review = Some((s.clone(), r));
                        self.status = "检查完成 · 末端偏移含路径与体型差异".into()
                    }
                    Err(e) => self.status = e.to_string(),
                }
            }
            if let Some((prev, r)) = &self.review
                && prev == s
            {
                ui.label(format!(
                    "骨长最大差 {:.1}% · {}  平均步移 RMS {:.3}",
                    r.ratio.0 * 100.,
                    map.target[r.ratio.1].name,
                    r.travel
                ));
                if let Some((v, k, i)) = r.contact
                    && ui
                        .link(format!(
                            "对照源接触  {v:.5} 格 · {} · {k}t",
                            map.target[i].name
                        ))
                        .clicked()
                {
                    self.output = i;
                    seek = Some(k);
                }
                for (label, (value, tick, i)) in [
                    ("末端偏移", r.end_error),
                    ("每刻移动", r.peak),
                    ("锁定误差", r.motion.drift),
                    ("IK 误差", r.motion.miss),
                    ("角速度 °", r.motion.angular),
                ] {
                    if ui
                        .link(format!(
                            "{label}  {value:.4}   {} · {tick}t",
                            map.target[i].name
                        ))
                        .clicked()
                    {
                        seek = Some(tick);
                        self.output = i;
                    }
                }
                let (v, k, index) = r.stretch;
                if ui
                    .link(format!(
                        "线段 {} 长度变化  {:.1}% · {k}t",
                        index + 1,
                        v * 100.
                    ))
                    .clicked()
                {
                    seek = Some(k);
                }
                if let Some((k, i)) = r.limited
                    && ui
                        .link(format!("触发限位 · {} · {k}t", map.target[i].name))
                        .clicked()
                {
                    self.output = i;
                    seek = Some(k);
                }
                ui.small("仅统计满权重锁定与 IK。未设置相应目标时为零。");
            }
        } else {
            ui.small("选择源动作后可比较末端和骨长。");
        }
        ui.separator();
        joint(ui, "接触点", &Bind::capture(s), &mut self.output);
        let t = t.min(d - 1);
        if self.contact_end <= t {
            self.contact_end = t.saturating_add(20);
        }
        self.contact_end = self.contact_end.clamp(t + 1, d);
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("锁定 {t} 到"));
            ui.add(DragValue::new(&mut self.contact_end).range(t + 1..=d));
            ui.small("不含结束刻");
        });
        if button(ui, "锁住当前接触点") {
            let mut next = s.clone();
            let tip = self.output;
            let mid = s.joints[tip].parent.unwrap_or(0);
            let base = s.joints[mid].parent.unwrap_or(mid);
            let f = s.frame(t);
            let mut g = Target::new(Kind::Lock, base, tip, t, self.contact_end, f.pivots[tip]);
            if mid != base {
                g.pole = Some(f.pivots[mid]);
            }
            let take = &mut next.edit_animation().take;
            if take.targets.iter().any(|other| {
                other.tip == tip
                    && other.kind == Kind::Lock
                    && other.start < g.end
                    && g.start < other.end
            }) {
                self.status = "已有重叠锁定，请在动态 IK 编辑".into();
            } else {
                take.targets.push(g);
                match next.validate(d) {
                    Ok(()) => {
                        *s = next;
                        self.status = "已锁定，可到动态 IK 调整起止和释放".into();
                    }
                    Err(e) => self.status = e.to_string(),
                }
            }
        }
        seek
    }
}
