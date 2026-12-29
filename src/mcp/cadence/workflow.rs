//! A selection travels in the explicit clipboard envelope. In-memory trials
//! never reach into the Studio window, start a game, or create project files.
mod compare;
mod plan;
mod proof;
mod render;

use super::{BTreeSet, Input, LAYERS, Map, Project, Trials, V, VARIANTS, definition, metrics};
use anyhow::{Context, Result, ensure};
pub(super) use compare::summary;
use mcfx::effect::cadence::screen::{Action, Rule, Settings};
use serde::Deserialize;
use serde_json::json;

pub(super) fn definitions(common: &V) -> Vec<V> {
    let tick = json!({"type":"integer","minimum":0});
    let index = json!({"type":"integer","minimum":0,"maximum":5});
    let trace = json!({"type":"integer","minimum":0,"maximum":12,"description":"Show fading earlier births, not actual live particles. Default 0."});
    let base = |keys: &[&str], mut extra: V| {
        for k in keys {
            extra[*k] = common[*k].clone();
        }
        extra
    };
    let source = |extra| {
        base(
            &[
                "draft", "document", "id", "proposal", "revision", "emitters",
            ],
            extra,
        )
    };
    let tok = &common["proposal"];
    let unit = json!({"type":"number","minimum":0,"maximum":1});
    let range = json!({"type":"object","additionalProperties":false,"required":["start","end","arc"],
      "properties":{"start":tick,"end":tick,"arc":{"type":"array","minItems":2,"maxItems":2,"items":unit}},
      "description":"Half-open ticks [start,end) with end > start. Arc is [a,b] with 0 <= a < b <= 1."});
    let variants = json!({"type":"array","minItems":1,"maxItems":VARIANTS,
       "items":{"type":"object","additionalProperties":false,"required":["name","action"],
       "properties":{"name":{"type":"string","minLength":1,"maxLength":64},
         "action":{"type":"string","enum":["auto","density","protect","thin","retime","essential","blank"]},"strength":unit}}});
    vec![
        definition(
            "selection_read",
            "Read a Studio clipboard draft or one of id, document, proposal. Returns selected layers, playhead, effective cameras and editable settings. Does not access an open window.",
            source(json!({"tick":tick})),
            &[],
            false,
        ),
        definition(
            "viewport_capture",
            "Render near-tier emission geometry as a PNG. Pass one of id, proposal, document, draft. Defaults to the draft's layer and tick. Camera index refers to the first selected layer. Offline preview only.",
            source(json!({"tick":tick,"camera":index,"history_ticks":trace})),
            &[],
            false,
        ),
        definition(
            "contour_analyze",
            "Inspect predicted motion and screen gaps, optionally at a tick. Pass one of id, proposal, document, draft. Each suggested selection targets an active gap; check it before stroke_repair.",
            source(json!({"tick":tick})),
            &[],
            false,
        ),
        definition(
            "contour_optimize",
            "Search up to six continuity alternatives on selected strokes with existing cadence.screen. Pass one of id, proposal, document or Studio draft. Keeps cameras, measurement settings, local rules and total budget fixed. Optional ticks are extra checkpoints, not an edit range. Returns a ranked shortlist of improving in-memory proposals or null recommendation. Inspect with candidate_render, cadence_preview and optionally observer_review. Does not save, build or launch Observer.",
            source(json!({
                "ticks":{"type":"array","items":tick,"minItems":1,"maxItems":8,"uniqueItems":true,
                    "description":"Default: automatically select up to four high-risk ticks from the original."},
                "max_trials":{"type":"integer","minimum":1,"maximum":VARIANTS,"default":5},
                "target_px":{"type":"number","minimum":4,"maximum":2048,"description":"Maximum preferred continuous break, in 1280×720 reference pixels."},
                "max_missing_ticks":{"type":"integer","minimum":1,"maximum":32},
                "gap_tolerance":{"type":"number","minimum":0,"maximum":0.02,"default":0,
                    "description":"Explicitly allow up to this absolute increase of estimated mean gap if a higher-priority risk improves. 0.005 means half a percentage point."},
                "limits":common["limits"]
            })),
            &[],
            false,
        ),
        definition(
            "stroke_repair",
            "Try 1–6 local screen rules on repeating ink strokes. Pass one of id, proposal, document, draft. Appends a rule, enabling contour + repair on each selected layer. Existing rules and pins stay. Scheduling may redistribute elsewhere. Default trials: auto, density, retime.",
            source(json!({"selection":range,"variants":variants,"limits":common["limits"]})),
            &["selection"],
            false,
        ),
        definition(
            "candidate_compare",
            "Compare 2–6 proposals with a common source. Shows budgets, warnings and deltas. Scores require matching layers and measurement conditions. No promotion or save.",
            json!({"proposals":{"type":"array","items":tok,"minItems":2,"maxItems":VARIANTS,"uniqueItems":true}}),
            &["proposals"],
            false,
        ),
        definition(
            "candidate_render",
            "Render a proposal as a PNG contact sheet. Tick-major then camera index, maximum eight panels. Uses one camera rig from the first selected layer. Does not replace cadence_preview or Observer.",
            base(
                &["proposal", "emitters"],
                json!({
          "ticks":{"type":"array","items":tick,"minItems":1,"maxItems":8,"uniqueItems":true},
          "cameras":{"type":"array","items":index,"minItems":1,"maxItems":6,"uniqueItems":true},
          "history_ticks":trace}),
            ),
            &["proposal", "ticks"],
            false,
        ),
        definition(
            "experiment_history",
            "List up to 12 recent in-memory trials, newest first, including parent, preview state, budget blocks and any supplied Observer summary. Optional proposal filters by source. Revalidate before preview or apply.",
            json!({"proposal":tok}),
            &[],
            false,
        ),
        definition(
            "observer_plan",
            "Plan a non-looping Observer A/B/C trial for 1–4 fully written strokes. Use id, document or Studio draft. Provide two proposals or omit them to try other balance modes (even, joint, off). Pick 1–31 slow and fast ticks in total, each after the empty background at tick 1, and a critical subset. Optional views restrict the trial to specific cameras (18 passes each). Partial coverage cannot recommend a global winner. Read only. No capture or project edits.",
            base(
                &["draft", "document", "id", "revision", "emitters"],
                json!({
                    "proposals":{"type":"array","minItems":2,"maxItems":2,"uniqueItems":true,"items":tok},
                    "slow":{"type":"array","minItems":1,"maxItems":30,"uniqueItems":true,"items":tick},
                    "fast":{"type":"array","minItems":1,"maxItems":30,"uniqueItems":true,"items":tick},
                    "critical":{"type":"array","minItems":1,"maxItems":8,"uniqueItems":true,"items":tick},
                    "views":{"type":"array","minItems":1,"maxItems":4,"uniqueItems":true,
                        "items":{"type":"string","enum":["front","side","detail","top"]}},
                    "include_inputs":{"type":"boolean","description":"For the local capture bridge. Return resolved UTF-8 texts and shared 256-point reference curves."}
                }),
            ),
            &["slow", "fast", "critical"],
            false,
        ),
        definition(
            "observer_review",
            "Check supplied Observer receipts against one source (id, proposal, document or draft). Provide the built mcfx-manifest.json object, plan.packs entry and matching playback.runs rows. Reports packet mismatches, stalls and client incidents. Does not run Observer or authenticate files.",
            base(
                &["draft", "document", "id", "proposal", "revision"],
                json!({"manifest":{"type":"object"},"pack":{"type":"object"},"runs":{"type":"array","items":{"type":"object"},"minItems":1,"maxItems":64}}),
            ),
            &["manifest", "pack", "runs"],
            false,
        ),
    ]
}

