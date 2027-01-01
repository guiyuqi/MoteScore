//! Bind capture to the exact pair of revisions and their own contact times.
use super::*;
use mcfx::{effect::Effect, quality::Band};
pub(super) fn schema() -> V {
    json!({"type":"object","additionalProperties":false,"properties":{
        "event":{"type":"string"},"occurrence":{"type":"integer","minimum":1},
        "offsets":{"type":"array","minItems":1,"maxItems":12,"items":{"type":"integer"}},
        "primary":{"type":"string","enum":["front","side","detail","top"]},
        "tolerance":{"type":"number","minimum":0,"maximum":0.1}}})
}
pub(super) fn sequence_schema() -> V {
    json!({"type":"object","additionalProperties":false,"required":["event"],"properties":{
        "event":{"type":"string","minLength":1},
        "occurrences":{"type":"array","uniqueItems":true,"maxItems":12,"items":{"type":"integer","minimum":1},
          "description":"Two to twelve increasing occurrence numbers. Omit to include every active contact."},
        "offsets":{"type":"array","minItems":1,"maxItems":12,"items":{"type":"integer"},
            "description":"Distinct increasing offsets. For Observer, at most 12 ticks across all contacts and both versions."},
        "primary":{"type":"string","enum":["front","side","detail","top"]},
        "tolerance":{"type":"number","minimum":0,"maximum":0.1},
        "preset":{"type":"string","enum":["balanced","fade","rise","middle","final","custom"]},
        "weights":{"type":"array","maxItems":12,"items":{"type":"number","minimum":0.1,"maximum":1}},
        "joint":{"type":"boolean","default":false}
    }})
}

enum Focus {
    Single(visibility::Request),
    Sequence(rhythm::Request),
}
impl Focus {
    fn parse(args: &V) -> Result<Self> {
        if let Some(sequence) = args.get("sequence") {
            ensure!(
                args.get("focus").is_none() && args.get("variant").is_none(),
                "sequence cannot be combined with focus or variant"
            );
            let req: rhythm::Request = serde_json::from_value(sequence.clone())?;
            ensure!(!req.event.is_empty(), "sequence requires an event");
            Ok(Self::Sequence(req))
        } else {
            Ok(Self::Single(serde_json::from_value(
                args.get("focus").cloned().unwrap_or(json!({})),
            )?))
        }
    }

    fn windows(&self, fx: &Effect) -> Result<Vec<visibility::Windows>> {
        match self {
            Self::Single(req) => Ok(vec![visibility::windows_for_effect(fx, req)?]),
            Self::Sequence(req) => req.collect(fx),
        }
    }
}

pub(super) fn optimize(before: &V, args: &V) -> Result<(V, Option<V>)> {
    if let Some(opts) = args.get("modulation") {
        ensure!(
            ["focus", "sequence", "parameter", "variant", "risk"]
                .iter()
                .all(|k| args.get(k).is_none()),
            "modulation optimization is independent"
        );
        return modulation::optimize(before, opts);
    }
    if let Some(opts) = args.get("risk") {
        ensure!(
            ["focus", "sequence", "parameter", "variant", "modulation"]
                .iter()
                .all(|k| args.get(k).is_none()),
            "risk optimization is independent of sequence and focus"
        );
        let result = visibility::risk::optimize(before, &serde_json::from_value(opts.clone())?)?;
        return Ok((
            json!({"risk":&result}),
            result.eligible.then_some(result.document),
        ));
    }
    let (mut comparison, doc) = match Focus::parse(args)? {
        Focus::Sequence(query) if args.get("parameter").is_some() => {
            return parameter::optimize(before, args, &query);
        }
        Focus::Sequence(query) => {
            let report = rhythm::optimize(before, &query)?;
            let mut cmp = serde_json::to_value(&report)?;
            cmp["chosen"] = json!(report.selected);
            (
                cmp,
                (report.selected != "original").then_some(report.document),
            )
        }
        Focus::Single(query) => {
            ensure!(
                args.get("parameter").is_none(),
                "parameter search requires sequence"
            );
            let report = visibility::optimize(before, &query)?;
            let chosen = args["variant"].as_str().unwrap_or(&report.selected);
            let mut cmp = serde_json::to_value(&report)?;
            cmp["chosen"] = json!(chosen);
            let doc = if chosen == "original" {
                None
            } else if chosen == report.selected {
                Some(report.document)
            } else {
                Some(visibility::variant(before, &query, chosen)?)
            };
            (cmp, doc)
        }
    };
    if let Some(seq) = args.get("sequence") {
        comparison["sequence"] = seq.clone();
    }
    Ok((comparison, doc))
}

