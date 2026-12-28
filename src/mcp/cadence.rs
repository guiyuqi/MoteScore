//! Bounded, process-local alternatives. Only a revision-checked apply or undo
//! may save a pattern. Never replace a linked snapshot with its resolved form.
mod metrics;

use super::{V, definition, revision};
use anyhow::{Context, Result, ensure};
use mcfx::{
    exchange::{DOC_BYTES as SIZE, Draft, LAYERS},
    project::Project,
    quality::Policy,
};
use serde::Deserialize;
use serde_json::{Map, json};
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

const VARIANTS: usize = 6;

pub(super) fn definitions(write: bool) -> Vec<V> {
    let token = json!({"type":"string","description":"Opaque token from this running MCP session"});
    let rev = json!({"type":"string","description":"Exact project revision returned by cadence_compare or cadence_apply"});
    let id = json!({"type":"string","pattern":"^[a-z0-9_]{1,48}$"});
    let limit = json!({"type":"integer","minimum":0});
    let mut defs = vec![
        definition(
            "cadence_compare",
            "Try independent partial cadence settings on the same emitters. Pass one of saved id, parent proposal or inline document (preview only), or draft copied in Studio. For draft, return cadence_preview.studio_patch to the user. Preserves other fields. Compares authored and near-view budgets, lifetime and contour predictions. No project writes.",
            json!({
                "id": id, "proposal": token, "document":{"type":"object"}, "revision":rev,
                "draft":{"type":"object","description":"Exact Studio clipboard envelope, including session, policy, and the verbatim document string. Do not edit."},
                "emitters":{"type":"array","items":id,"uniqueItems":true,"minItems":1,"maxItems":LAYERS},
                "variants":{"type":"array","minItems":1,"maxItems":VARIANTS,
                    "items":{"type":"object","required":["name","settings"],"additionalProperties":false,"properties":{
                        "name":{"type":"string","minLength":1,"maxLength":64},
                        "settings":{"type":"object","minProperties":1,
                            "description":"Partial emitter.cadence fields from schema_get(pattern). Try mode contour, balance 0.5, forecast 4, view balanced. Arrays replace their whole field."}
                    }}},
                "limits":{"type":"object","additionalProperties":false,"properties":{
                    "peak":limit, "total":limit, "alive":limit, "stress":limit
                },"description":"Optional stricter limits on source peak commands, total commands, estimated alive peak and stress peak. Branches inherit limits."}
            }),
            &["emitters", "variants"],
            false,
        ),
        definition(
            "cadence_preview",
            "Inspect an in-memory candidate. Optional tick returns up to 128 near-view emission sites plus source transfer diagnostics. include_document returns the editable draft. Eligible Studio draft trials return studio_patch to paste back into the original Studio window. No direct window access.",
            json!({"proposal":token,"tick":{"type":"integer","minimum":0},"include_document":{"type":"boolean"}}),
            &["proposal"],
            false,
        ),
    ];
    if write {
        defs.push(definition("cadence_apply",
            "Apply one eligible proposal based on a saved pattern. Checks the raw source, resolved dependencies, budget and revision. Returns undo and revision. No build.",
            json!({"proposal":token,"revision":rev}),&["proposal","revision"],true));
        defs.push(definition("cadence_undo",
            "Restore the exact pre-apply source bytes using the undo token and revision returned by cadence_apply. Refuses concurrent changes. No build.",
            json!({"undo":token,"revision":rev}),&["undo","revision"],true));
    }
    defs
}

