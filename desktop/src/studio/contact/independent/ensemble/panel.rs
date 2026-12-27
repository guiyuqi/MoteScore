//! Physical time is read-only. The scope strip decides which visual delta
//! is edited by both the inspector and the viewport.
use super::*;
use artwork::{choose_instance, float, tier};
use mcfx::effect::contact::independent::Clip;
const WARN: Color32 = Color32::from_rgb(251, 182, 77);

fn accent(ui: &mut Ui, a: &mut Accent) {
    ui.horizontal_wrapped(|ui| {
        hit(
            ui.add(
                DragValue::new(&mut a.delay)
                    .range(-256..=256)
                    .prefix("错拍 ")
                    .suffix("t"),
            )
            .on_hover_text("相对于源规则的延迟，可提前到事件触发刻。"),
            "错拍",
        );
        float(ui, "倍数", &mut a.scale, 0.01, 16.);
        float(ui, "偏转", &mut a.angle, -1080., 1080.);
    });
    xyz(ui, "移动", &mut a.offset, -16., 16.);
    ui.horizontal_wrapped(|ui| {
        color(ui, &mut a.tint);
        if button(ui, "还原变换") {
            *a = Accent::default();
        }
    });
}

fn layers(ui: &mut Ui, title: &str, clip: Option<&Clip>, slots: &mut Vec<usize>) {
    let Some(c) = clip else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(title);
        for (i, layer) in c.layers.iter().enumerate() {
            let mut yes = slots.contains(&i);
            if hit(
                ui.checkbox(&mut yes, format!("{} {}", i + 1, layer.name)),
                &format!("{title}{i}"),
            ) {
                if yes {
                    slots.push(i);
                    slots.sort_unstable();
                } else {
                    slots.retain(|&n| i != n);
                }
            }
        }
    });
}
fn individual(ui: &mut Ui, b: &mut Binding, key: &str) {
    let score = &mut b.score;
    if !available(score, key) {
        ui.colored_label(WARN, "本规则已有 1024 个局部修改，请先清理未匹配项。");
        return;
    }
    let existing = score.edits.iter().find(|e| e.key == key);
    let original = existing.cloned().unwrap_or_else(|| InstanceEdit {
        key: key.to_owned(),
        ..Default::default()
    });
    let mut edit = original.clone();
    ui.horizontal_wrapped(|ui| {
        hit(
            ui.checkbox(&mut edit.muted, "静音")
                .on_hover_text("M · 仅关闭这次图案"),
            "静音本次",
        );
        hit(
            ui.checkbox(&mut edit.locked, "优先保护")
                .on_hover_text("L · 联合预算不足时提高优先级"),
            "保护本次",
        );
        if existing.is_some() && button(ui, "清除本次修改") {
            edit = InstanceEdit {
                key: key.to_owned(),
                ..Default::default()
            };
        }
    });
    accent(ui, &mut edit.transform);
    layers(ui, "隐藏层", b.clip.as_ref(), &mut edit.hidden);
    if edit != original {
        if unmodified(&edit) {
            score.edits.retain(|e| e.key != key);
        } else {
            *score.edit_mut(key) = edit;
        }
    }
    ui.small("只改此处的变换和颜色。Delete 清除本次修改，保留所属簇。");
}
fn arrange(ui: &mut Ui, b: &mut Binding, g: usize, key: &str) {
    let group = &mut b.score.groups[g];
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("簇 {}", g + 1));
        hit(
            ui.add(
                egui::TextEdit::singleline(&mut group.name)
                    .desired_width(130.)
                    .char_limit(48),
            ),
            "簇名",
        );
        if group.name.trim().is_empty() {
            group.name = format!("群组 {}", g + 1);
        }
    });
    let pos = group.members.iter().position(|k| k == key).unwrap();
    let count = group.members.len();
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("顺位 {} / {count}", pos + 1));
        if pos > 0 && button(ui, "前移") {
            group.members.swap(pos, pos - 1);
        }
        if pos + 1 < count && button(ui, "后移") {
            group.members.swap(pos, pos + 1);
        }
    });
    use GroupMotion::*;
    if !group.keys.is_empty() {
        ui.colored_label(MINT, format!("空间造型 · {} 键", group.keys.len()));
        ui.small("空间键控制位置。下方动画只保留错拍；清空空间键可恢复原来的展开。");
    }
    menu(
        ui,
        "群体动画",
        &mut group.motion,
        &[
            (Together, "同步展开"),
            (Sequence, "依次展开"),
            (Wave, "中心扩散"),
            (Mirror, "镜像展开"),
            (Orbit, "环形排布"),
            (Relay, "环形接力"),
        ],
    );
    if matches!(group.motion, Sequence | Wave | Relay) {
        control(ui, "错开间隔", &mut group.stagger, 0, 64);
    }
    if group.keys.is_empty() && matches!(group.motion, Mirror | Orbit | Relay) {
        ui.horizontal_wrapped(|ui| {
            float(ui, "间距", &mut group.spread, 0., 16.);
            float(ui, "方位", &mut group.turn, -360., 360.);
            control(ui, "展开用时", &mut group.unfold, 0, 256);
        });
    }
    if group.motion == Wave {
        ui.small("以第一位为中心，由近到远错开。");
    }
    layers(ui, "共享层", b.clip.as_ref(), &mut group.shared);
    if !group.shared.is_empty() {
        ui.colored_label(DIM, "首个匹配且未静音的成员绘制共享层。");
    }
    ui.collapsing("整簇变换与调色", |ui| {
        accent(ui, &mut group.transform)
    });
    ui.small("金心移动 · 蓝环偏转 · 绿角缩放 · 拖动色条整簇错拍");
}

