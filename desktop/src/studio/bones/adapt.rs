//! Mapping and preview are editor state. Applying writes ordinary, independent pose tracks.
use super::*;
use anyhow::{Context, Result};
use mcfx::{
    effect::skeleton::{
        animation::Motion,
        retarget::{Mapping, Mode as Pass},
    },
    project::{MapAsset, PoseAsset, RigAsset},
};
use std::path::Path;
mod board;
mod controls;
mod shapes;
use board::Brush;
use mcfx::effect::skeleton::{
    animation::{Kind, Target},
    retarget::{Bind, Review},
};
#[derive(Default)]
struct Shelf {
    root: std::path::PathBuf,
    rigs: Vec<String>,
    maps: Vec<String>,
    actions: Vec<String>,
    rig: String,
    map: String,
    action: String,
    key: String,
    label: String,
}
impl Shelf {
    fn refresh(&mut self, root: &Path) -> Result<()> {
        self.rigs = RigAsset::list(root)?;
        self.maps = MapAsset::list(root)?;
        self.actions = PoseAsset::list(root)?;
        self.root = root.into();
        Ok(())
    }
}
fn pick(ui: &mut Ui, label: &str, list: &[String], id: &mut String) {
    if !list.contains(id) {
        *id = list.first().cloned().unwrap_or_default();
    }
    egui::ComboBox::from_id_salt(label)
        .selected_text(if id.is_empty() { label } else { id.as_str() })
        .width(116.)
        .show_ui(ui, |ui| {
            for item in list {
                ui.selectable_value(id, item.clone(), item);
            }
        });
}
fn original(flying: bool) -> Skeleton {
    let mut doc: Value = serde_json::from_slice(if flying {
        crate::studio::CRANE
    } else {
        crate::studio::GLANCE
    })
    .unwrap();
    serde_json::from_value(doc["emitters"][0]["source"]["settings"].take()).unwrap()
}
#[derive(Default)]
pub(super) struct Bench {
    source: Option<Skeleton>,
    motion: Option<Motion>,
    mapping: Option<Mapping>,
    base: Option<Skeleton>,
    last: Option<Skeleton>,
    status: String,
    shelf: Shelf,
    page: usize,
    input: usize,
    output: usize,
    mirror: bool,
    anchor: Option<(usize, usize)>,
    overlay: bool,
    manual_camera: bool,
    rest: bool,
    wire: bool,
    brush: Brush,
    review: Option<(Skeleton, Review)>,
    contact_end: u32,
    needs_reference: bool,
}
impl Studio {
    pub(in crate::studio) fn open_adaptation(&mut self) {
        let id = self.doc["id"].as_str().unwrap_or_default();
        if !matches!(id, "luan" | "suling" | "whelp_a" | "whelp_b" | "whelp") {
            return;
        }
        let flying = matches!(id, "luan" | "suling");
        if let Some(s) = self.rig_current() {
            let d = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
            let bench = &mut self.rig.bench;
            if bench.example(flying, &s, d).is_ok() {
                // A/B/C on a built-in start from its same unposed target.
                let mut base = s.clone();
                base.edit_animation().take =
                    mcfx::effect::skeleton::animation::Animation::empty(s.joints.len()).take;
                bench.base = Some(base);
                bench.last = Some(s);
                bench.input = if flying { 7 } else { 2 };
                bench.output = if flying { 8 } else { 2 };
            }
        }
    }
    pub(super) fn target_shapes(&mut self, ui: &mut Ui) {
        let root = self.action_root();
        let b = &mut self.rig.bench;
        if b.shelf.root != root
            && let Err(e) = b.shelf.refresh(&root)
        {
            b.status = e.to_string();
        }
        let mut insert = None;
        ui.horizontal_wrapped(|ui| {
            if !b.shelf.rigs.is_empty() {
                pick(ui, "工程骨架", &b.shelf.rigs, &mut b.shelf.rig);
                if button(ui, "插入骨架") {
                    match RigAsset::open(&root, &b.shelf.rig) {
                        Ok(a) => insert = Some(a),
                        Err(e) => b.status = e.to_string(),
                    }
                }
            }
            if button(ui, "刷新库")
                && let Err(e) = b.shelf.refresh(&root)
            {
                b.status = e.to_string()
            }
        });
        if let Some(a) = insert {
            self.rig_add(&a.label, a.rig);
            self.rig.page = 11;
            self.rig.rest = false;
        }
        ui.horizontal_wrapped(|ui| {
            for (i, label) in ["青鸾骨架", "素翎骨架", "幼龙骨架"].into_iter().enumerate()
            {
                if button(ui, label) {
                    self.rig_add(
                        ["青鸾", "素翎", "幼龙"][i],
                        if i == 2 {
                            shapes::whelp()
                        } else {
                            shapes::avian(i == 0)
                        },
                    );
                    self.rig.page = 11;
                    self.rig.rest = false;
                }
            }
        });
    }
}
impl Bench {
    fn open(&mut self, m: Motion, src: Skeleton, s: &Skeleton, d: u32) -> Result<()> {
        let mapping = Mapping::auto_for_duration(&m, s, d)?;
        self.status = format!(
            "已匹配 {} 到 {} 关节，{} 刻",
            mapping.source.len(),
            mapping.rows.len(),
            m.duration
        );
        self.source = Some(src);
        self.motion = Some(m);
        self.mapping = Some(mapping);
        if self.last.as_ref() != Some(s) {
            self.base = Some(s.clone());
            self.last = None;
        }
        self.review = None;
        self.anchor = None;
        self.input = 0;
        self.output = 0;
        self.needs_reference = false;
        self.rest = false;
        self.page = 0;
        Ok(())
    }
    fn example(&mut self, flying: bool, s: &Skeleton, d: u32) -> Result<()> {
        let src = original(flying);
        let m = src.motion(if flying { 240 } else { 260 })?;
        self.open(m, src, s, d)
    }
    fn apply(&mut self, s: &mut Skeleton, d: u32, pass: Pass) -> Result<()> {
        let map = self.mapping.as_ref().context("请先选择动作")?;
        let m = self.motion.as_ref().unwrap();
        let base = if self.last.as_ref() == Some(s) {
            self.base.as_ref().unwrap()
        } else {
            &*s
        };
        let out = map.transfer(m, base, d, pass)?;
        self.status = format!(
            "已写入姿态轨 · {} 个动态目标",
            out.animation.as_ref().unwrap().take.targets.len()
        );
        self.review = None;
        self.rest = false;
        self.base = Some(base.clone());
        self.last = Some(out.clone());
        *s = out;
        Ok(())
    }
    pub(super) fn duration(&self) -> u32 {
        self.motion.as_ref().map_or(0, |m| m.duration)
    }
    fn use_action(&mut self, root: &Path, s: &Skeleton, d: u32) -> Result<()> {
        self.needs_reference = false;
        let mut m = PoseAsset::open(root, &self.shelf.action)?.motion;
        if m.reference.is_none() {
            self.needs_reference = true;
            let a = RigAsset::open(root, &self.shelf.rig).context("旧动作需选择原骨架模板")?;
            m.attach_reference(&a.rig)?;
        }
        self.open(m.clone(), m.preview_rig()?, s, d)
    }
    pub(super) fn panel(
        &mut self,
        ui: &mut Ui,
        s: &mut Skeleton,
        t: u32,
        d: u32,
        root: &Path,
    ) -> Option<u32> {
        self.output = self.output.min(s.joints.len() - 1);
        if self
            .mapping
            .as_ref()
            .is_some_and(|a| !a.matches(self.motion.as_ref().unwrap(), s))
        {
            self.mapping = None;
            self.source = None;
            self.motion = None;
            self.review = None;
            self.status = "绑定姿态有变动，请重新选择动作".into();
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("源动作");
            for (i, title) in ["惊鸿起飞", "回眸动作"].into_iter().enumerate() {
                if button(ui, title)
                    && let Err(e) = self.example(i == 0, s, d)
                {
                    self.status = e.to_string();
                }
            }
        });
        if !self.shelf.actions.is_empty() {
            ui.horizontal_wrapped(|ui| {
                pick(ui, "工程动作", &self.shelf.actions, &mut self.shelf.action);
                if button(ui, "载入动作")
                    && let Err(e) = self.use_action(root, s, d)
                {
                    self.status = e.to_string();
                }
            });
            if self.needs_reference {
                ui.small("旧动作缺少参考姿态。请在上方选择源骨架，再载入动作。");
            }
        }
        if self.mapping.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                ui.spacing_mut().button_padding.x = 4.;
                for (pass, title) in [
                    (Pass::Direct, "A 基础映射"),
                    (Pass::Fit, "B 比例适配"),
                    (Pass::Protect, "C 接触保护"),
                ] {
                    if button(ui, title)
                        && let Err(e) = self.apply(s, d, pass)
                    {
                        self.status = e.to_string();
                    }
                }
            });
            ui.small("应用会写入姿态轨，可撤销。改完映射后再应用一次。");
        }
        ui.colored_label(MINT, &self.status);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.spacing_mut().button_padding.x = 4.;
            for (i, name) in ["关节匹配", "绘制权重", "骨架资产", "适配分析"]
                .into_iter()
                .enumerate()
            {
                if hit(ui.selectable_label(self.page == i, name), name) {
                    self.page = i;
                }
            }
        });
        if self.page != 1 {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.rest, "绑定姿势");
                ui.checkbox(&mut self.overlay, "重叠对照");
                ui.checkbox(&mut self.manual_camera, "固定镜头");
            });
        }
        match self.page {
            1 => self.weights(ui, s),
            2 => {
                if let Err(e) = self.assets(ui, s, root, d) {
                    self.status = e.to_string()
                }
            }
            3 => return self.analysis(ui, s, t, d),
            _ => self.matching(ui, s, d),
        }
        None
    }
    #[cfg(test)]
    fn archive(&self, root: &Path, id: &str, label: &str, s: &Skeleton) -> Result<()> {
        RigAsset::capture(id, label, s).save_new(root)?;
        MapAsset {
            format: "mcfx-map-v1".into(),
            id: id.into(),
            label: label.into(),
            mapping: self.mapping.clone().unwrap(),
        }
        .save_new(root)
    }
}
#[cfg(test)]
impl Studio {
    pub(in crate::studio) fn archive_rig(&self, root: &Path, id: &str, label: &str) -> Result<()> {
        self.rig
            .bench
            .archive(root, id, label, &self.rig_current().unwrap())
    }
}