// pattern_get revisions deliberately cover resolved bytes. Two source edits
// can resolve identically, so proposals also bind the raw file and sidecar.
#[derive(Clone, PartialEq)]
struct Stamp {
    raw: String,
    resolved: String,
    policy: Option<String>,
}
struct Source {
    id: String,
    bytes: Vec<u8>,
    policy: Policy,
    stamp: Stamp,
    studio: Option<Arc<Draft>>,
}
impl Source {
    fn studio(draft: Draft) -> Result<Self> {
        draft.validate()?;
        let doc: V = serde_json::from_str(&draft.document)?;
        let bytes = draft.document.as_bytes().to_vec();
        let raw = revision(&bytes);
        Ok(Self {
            id: doc["id"].as_str().context("draft id required")?.into(),
            stamp: Stamp {
                resolved: raw.clone(),
                raw,
                policy: Some(revision(&serde_json::to_vec(&draft.policy)?)),
            },
            bytes,
            policy: draft.policy.clone(),
            studio: Some(Arc::new(draft)),
        })
    }

    fn saved(p: &Project, id: &str) -> Result<Self> {
        let raw = p.raw_effect(id)?;
        let policy = p.read_policy(id)?;
        Self::new(p, id, raw, policy.as_deref())
    }

    fn new(p: &Project, id: &str, bytes: Vec<u8>, policy: Option<&[u8]>) -> Result<Self> {
        ensure!(bytes.len() <= SIZE, "pattern exceeds 4 MB");
        let stamp = Stamp {
            raw: revision(&bytes),
            resolved: revision(&p.resolve_behaviors(bytes.clone())?),
            policy: policy.map(revision),
        };
        Ok(Self {
            id: id.to_owned(),
            bytes,
            policy: policy.map(Policy::parse).transpose()?.unwrap_or_default(),
            stamp,
            studio: None,
        })
    }

    fn changed(&self, p: &Project, doc: &V) -> Result<Self> {
        let bytes = if self.studio.is_some() {
            serde_json::to_vec(doc)?
        } else {
            serde_json::to_vec_pretty(doc)?
        };
        ensure!(bytes.len() <= SIZE, "pattern exceeds 4 MB");
        Ok(Self {
            id: self.id.clone(),
            stamp: Stamp {
                raw: revision(&bytes),
                resolved: if self.studio.is_some() {
                    revision(&bytes)
                } else {
                    revision(&p.resolve_behaviors(bytes.clone())?)
                },
                policy: self.stamp.policy.clone(),
            },
            bytes,
            policy: self.policy.clone(),
            studio: self.studio.clone(),
        })
    }