impl Trials {
    pub(super) fn event_plan(
        &self,
        p: &Project,
        args: &V,
        after: &Source,
        origin: Option<&Stamp>,
    ) -> Result<V> {
        let query = Focus::parse(args)?;
        let sequence = matches!(query, Focus::Sequence(_));
        let before = check_current(
            p,
            &after.id,
            origin.context("save the document before a live trial")?,
        )?;
        if let Some(token) = args.get("proposal") {
            let trial = self.get(token)?;
            ensure!(
                token.as_str().is_some_and(|s| s.starts_with("ride-"))
                    && trial.previewed
                    && trial.eligible,
                "preview a ride proposal within budget first"
            );
        }
        let renderer = args["renderer"].as_str().unwrap_or("vanilla");
        ensure!(
            matches!(renderer, "vanilla" | "complementary"),
            "unknown renderer"
        );
        let all = ["front", "side", "detail", "top"];
        let views: Vec<String> =
            serde_json::from_value(args.get("views").cloned().unwrap_or(json!(all)))?;
        ensure!(
            !views.is_empty()
                && views.len() <= 4
                && views.iter().all(|s| all.contains(&s.as_str()))
                && views.iter().collect::<BTreeSet<_>>().len() == views.len(),
            "choose distinct views"
        );
        let texts = [
            String::from_utf8(before.resolve(p)?)?,
            String::from_utf8(after.resolve(p)?)?,
        ];
        let mut windows = Vec::new();
        let mut packets = Vec::new();
        let mut ordinals = Vec::new();
        let mut ticks = BTreeSet::new();
        let mut duration = 0;
        let mut targets = BTreeSet::new();
        ensure!(
            before.policy == after.policy && !before.policy.active(),
            "event retests use report-only quality"
        );
        // A calibration (A/A/A) still takes three independent exposures.
        // Reuse the compiled owner map when both inputs are byte-identical.
        let calibration = texts[0] == texts[1];
        for text in texts.iter().take(if calibration { 1 } else { 2 }) {
            let doc: V = serde_json::from_str(text)?;
            let mut fx = Effect::parse(text.as_bytes())?;
            let n = u32::try_from(
                doc["timeline"]["duration_ticks"]
                    .as_u64()
                    .context("duration")?,
            )?;
            ensure!(
                doc["timeline"]["loop"] != true
                    && (2..=600).contains(&n)
                    && (duration == 0 || duration == n)
                    && doc["minecraft_version"] == "1.21.8",
                "use matching non-looping works, 2–600 ticks"
            );
            duration = n;
            fx.set_output(&before.policy, Band::Near)?;
            let mut group = query.windows(&fx)?;
            ensure!(
                (1..=12).contains(&group.len()),
                "choose up to 12 active contacts"
            );
            for win in &mut group {
                // The Observer starts at tick one. Keep tick zero available to
                // offline projections, but omit it in the capture schedule.
                if win.ticks.first() == Some(&0) {
                    win.ticks.remove(0);
                    win.omitted.push(win.offsets.remove(0));
                    win.omitted.sort_unstable();
                }
                ensure!(
                    !win.ticks.is_empty(),
                    "Observer cannot capture tick zero alone"
                );
                ticks.extend(win.ticks.iter().copied());
                targets.insert(win.target.clone());
            }
            ensure!(
                ticks.len() <= 12,
                "choose fewer contact occurrences or offsets for at most 12 distinct sample ticks"
            );
            let mut target = vec![Vec::with_capacity(n as usize); group.len()];
            let mut row = vec![];
            for t in 0..duration {
                let frame = fx.frame(t)?;
                ensure!(frame.len()<=512 && frame.iter().all(|s|s.dust.kind==mcfx::particle::Kind::Dust && s.dust.count==1),"event retests support up to 512 individual dust particles per tick");
                for (win, indices) in group.iter().zip(&mut target) {
                    indices.push(
                        frame
                            .iter()
                            .enumerate()
                            .filter(|(_, s)| {
                                s.emitter == win.target
                                    && fx.ride_plan.owns(&win.event, win.occurrence, t, s.index)
                            })
                            .map(|(i, _)| i as u32)
                            .collect::<Vec<_>>(),
                    );
                }
                row.push(frame.len());
            }
            ensure!(
                row.iter().sum::<usize>() <= 100000,
                "capture exceeds 100000 sites"
            );
            ordinals.push(target);
            windows.push(group);
            packets.push(row);
        }
        if calibration {
            windows.push(windows[0].clone());
            ordinals.push(ordinals[0].clone());
            packets.push(packets[0].clone());
        }
        ensure!(
            windows[0].len() == windows[1].len()
                && windows[0].iter().zip(&windows[1]).all(|(a, b)| {
                    a.event == b.event && a.key == b.key && a.occurrence == b.occurrence
                })
                && targets.len() == 1,
            "use the same event, contact key and target"
        );
        for (a, b) in windows[0].iter().zip(&windows[1]) {
            ensure!(
                a.offsets
                    .iter()
                    .any(|i| (!sequence || *i >= 0) && b.offsets.contains(i)),
                "no common relative phase between the two contacts"
            );
        }
        // Keep v1 receipts byte-compatible. v2 records independent command
        // owners even when two rings share a tick (and the same layer).
        let (format, windows, ordinals) = if sequence {
            ("mcfx-event-plan-v2", json!(windows), json!(ordinals))
        } else {
            (
                "mcfx-event-plan-v1",
                json!([windows[0][0], windows[1][0]]),
                json!([ordinals[0][0], ordinals[1][0]]),
            )
        };
        let mut plan = json!({"format":format,"evidence":"event_retest_plan","id":after.id,
            "compiler":env!("CARGO_PKG_VERSION"),"revision":before.stamp.resolved,"policy":before.policy,
            "renderer":renderer,"views":views,"passes":3*views.len(),"ticks":ticks,"windows":windows,"duration":duration,
            "aim":3.15,"lighting":"studio","deployment":"reload","tail":80,"order":["A","B","A"],
            "emitters":targets,"packets":packets,"target_ordinals":ordinals,"scope":"local","recommended":null,
            "input_sha256":texts.iter().map(|s| revision(s.as_bytes())).collect::<Vec<_>>()});
        plan["plan_sha256"] = json!(revision(&serde_json::to_vec(&plan)?));
        if args["include_inputs"] == true {
            plan["texts"] = json!(texts);
        }
        Ok(plan)
    }
}