pub(super) fn emitters(v: &V) -> Result<Vec<String>> {
    let ids: Vec<String> = serde_json::from_value(v.clone())?;
    ensure!(
        (1..=LAYERS).contains(&ids.len()) && ids.iter().collect::<BTreeSet<_>>().len() == ids.len(),
        "select 1–{LAYERS} distinct emitters"
    );
    Ok(ids)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Region {
    start: u32,
    end: u32,
    arc: [f64; 2],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trial {
    name: String,
    action: Action,
    strength: Option<f64>,
}

pub(super) fn append_rule(target: &mut V, selection: &V, edit: &Map<String, V>) -> Result<()> {
    let Region { start, end, arc } = serde_json::from_value(selection.clone())?;
    ensure!(start < end, "expected non-empty [start, end) selection");
    let r = Rule {
        start,
        end,
        arc,
        action: serde_json::from_value(edit["action"].clone())?,
        strength: serde_json::from_value(edit["strength"].clone())?,
    };
    ensure!(target.is_object(), "expected cadence object");
    target["mode"] = json!("contour");
    let screen = &mut target["screen"];
    if screen.is_null() {
        *screen = json!({});
    }
    ensure!(screen.is_object(), "expected cadence.screen object");
    screen["profile"] = json!("repair");
    let rules = &mut screen["rules"];
    if rules.is_null() {
        *rules = json!([]);
    }
    rules
        .as_array_mut()
        .context("expected rules array")?
        .push(json!(r));
    Ok(())
}

pub(super) struct Selection<'a> {
    pub(super) ids: Vec<String>,
    pub(super) layers: Vec<&'a V>,
    tick: u32,
    pub(super) duration: u32,
}

impl<'a> Selection<'a> {
    fn read(args: &V, doc: &'a V, input: &Input, trials: &Trials) -> Result<Self> {
        let rows = doc["emitters"].as_array().context("expected emitters")?;
        let clipboard = input
            .base
            .studio
            .as_ref()
            .and_then(|s| s.selection.as_ref());
        let ids = if let Some(explicit) = args.get("emitters") {
            emitters(explicit)?
        } else if let Some(key) = args.get("proposal") {
            trials.get(key)?.emitters.clone()
        } else if let Some(s) = clipboard {
            vec![s.emitter.clone()]
        } else {
            let strokes = rows
                .iter()
                .filter(|r| r["source"]["kind"] == "ink_stroke")
                .collect::<Vec<_>>();
            ensure!(
                strokes.len() == 1,
                "pass emitters to select layers explicitly"
            );
            emitters(&json!([strokes[0]["id"]]))?
        };
        let duration = u32::try_from(
            doc["timeline"]["duration_ticks"]
                .as_u64()
                .context("missing duration")?,
        )?;
        let tick = match args.get("tick") {
            Some(t) => u32::try_from(t.as_u64().context("invalid tick")?)?,
            None => clipboard.map_or(0, |s| s.tick),
        };
        ensure!(tick < duration, "tick out of range");
        let layers = ids
            .iter()
            .map(|id| {
                rows.iter()
                    .find(|r| r["id"] == *id)
                    .with_context(|| format!("unknown emitter {id}"))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            ids,
            layers,
            tick,
            duration,
        })
    }

    pub(super) fn settings(layer: &V) -> Result<Settings> {
        let v = &layer["cadence"]["screen"];
        if v.is_null() {
            Ok(Settings::default())
        } else {
            Ok(serde_json::from_value(v.clone())?)
        }
    }

    fn repair(&self, args: &V) -> Result<V> {
        let region: Region = serde_json::from_value(args["selection"].clone())?;
        let [a, b] = region.arc;
        ensure!(
            region.start < region.end && region.end <= self.duration && a >= 0. && a < b && b <= 1.,
            "selection requires 0 <= start < end <= duration and 0 <= a < b <= 1"
        );
        for layer in &self.layers {
            let cfg = &layer["cadence"];
            let schedule = &layer["schedule"];
            ensure!(
                layer["source"]["kind"] == "ink_stroke"
                    && schedule["interval_ticks"].as_u64().is_some_and(|v| v > 1),
                "select repeating ink strokes with interval_ticks > 1"
            );
            let end = cfg["end"]
                .as_u64()
                .filter(|v| *v > 0)
                .unwrap_or(u64::from(self.duration));
            ensure!(
                u64::from(region.start)
                    >= cfg["start"]
                        .as_u64()
                        .unwrap_or(0)
                        .max(schedule["start_tick"].as_u64().unwrap_or(0))
                    && u64::from(region.end)
                        <= end.min(
                            schedule["end_tick"]
                                .as_u64()
                                .unwrap_or(u64::from(self.duration))
                        ),
                "selection outside active schedule or cadence interval for {}",
                layer["id"]
            );
        }
        let edits = if let Some(v) = args.get("variants") {
            serde_json::from_value::<Vec<Trial>>(v.clone())?
        } else {
            vec![
                Trial {
                    name: "自动补笔".into(),
                    action: Action::Auto,
                    strength: None,
                },
                Trial {
                    name: "加密".into(),
                    action: Action::Density,
                    strength: None,
                },
                Trial {
                    name: "调时".into(),
                    action: Action::Retime,
                    strength: None,
                },
            ]
        };
        ensure!((1..=VARIANTS).contains(&edits.len()), "expected 1–6 trials");
        let variants = edits
            .into_iter()
            .map(|edit| {
                json!({"name":edit.name,"settings":{
            "action":edit.action,"strength":edit.strength.unwrap_or(1.)}})
            })
            .collect::<Vec<_>>();
        let mut request =
            json!({"emitters":self.ids,"selection":args["selection"],"variants":variants});
        if let Some(token) = args.get("proposal") {
            request["proposal"] = token.clone();
        }
        Ok(request)
    }
}

impl Trials {
    pub(in crate::mcp) fn workflow(&mut self, p: &Project, name: &str, args: &V) -> Result<V> {
        match name {
            "candidate_compare" => return self.compare_proposals(p, args),
            "experiment_history" => return self.recent(args),
            _ => {}
        }
        let input = self.input(p, args)?;
        let src = &input.base;
        let bytes = src.resolve(p)?;
        if name == "observer_review" {
            let feedback = proof::review(src, &bytes, args)?;
            if let Some((_, t)) = self
                .proposals
                .iter_mut()
                .find(|(token, _)| args["proposal"] == *token)
            {
                t.feedback = Some(feedback.clone());
            }
            return Ok(feedback);
        }
        let doc: V = serde_json::from_slice(&bytes)?;
        let s = Selection::read(args, &doc, &input, self)?;
        let origin = input.origin.as_ref().map(|x| &x.resolved);
        match name {
            "selection_read" => {
                let layers=s.layers.iter().map(|r| Ok::<_,anyhow::Error>(json!({
                    "id":r["id"],"label":r["label"],"kind":r["source"]["kind"],
                    "schedule":r["schedule"],"cadence":r["cadence"],"cameras":Selection::settings(r)?.cameras
                }))).collect::<Result<Vec<_>>>()?;
                Ok(
                    json!({"id":src.id,"revision":origin,"input_sha256":src.stamp.resolved,
                    "duration":s.duration,"tick":s.tick,"emitters":s.ids,"layers":layers,
                    "policy":src.policy,"draft":src.studio.is_some()}),
                )
            }
            "observer_plan" => self.plan(p, args, &input, &s),
            "contour_optimize" => {
                let (search, request) = super::optimize::Search::prepare(&s, args)?;
                self.audition(p, &request, input, Some(search))
            }
            "stroke_repair" => self.audition(p, &s.repair(args)?, input, None),
            "viewport_capture" | "candidate_render" => render::draw(src, &bytes, &s, args),
            "contour_analyze" => {
                let metrics = metrics::measure(p, src, &s.ids, Some(s.tick as usize))?;
                let mut suggestions = Vec::new();
                for r in metrics["layers"].as_array().unwrap() {
                    let screen = &r["screen"];
                    if let Some(t) = screen["worst_tick"].as_u64()
                        && screen["longest_px"].as_f64().is_some_and(|v| v > 0.)
                        && screen["arc"][0].as_f64() < screen["arc"][1].as_f64()
                    {
                        suggestions.push(json!({"emitters":[r["id"]],"longest_px":screen["longest_px"],
                            "camera":screen["camera"],"selection":{"start":t,"end":t+1,"arc":screen["arc"]}}));
                    }
                }
                Ok(
                    json!({"id":src.id,"revision":origin,"tick":s.tick,"metrics":metrics,"suggestions":suggestions}),
                )
            }
            _ => unreachable!("workflow dispatch"),
        }
    }
}