    fn resolve(&self, p: &Project) -> Result<Vec<u8>> {
        // Studio has already resolved project assets. Its unsaved buffer is
        // authoritative even when the agent's project contains matching IDs.
        if self.studio.is_some() {
            return Ok(self.bytes.clone());
        }
        let bytes = p.resolve_behaviors(self.bytes.clone())?;
        ensure!(
            revision(&bytes) == self.stamp.resolved,
            "dependency conflict, repeat cadence_compare"
        );
        Ok(bytes)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Variant {
    name: String,
    settings: Map<String, V>,
}

struct Candidate {
    source: Source,
    // None means Studio draft. Inline documents have no authority to overwrite a saved pattern.
    origin: Option<Stamp>,
    limits: metrics::Limits,
    emitters: Vec<String>,
    eligible: bool,
}
struct Undo {
    source: Source,
    expected: Stamp,
}
#[derive(Default)]
pub(super) struct Trials {
    proposals: VecDeque<(String, Candidate)>,
    history: VecDeque<(String, Undo)>,
    next: u64,
}
impl Trials {
    fn token(&mut self, kind: &str, source: &Source) -> String {
        self.next += 1;
        format!("{kind}-{}-{}", self.next, source.stamp.raw)
    }

    fn get(&self, key: &V) -> Result<&Candidate> {
        self.proposals
            .iter()
            .find(|(id, _)| key == id)
            .map(|(_, v)| v)
            .context("unknown or expired proposal, repeat cadence_compare")
    }

    pub(super) fn compare(&mut self, p: &Project, args: &V) -> Result<V> {
        ensure!(
            ["id", "proposal", "document", "draft"]
                .iter()
                .filter(|k| args.get(**k).is_some())
                .count()
                == 1,
            "provide exactly one of id, proposal, document or draft"
        );
        let emitters: Vec<String> = serde_json::from_value(args["emitters"].clone())?;
        ensure!(
            (1..=LAYERS).contains(&emitters.len())
                && emitters.iter().collect::<BTreeSet<_>>().len() == emitters.len(),
            "select 1–{LAYERS} distinct emitters"
        );
        let variants = args["variants"].as_array().context("expected variants")?;
        ensure!(
            (1..=VARIANTS).contains(&variants.len()),
            "provide 1–{VARIANTS} variants"
        );
        let limits = args
            .get("limits")
            .cloned()
            .map(serde_json::from_value::<metrics::Limits>)
            .transpose()?
            .unwrap_or_default();

        let saved;
        let (base, origin, mut limits) = if let Some(id) = args["id"].as_str() {
            saved = Source::saved(p, id)?;
            (&saved, Some(saved.stamp.clone()), limits)
        } else if args.get("proposal").is_some() {
            let parent = self.get(&args["proposal"])?;
            if let Some(stamp) = &parent.origin {
                check_current(p, &parent.source.id, stamp)?;
            }
            (
                &parent.source,
                parent.origin.clone(),
                parent.limits.tighten(limits),
            )
        } else if let Some(draft) = args.get("draft") {
            saved = Source::studio(serde_json::from_value(draft.clone())?)?;
            (&saved, None, limits)
        } else {
            let draft = &args["document"];
            saved = Source::new(
                p,
                draft["id"].as_str().context("draft id required")?,
                serde_json::to_vec(draft)?,
                None,
            )?;
            (&saved, None, limits)
        };
        let current = origin.as_ref().map(|stamp| &stamp.resolved);
        if let Some(rev) = args.get("revision") {
            ensure!(
                current.is_some_and(|value| rev == value),
                "revision conflict, reload the saved document"
            );
        }
        let base_doc: V = serde_json::from_slice(&base.bytes)?;
        let layers = base_doc["emitters"]
            .as_array()
            .context("missing emitters")?;
        let positions = emitters
            .iter()
            .map(|id| {
                layers
                    .iter()
                    .position(|e| e["id"] == *id)
                    .with_context(|| format!("unknown emitter {id}"))
            })
            .collect::<Result<Vec<_>>>()?;
        let baseline = metrics::measure(p, base, &emitters, None)?;
        if args.get("proposal").is_none() {
            limits = limits.tighten(metrics::Limits::from_baseline(&baseline));
        }

        // Hold successful siblings until every variant has used the same baseline.
        let mut pending = Vec::new();
        let mut rows = Vec::new();
        for (index, case) in variants.iter().enumerate() {
            let attempt = (|| -> Result<_> {
                let edit: Variant = serde_json::from_value(case.clone())?;
                ensure!(
                    !edit.name.trim().is_empty() && edit.name.chars().count() <= 64,
                    "variant name must have 1–64 characters"
                );
                ensure!(
                    !edit.settings.is_empty() && serde_json::to_vec(&edit.settings)?.len() <= 16384,
                    "provide a non-empty cadence patch up to 16 KiB"
                );
                let mut doc = base_doc.clone();
                for &i in &positions {
                    let target = &mut doc["emitters"][i]["cadence"];
                    if target.is_null() {
                        *target = json!({});
                    }
                    target
                        .as_object_mut()
                        .context("invalid cadence settings")?
                        .extend(edit.settings.clone());
                }
                let source = base.changed(p, &doc)?;
                let report = metrics::measure(p, &source, &emitters, None)?;
                let mut blocked = limits.check(&report);
                if origin.is_none() {
                    blocked.push("inline_document");
                }
                if doc == base_doc {
                    blocked.push("unchanged");
                }
                let row = json!({"index":index,"name":edit.name,"metrics":report,"eligible":blocked.is_empty(),"blocked":blocked});
                Ok((
                    row,
                    Candidate {
                        source,
                        origin: origin.clone(),
                        limits,
                        emitters: emitters.clone(),
                        eligible: blocked.is_empty(),
                    },
                ))
            })();
            match attempt {
                Ok((row, candidate)) => {
                    pending.push((rows.len(), candidate));
                    rows.push(row);
                }
                Err(err) => rows.push(json!({"index":index,"error":format!("{err:#}")})),
            }
        }
        let mut out = json!({"id":base.id,"revision":current,"policy":base.policy,"baseline":baseline,
            "limits":limits,"variants":rows});
        for (index, candidate) in pending {
            let token = self.token("proposal", &candidate.source);
            out["variants"][index]["proposal"] = json!(token);
            self.proposals.push_back((token, candidate));
        }
        while self.proposals.len() > 12 {
            self.proposals.pop_front();
        }
        Ok(out)
    }

    pub(super) fn preview(&self, p: &Project, args: &V) -> Result<V> {
        let trial = self.get(&args["proposal"])?;
        let src = &trial.source;
        if let Some(stamp) = &trial.origin {
            check_current(p, &src.id, stamp)?;
        }
        let tick = args
            .get("tick")
            .map(|v| usize::try_from(v.as_u64().context("invalid tick")?).context("tick too large"))
            .transpose()?;
        let mut out = json!({"id":src.id,"eligible":trial.eligible,
            "revision":trial.origin.as_ref().map(|s|&s.resolved),
            "metrics":metrics::measure(p,src,&trial.emitters,tick)?});
        if let Some(draft) = &src.studio {
            let blocked = trial.limits.check(&out["metrics"]);
            if blocked.is_empty() {
                match draft.patch(&serde_json::from_slice(&src.bytes)?) {
                    Ok(patch) => out["studio_patch"] = patch,
                    Err(e) => out["studio_note"] = json!(format!("{e:#}")),
                }
            } else {
                out["studio_blocked"] = json!(blocked);
            }
        }
        if args["include_document"] == true {
            out["document"] = serde_json::from_slice(&src.bytes)?;
        }
        Ok(out)
    }

    pub(super) fn commit(&mut self, p: &mut Project, name: &str, args: &V) -> Result<V> {
        let applying = name == "cadence_apply";
        let (next, expected) = if applying {
            let trial = self.get(&args["proposal"])?;
            ensure!(
                trial.eligible,
                "draft, unchanged or over budget; inspect blocked and repeat cadence_compare"
            );
            (
                &trial.source,
                trial.origin.as_ref().context("draft cannot be applied")?,
            )
        } else {
            let (_, entry) = self
                .history
                .iter()
                .find(|(k, _)| args["undo"] == *k)
                .context("unknown or expired undo token")?;
            (&entry.source, &entry.expected)
        };
        ensure!(
            args["revision"] == expected.resolved,
            "revision conflict, reload the saved document"
        );
        let old = check_current(p, &next.id, expected)?;
        next.resolve(p)?;
        // Project::save performs the final raw-byte comparison and atomic replacement.
        p.save(&next.id, &next.bytes, Some(&old.bytes))?;
        let mut out = json!({"id":next.id,"revision":next.stamp.resolved,"built":false});
        if applying {
            let expected = next.stamp.clone();
            let token = self.token("undo", &old);
            out["undo"] = json!(token);
            self.history.push_back((
                token,
                Undo {
                    source: old,
                    expected,
                },
            ));
            if self.history.len() > 8 {
                self.history.pop_front();
            }
        } else {
            self.history.retain(|(k, _)| args["undo"] != *k);
        }
        Ok(out)
    }
}

fn check_current(p: &Project, id: &str, expected: &Stamp) -> Result<Source> {
    let current = Source::saved(p, id)?;
    ensure!(
        current.stamp == *expected,
        "revision conflict, source, dependencies or budget changed; repeat cadence_compare"
    );
    Ok(current)
}