fn orphans(ui: &mut Ui, score: &mut Score, missing: &[String]) {
    if missing.is_empty() {
        return;
    }
    ui.colored_label(
        WARN,
        format!("{} 个实例未匹配，修改仍保留。", missing.len()),
    );
    ui.small("检查发射种子、事件与限定面。确认不再使用后可清理。");
    if button(ui, "清理未匹配") {
        let keys = missing.iter().collect::<HashSet<_>>();
        score.edits.retain(|e| !keys.contains(&e.key));
        score.assign(missing, None);
    }
}

struct Rule<'a> {
    r: &'a SimulationReport,
    items: Vec<(usize, &'a Instance)>,
    at: usize,
}
impl<'a> Rule<'a> {
    fn physical(&self, x: &Instance) -> u32 {
        self.r.tracks[x.track].events[x.event].tick
    }
    fn current(&self) -> &'a Instance {
        self.items[self.at].1
    }
    fn name(&self, x: &Instance) -> String {
        let t = self.physical(x);
        format!("#{} · {t}t / {}t", x.track, x.start)
    }
    fn choose(&self, ui: &mut Ui) -> Option<&'a Instance> {
        let n = self.items.len();
        let mut target = None;
        ui.horizontal_wrapped(|ui| {
            if hit(
                ui.add_enabled(self.at > 0, egui::Button::new("‹"))
                    .on_hover_text("前一次"),
                "前一次",
            ) {
                target = Some(self.items[self.at.saturating_sub(1)].1);
            }
            let choice = egui::ComboBox::from_id_salt("instance_list")
                .width(160.)
                .selected_text(self.name(self.current()))
                .show_ui(ui, |ui| {
                    let height = ui.spacing().interact_size.y;
                    egui::ScrollArea::vertical()
                        .id_salt("instance_list_rows")
                        .max_height(180.)
                        .show_rows(ui, height, n, |ui, range| {
                            for i in range {
                                let x = self.items[i].1;
                                if hit(
                                    ui.selectable_label(self.at == i, self.name(x)),
                                    &format!("实例{i}"),
                                ) {
                                    target = Some(x);
                                }
                            }
                        });
                });
            hit(
                choice
                    .response
                    .on_hover_text("粒子编号 · 物理触发刻 / 视觉起点"),
                "选择实例",
            );
            if hit(
                ui.add_enabled(self.at + 1 < n, egui::Button::new("›"))
                    .on_hover_text("后一次"),
                "后一次",
            ) {
                target = Some(self.items[self.at + 1].1);
            }
        });
        target
    }
    fn members(
        &self,
        ui: &mut Ui,
        s: &mut Editing,
        score: &mut Score,
        message: &mut String,
    ) -> Option<&'a Instance> {
        let x = self.current();
        let group = score.group(&x.key);
        ui.horizontal_wrapped(|ui| {
            hit(
                ui.add(
                    DragValue::new(&mut s.radius)
                        .range(0.0..=1024.0)
                        .prefix("半径 ")
                        .speed(0.01)
                        .max_decimals(4),
                ),
                "半径",
            );
            control(ui, "时窗", &mut s.window, 0, 72000);
            if button(ui, "选近邻") {
                s.marked = cluster(self.r, self.items[self.at].0, s.radius, s.window);
                if s.marked.len() > 1024 {
                    s.marked.truncate(1024);
                    *message = "只选取前 1024 个邻居。".into();
                }
            }
        });
        ui.small("同一面，按触发刻和落点筛选。Ctrl 单击或框选视口中的成员。");
        let mut target = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("选中 {} / {}", s.marked.len(), self.items.len()));
            if button(ui, "清空选择") {
                s.marked.clear();
            }
            if let Some(g) = group
                && button(ui, "选中本簇")
            {
                let available = self
                    .items
                    .iter()
                    .map(|(_, x)| &x.key)
                    .collect::<HashSet<_>>();
                s.marked = score.groups[g]
                    .members
                    .iter()
                    .filter(|k| available.contains(*k))
                    .cloned()
                    .collect();
            }
        });
        let assignments = score
            .groups
            .iter()
            .enumerate()
            .flat_map(|(i, g)| g.members.iter().enumerate().map(move |(j, k)| (k, (i, j))))
            .collect::<std::collections::HashMap<_, _>>();
        let height = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical()
            .id_salt("members")
            .max_height(125.)
            .show_rows(ui, height, self.items.len(), |ui, range| {
                for i in range {
                    let item = self.items[i].1;
                    ui.horizontal(|ui| {
                        let mut val = s.marked(&item.key);
                        if hit(ui.checkbox(&mut val, ""), &format!("选择成员{i}")) {
                            s.toggle(&item.key);
                        }
                        if hit(
                            ui.selectable_label(i == self.at, self.name(item)),
                            &format!("查看成员{i}"),
                        ) {
                            target = Some(item);
                        }
                        if let Some(&(g, k)) = assignments.get(&item.key) {
                            ui.colored_label(MINT, format!("簇{}·{}", g + 1, k + 1))
                                .on_hover_text(&score.groups[g].name);
                        }
                    });
                }
            });
        ui.horizontal_wrapped(|ui| {
            if hit(
                ui.add_enabled(s.marked.len() >= 2, egui::Button::new("编为一簇"))
                    .on_hover_text("Ctrl+G，选中的成员将离开原簇。"),
                "编为一簇",
            ) && let Some(key) = s.create(score, message)
            {
                target = self
                    .items
                    .iter()
                    .find(|(_, item)| item.key == key)
                    .map(|(_, item)| *item);
                return;
            }
            if let Some(g) = group {
                let append: Vec<_> = s
                    .marked
                    .iter()
                    .filter(|k| !score.groups[g].members.contains(k))
                    .cloned()
                    .collect();
                if !append.is_empty() && button(ui, "加入本簇") {
                    if !members_fit(score, &append) {
                        *message = "每条规则最多 1024 个群组成员。".into();
                    } else {
                        score.assign(&append, Some(g));
                        s.marked.clear();
                    }
                } else if button(ui, "移出当前") {
                    score.assign(std::slice::from_ref(&x.key), None);
                    s.marked.clear();
                } else if button(ui, "解散本簇") {
                    score.groups.remove(g);
                    s.marked.clear();
                }
            }
        });
        target
    }
    fn budget(&self, ui: &mut Ui, b: &mut Binding) -> Option<&'a Instance> {
        if b.clip.is_none() {
            ui.small("建立动画片段后即可启用跨实例联合预算。");
            return None;
        }
        let s = &mut b.score;
        ui.horizontal_wrapped(|ui| {
            hit(ui.checkbox(&mut s.smart, "启用联合预算"), "启用联合预算");
            ui.small("作用于整条规则");
        });
        if s.smart {
            control(ui, "联合点数上限", &mut s.cap, 0, 16384);
            ui.small("0 采用作品额度。多条参与规则取非零上限的最小值。");
        }
        if let Some(g) = s.group(&self.current().key) {
            ui.add_enabled_ui(s.smart, |ui| {
                hit(
                    ui.checkbox(&mut s.groups[g].stable, "连续轮廓保护")
                        .on_hover_text("仅本簇，优先保留上次采到的轮廓点。仍受每刻点数限制。"),
                    "连续轮廓保护",
                );
            });
        }
        field(ui, "近点距离", &mut s.avoid, 0., 1.);
        let (mut near, mut saved, mut shared) = (0, 0, 0);
        let mut first = None;
        for &(_, item) in &self.items {
            near += item.contested;
            saved += item.saved;
            shared += item.shared;
            if item.contested > 0 {
                first.get_or_insert(item);
            }
        }
        ui.colored_label(
            if near > saved { WARN } else { MINT },
            format!("本规则近点 {near} · 节省 {saved} · 共享或隐藏 {shared}"),
        );
        if first.is_some() && button(ui, "定位近点") {
            return first;
        }
        ui.small("同刻发射位置的近似比较，实际重叠受机位和余辉影响。");
        let x = self.current();
        ui.label(format!("本次  {} 点 · {} 个近点", x.emitted, x.contested));
        if let Some(c) = &b.clip {
            for (l, stats) in c.layers.iter().zip(&x.layers) {
                let color = if stats.missed.is_empty() { DIM } else { WARN };
                ui.colored_label(
                    color,
                    format!(
                        "{}  {} / {} 点 · 漏键 {}",
                        l.name,
                        stats.emitted,
                        stats.requested,
                        stats.missed.len()
                    ),
                );
            }
        }
        None
    }
}
impl Inspector {
    pub(in crate::studio::contact::independent) fn ensemble_panel(
        &mut self,
        ui: &mut Ui,
        effect: &mcfx::effect::Effect,
        snapshot: &[u8],
        b: &mut Binding,
        tick: u32,
        message: &mut String,
    ) -> Option<u32> {
        let r = effect.simulation_report()?;
        // Keep member rows a single line so the virtual scroll height stays
        // accurate. Leave room for the outer scrollbar on a small screen.
        ui.spacing_mut().button_padding = egui::vec2(5., 3.);
        ui.spacing_mut().item_spacing = egui::vec2(5., 5.);
        let items: Vec<_> = r
            .instances
            .iter()
            .enumerate()
            .filter(|(_, x)| self.same_rule(r, x))
            .collect();
        let slot = (self.emitter, self.art.binding);
        let s = &mut self.art.ensemble;
        if s.slot != Some(slot) {
            s.slot = Some(slot);
            s.marked.clear();
            s.retime = None;
            s.spatial = Default::default();
            s.guide = Default::default();
        }
        let missing = if r.orphans > 0 {
            let valid = items.iter().map(|(_, x)| x.key.clone()).collect::<Vec<_>>();
            b.score.missing(&valid)
        } else {
            vec![]
        };
        if items.is_empty() {
            ui.colored_label(WARN, "本规则没有可编辑的实例，请检查触发条件与启用状态。");
            orphans(ui, &mut b.score, &missing);
            return None;
        }
        if !s.marked.is_empty() {
            let keys = items.iter().map(|(_, x)| &x.key).collect::<HashSet<_>>();
            s.marked.retain(|k| keys.contains(&k));
        }
        let at = items
            .iter()
            .position(|(_, x)| Some(x.track) == self.track && Some(x.event) == self.event)
            .unwrap_or_else(|| {
                items
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, (_, x))| x.start.abs_diff(tick))
                    .unwrap()
                    .0
            });
        let rule = Rule { r, items, at };
        let x = rule.current();
        choose_instance(self, r, x);
        let mut selected = rule.choose(ui);
        let mut jump = None;
        let art = &mut self.art;
        ui.horizontal_wrapped(|ui| {
            if button(ui, "起点") {
                jump = Some(x.start);
            }
            hit(ui.checkbox(&mut art.solo, "独奏"), "独奏本次");
            let title = if art.ensemble.grouped() && x.group.is_some() && !art.solo {
                "循环簇"
            } else {
                "循环"
            };
            hit(ui.checkbox(&mut art.repeat, title), "循环本次");
            hit(ui.checkbox(&mut art.hidden, "净画"), "净画本次");
            if b.clip.is_some()
                && hit(
                    ui.button("改源片段")
                        .on_hover_text("影响整条规则的所有实例，保留局部修改。"),
                    "改源片段",
                )
            {
                art.open_clip = true;
            }
        });
        let s = &mut art.ensemble;
        ui.horizontal_wrapped(|ui| {
            let muted = b.score.edits.iter().any(|e| e.key == x.key && e.muted);
            ui.colored_label(
                if x.clipped > 0 || x.emitted == 0 {
                    WARN
                } else {
                    MINT
                },
                format!(
                    "{} · {} 点",
                    if muted { "已静音" } else { tier(x.tier) },
                    x.emitted
                ),
            );
            if let Some(group) = b.score.group(&x.key) {
                ui.label(format!("簇 {}", group + 1));
            }
            if x.contested > 0 {
                ui.colored_label(WARN, format!("近点 {}", x.contested));
            }
            if x.clipped > 0 {
                ui.colored_label(WARN, format!("片尾少 {} 点", x.clipped));
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (page, label) in [
                (Page::Design, "编排"),
                (Page::Members, "成员"),
                (Page::Spatial, "空间"),
                (Page::Views, "机位"),
                (Page::Guide, "引导"),
                (Page::Budget, "联合预算"),
            ] {
                if s.grouped() || !matches!(page, Page::Spatial | Page::Views | Page::Guide) {
                    hit(ui.selectable_value(&mut s.page, page, label), label);
                }
            }
        });
        if !s.guided() {
            s.guide.release();
        }
        if !missing.is_empty() && s.page != Page::Budget {
            ui.colored_label(
                WARN,
                format!("{} 个实例未匹配 · 到联合预算处理", missing.len()),
            );
        }
        ui.push_id(
            ("ensemble", slot, (s.page == Page::Design).then_some(&x.key)),
            |ui| match s.page {
                Page::Spatial | Page::Views | Page::Guide => {
                    if !b.score.groups.is_empty() {
                        let current = b.score.group(&x.key);
                        let title = current.map_or_else(
                            || "切换到已有簇".into(),
                            |i| format!("{} · {}", i + 1, b.score.groups[i].name),
                        );
                        let combo = egui::ComboBox::from_id_salt("spatial_group")
                            .width(185.)
                            .truncate()
                            .selected_text(title)
                            .show_ui(ui, |ui| {
                                for (i, g) in b.score.groups.iter().enumerate() {
                                    let first = rule
                                        .items
                                        .iter()
                                        .filter(|(_, x)| x.group == Some(i))
                                        .min_by_key(|(_, x)| (x.emitted == 0, x.start));
                                    if hit(
                                        ui.add_enabled(
                                            first.is_some(),
                                            egui::Button::selectable(
                                                current == Some(i),
                                                format!(
                                                    "{} · {}  / {} 键",
                                                    i + 1,
                                                    g.name,
                                                    g.keys.len()
                                                ),
                                            ),
                                        ),
                                        &format!("空间簇{i}"),
                                    ) && let Some((_, lead)) = first
                                    {
                                        selected = Some(*lead);
                                        s.spatial = Default::default();
                                    }
                                }
                            });
                        hit(combo.response, "切换空间簇");
                    }
                    if let Some(group) = b.score.group(&x.key) {
                        let view = spatial::InspectorView {
                            effect,
                            slot,
                            group,
                            tick,
                        };
                        jump = if s.guided() {
                            view.guidance_panel(
                                ui,
                                &mut s.guide,
                                &mut b.score.groups[group],
                                x,
                                snapshot,
                            )
                        } else {
                            view.panel(ui, &mut s.spatial, b, s.page == Page::Views, message)
                        }
                        .or(jump);
                    } else {
                        ui.small("先在「成员」页勾选至少两次触发，点「编为一簇」。");
                        if button(ui, "选择成员编组") {
                            s.page = Page::Members;
                        }
                    }
                }
                Page::Budget => {
                    selected = rule.budget(ui, b).or(selected);
                    orphans(ui, &mut b.score, &missing);
                }
                Page::Members => selected = rule.members(ui, s, &mut b.score, message).or(selected),
                Page::Design if s.scope == Scope::One => individual(ui, b, &x.key),
                Page::Design => {
                    if let Some(g) = b.score.group(&x.key) {
                        arrange(ui, b, g, &x.key);
                    } else {
                        ui.small("这次触发还未编组。选中至少两个成员后创建新簇。");
                        selected = rule.members(ui, s, &mut b.score, message).or(selected);
                    }
                }
            },
        );
        if let Some(x) = selected {
            choose_instance(self, r, x);
            return Some(x.start);
        }
        jump
    }
}
