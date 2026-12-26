// An independent recovery copy contains its own scene sources. Never reconnect
// a project silently, even if a stale project path still exists.
use super::*;
use crate::studio::recovery::{Kind, Page};

impl Page {
    fn bundle_scene(&mut self, doc: &Scene, lib: &Library) -> Result<()> {
        for clip in &doc.clips {
            let src = lib.get(&clip.effect).context("场景源已移除")?;
            if let Some((bytes, policy)) = self.sources.get(&clip.effect) {
                ensure!(
                    bytes.as_bytes() == src.bytes && *policy == src.policy,
                    "同名图案存在两份不同内容"
                );
            } else {
                self.sources.insert(
                    clip.effect.clone(),
                    (String::from_utf8(src.bytes.clone())?, src.policy.clone()),
                );
            }
        }
        Ok(())
    }
    fn unpack(&self, doc: &Scene) -> Result<Library> {
        doc.load(|id| {
            let (data, policy) = self.sources.get(id).context("缺少快照中的图案")?;
            Source::new(id, data.as_bytes().to_vec(), policy.clone())
        })
    }
}
impl Flow {
    pub(in crate::studio) fn recoverable_changes(&self) -> bool {
        self.dirty()
            || self.flight.as_ref().is_some_and(|x| x.doc != x.saved)
            || self.skill.as_ref().is_some_and(|x| x.doc != x.saved)
            || self.trial.as_ref().is_some_and(|x| x.doc != x.saved)
            || self.joint.as_ref().is_some_and(|x| x.doc != x.saved)
            || self.fight.as_ref().is_some_and(|x| x.doc != x.saved)
            || self.desk.as_ref().is_some_and(|x| x.doc != x.saved)
            || self.arena.as_ref().is_some_and(|x| x.doc != x.saved)
    }
    pub(in crate::studio) fn may_recover(&self) -> bool {
        self.job.is_none()
            && !self.observer.busy()
            && self.pending.is_none()
            && self.flight.is_none()
            && self.skill.is_none()
            && self.trial.is_none()
            && self.fight.is_none()
            && self.joint.is_none()
            && self.arena.is_none()
            && self.desk.is_none()
            && self.gesture.is_none()
            && self.stage.draft.is_none()
    }
    pub(in crate::studio) fn recovery_pages(&self, pages: &mut Vec<Page>) -> Result<()> {
        if let Some(s) = &self.trial {
            pages.push(Page::new(Kind::Trial, &s.doc.label, &s.doc)?);
        }
        if let Some(s) = &self.fight {
            pages.push(Page::new(Kind::Melee, &s.doc.label, &s.doc)?);
        }
        if let Some(s) = &self.joint {
            pages.push(Page::new(Kind::Accord, &s.doc.label, &s.doc)?);
        }
        if let Some(s) = &self.skill {
            pages.push(Page::new(Kind::Skill, &s.doc.label, &s.doc)?);
        }
        if let Some(s) = &self.flight {
            pages.push(Page::new(Kind::Flight, &s.doc.label, &s.doc)?);
        }
        if let Some(s) = &self.desk {
            pages.push(Page::new(Kind::Practice, "实战练习", &s.doc)?);
        }
        if let Some(s) = &self.arena {
            let mut p = Page::new(Kind::Battle, &s.doc.label, &s.doc)?;
            for cast in &s.doc.casts {
                if !p.scenes.contains_key(&cast.scene) {
                    let (scene, lib) = s.roster.get(&cast.scene).context("缺少场景")?;
                    p.bundle_scene(scene, lib)?;
                    p.scenes
                        .insert(cast.scene.clone(), serde_json::to_string(scene)?);
                }
            }
            pages.push(p);
        }
        if self.step != Step::Welcome {
            let mut p = Page::new(Kind::Scene, &self.doc.label, &self.doc)?;
            p.bundle_scene(&self.doc, &self.lib)?;
            p.tick = self.tick;
            p.selected = self.selected;
            p.namespace = self.namespace.clone();
            pages.push(p);
        }
        Ok(())
    }
    pub(in crate::studio) fn from_recovery(page: &Page, root: &Path) -> Result<Self> {
        let mut f = Self::start(root.to_owned(), None)?;
        let raw = page.body.as_bytes();
        match page.kind {
            Kind::Effect => anyhow::bail!("请使用图案编辑器"),
            Kind::Scene => {
                let doc = Scene::parse(raw)?;
                let lib = page.unpack(&doc)?;
                f.reset(doc, lib, Step::Time);
                f.tick = page.tick.min(f.doc.duration_ticks - 1);
                f.namespace.clone_from(&page.namespace);
                f.selected = page.selected.min(f.doc.clips.len().saturating_sub(1));
                f.saved.id.clear();
                f.note = "已恢复为独立场景，保存会创建含图案的副本".into();
            }
            Kind::Battle => {
                let doc = mcfx::battle::Battle::parse(raw)?;
                let mut roster = mcfx::battle::Roster::new();
                for cast in &doc.casts {
                    if !roster.contains_key(&cast.scene) {
                        let scene = Scene::parse(
                            page.scenes.get(&cast.scene).context("无此场景")?.as_bytes(),
                        )?;
                        ensure!(scene.id == cast.scene, "恢复场景 ID 不一致");
                        let lib = page.unpack(&scene)?;
                        roster.insert(cast.scene.clone(), (scene, lib));
                    }
                }
                let mut editor = arena::Arena::new(doc, roster, root)?;
                editor.saved.id.clear();
                f.arena = Some(editor);
            }
            Kind::Flight => {
                let mut editor =
                    flight::StudioFlight::new(mcfx::flight::Flight::parse(raw)?, root)?;
                editor.saved.id.clear();
                f.flight = Some(editor);
            }
            Kind::Practice => {
                let mut editor = desk::Desk::new(mcfx::practice::Recipe::parse(raw)?, root, false)?;
                editor.saved.schema_version = 0;
                f.desk = Some(editor);
            }
            Kind::Melee => {
                let mut editor = melee::Editor::new(mcfx::melee::Melee::parse(raw)?, root)?;
                editor.saved.id.clear();
                f.fight = Some(editor);
            }
            Kind::Skill => {
                let mut editor =
                    skill::StudioSkill::new(mcfx::skill::Skill::parse(raw)?, None, root)?;
                editor.saved.id.clear();
                f.skill = Some(editor);
            }
            Kind::Accord => {
                let mut editor =
                    accord::Editor::new(mcfx::accord::Accord::parse(raw)?, None, root)?;
                editor.saved.id.clear();
                f.joint = Some(editor);
            }
            Kind::Trial => {
                let mut editor = trial::Editor::new(mcfx::trial::Trial::parse(raw)?, None, root)?;
                editor.saved.id.clear();
                f.trial = Some(editor);
            }
        }
        Ok(f)
    }
}
