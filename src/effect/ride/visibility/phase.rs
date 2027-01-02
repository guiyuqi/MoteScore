//! Compare two contact clocks independently from the two compositions.
//! Plans are explicitly unmeasured. Ledgers are matched to the precise input
//! revision and never grant permission to change the source.
use super::*;
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Alignment {
    reference: u32,
    event: String,
    #[serde(default = "first")]
    occurrence: u32,
    #[serde(default = "offsets")]
    offsets: Vec<i32>,
}
fn first() -> u32 {
    1
}
fn offsets() -> Vec<i32> {
    vec![0, 3, 9]
}
pub fn plan(fx: &Effect, options: &Value) -> Result<Value> {
    let q: Alignment = serde_json::from_value(options.clone())?;
    ensure!(
        q.reference > 1 && q.reference < fx.duration && !q.event.is_empty(),
        "请选择有效参考触点，第 1 刻留作空场"
    );
    let target = windows_for_effect(
        fx,
        &Request {
            event: q.event,
            occurrence: q.occurrence,
            offsets: q.offsets.clone(),
            ..Default::default()
        },
    )?;
    ensure!(target.contact > 1, "第 1 刻留作空场");
    let mut ticks = BTreeSet::from([1]);
    let mut same = BTreeSet::new();
    let mut pairs = Vec::new();
    let mut omitted = Vec::new();
    for dt in q.offsets {
        let a = q.reference.checked_add_signed(dt);
        let b = target.contact.checked_add_signed(dt);
        let valid = |t: &u32| *t > 1 && *t < fx.duration;
        if let (Some(a), Some(b)) = (a.filter(valid), b.filter(valid)) {
            ticks.extend([a, b]);
            same.insert(b);
            pairs.push(json!({"offset":dt,"reference":a,"candidate":b}));
        } else {
            omitted.push(dt);
        }
    }
    ensure!(!pairs.is_empty(), "没有完整的同阶段观察窗口");
    if ticks.contains(&q.reference) {
        same.insert(q.reference);
    }
    Ok(
        json!({"evidence":"unmeasured","views":CAMERAS,"renderers":["vanilla","complementary"],
      "event":target.event,"occurrence":target.occurrence,"reference":q.reference,"contact":target.contact,
      "clock":same.into_iter().map(|t|json!({"reference":t,"candidate":t})).collect::<Vec<_>>(),
      "phase":pairs,"omitted":omitted,"ticks":ticks}),
    )
}
pub fn review(fx: &Effect, revision: &str, ledger: &Value) -> Result<Value> {
    if ledger["format"] == "mcfx-isolation-review-v1" {
        ensure!(
            fx.finish_input.as_deref() == Some(revision),
            "轮廓测量与编译修订不符"
        );
        return isolation(fx, revision, ledger);
    }
    ensure!(
        ledger["format"] == "mcfx-phase-v1"
            && ledger["minecraft"] == fx.version
            && ledger["inputs"][&fx.id]["source"] == revision
            && revision.len() == 64,
        "记录与当前作品或源文件修订不符"
    );
    let stems = ledger["repair"]["sourceSha256"] == revision;
    let mut flagged = vec![];
    if stems {
        for mode in ["vanilla", "shader"] {
            let s = &ledger["summary"]["stems"][mode];
            ensure!(
                s["gapRate"]
                    .as_f64()
                    .is_some_and(|v| (0.0..=1.).contains(&v))
                    && s["longestPx"].as_f64().is_some_and(|v| v >= 0.),
                "缺少有效轮廓测量"
            );
            let worst = &s["worst"];
            ensure!(
                worst["tick"]
                    .as_u64()
                    .is_some_and(|x| x < u64::from(fx.duration)),
                "最差断口越界"
            );
            flagged.push(json!({"tick":worst["tick"],"view":worst["view"],"mode":mode,"reason":"gap","layer":worst["layer"]}));
        }
    } else {
        let order = ledger["retest"]["order"]
            .as_array()
            .context("缺少对照顺序")?;
        ensure!(
            order.len() == 3 && order.iter().any(|v| v == &fx.id),
            "作品不属于当前对照"
        );
        ensure!(
            order
                .iter()
                .filter_map(|v| v.as_str())
                .collect::<BTreeSet<_>>()
                .len()
                == 3,
            "对照作品缺失或重复"
        );
        let field = if order[2] == fx.id {
            "candidate"
        } else {
            "reference"
        };
        for kind in ["clock", "phase"] {
            let rows = ledger["rows"][kind].as_array().context("缺少相位窗口")?;
            ensure!(
                !rows.is_empty()
                    && rows.len() <= 256
                    && ledger["summary"][kind]["windows"] == rows.len(),
                "窗口数不匹配"
            );
            let pairs = ledger["retest"][kind].as_array().context("缺少复测计划")?;
            ensure!(
                pairs.len() * CAMERAS.len() == rows.len(),
                "复测计划与窗口数不匹配"
            );
            let mut seen = BTreeSet::new();
            let mut missed = 0usize;
            let mut opposed = 0usize;
            let mut limited = 0usize;
            for row in rows {
                let view = row["view"]
                    .as_str()
                    .filter(|s| CAMERAS.contains(s))
                    .context("无效机位")?;
                let tick = row[field]
                    .as_u64()
                    .filter(|t| *t < u64::from(fx.duration))
                    .context("实拍时间越界")?;
                ensure!(seen.insert((view, tick)), "实拍窗口重复");
                ensure!(
                    pairs.iter().any(|p| p["reference"] == row["reference"]
                        && p["candidate"] == row["candidate"]),
                    "观察时刻不属于本次复测计划"
                );
                ensure!(
                    matches!(
                        row["confidence"].as_str(),
                        Some("missing" | "limited" | "outside")
                    ),
                    "未识别的测量置信级别"
                );
                let missing = row["confidence"] == "missing";
                let conflict = !row["conflicts"]
                    .as_array()
                    .context("缺少分歧记录")?
                    .is_empty();
                missed += usize::from(missing);
                opposed += usize::from(conflict);
                limited += usize::from(row["confidence"] == "limited");
                if missing || conflict {
                    flagged.push(json!({"tick":tick,"view":view,"mode":kind,"reason":if missing{"missing"}else{"opposed"}}))
                }
            }
            let totals = &ledger["summary"][kind];
            ensure!(
                totals["measured"] == rows.len() - missed
                    && totals["missing"] == missed
                    && totals["opposed"] == opposed
                    && totals["limited"] == limited,
                "阶段汇总与窗口记录不符"
            );
        }
    }
    Ok(
        json!({"evidence":"supplied_ledger","revision":revision,"type":if stems{"contour"}else{"event"},
        "summary":ledger["summary"],"targeted":ledger["targeted"],"attention":flagged,
        "retest":if stems{Value::Null}else{ledger["retest"].clone()},
        "proposal":if stems{ledger["repair"]["proposal"].clone()}else{Value::Null},
        "local":if stems && ledger["local"]["sourceSha256"]==revision {ledger["local"]["proposal"].clone()}else{Value::Null}}),
    )
}

/// Studio compiles an opened file verbatim, then compiles compact JSON while
/// editing. Reconcile those two byte representations only for this snapshot.
pub fn review_snapshot(
    fx: &Effect,
    saved: &[u8],
    snapshot: &[u8],
    ledger: &Value,
) -> Result<Value> {
    let revision = crate::pack::hash(saved);
    if ledger["format"] == "mcfx-isolation-review-v1" {
        let input = fx.finish_input.as_deref().context("当前作品缺少笔触")?;
        if ledger["inputs"][&fx.id]["source"] == input {
            return review(fx, input, ledger);
        }
        ensure!(
            crate::pack::hash(snapshot) == input
                && serde_json::to_vec(&serde_json::from_slice::<Value>(saved)?)? == snapshot,
            "作品已变化，请重新核对"
        );
        return isolation(fx, &revision, ledger);
    }
    review(fx, &revision, ledger)
}

// The bundled Observer study has an independently published digest. Other
// projects may bring their own receipts; consistency does not attest pixels.
const PUFF_REVISIONS: [&str; 3] = [
    "f986639a38670c29d006775e280169cabdc43d4157357cd9e5ec2a9c0109745c",
    "4ceb1a1dee81717ebb87985c8080acbee059081a99a71c8c184226b2e6ce5bcf",
    "1922dc478089150c68c07fb22294143b400e12c6f5380b93794e2a066db86210",
];
fn digest(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

// JSON transports may spell 0.0 as 0. Map keys are sorted by serde_json.
fn normalize(v: &mut Value) {
    match v {
        Value::Object(map) => map.values_mut().for_each(normalize),
        Value::Array(rows) => rows.iter_mut().for_each(normalize),
        Value::Number(n) if n.is_f64() => {
            if let Some(x) = n.as_f64().filter(|x| x.fract() == 0.) {
                *v = json!(x as i64);
            }
        }
        _ => {}
    }
}

struct Reading {
    missing: u64,
    rate: f64,
    px: f64,
    tick: u32,
}
struct Study {
    phases: Vec<u32>,
    intervals: u64,
}
impl Study {
    fn measure(&self, q: &Value, shift: u32, cameras: usize) -> Result<Reading> {
        let samples = self.phases.len() * cameras;
        let sites = samples as u64 * self.intervals;
        let missing = q["missing"].as_u64().context("缺少缺口数")?;
        let rate = q["gapRate"].as_f64().context("缺少缺口率")?;
        let px = q["longestPx"].as_f64().context("缺少断口长度")?;
        let w = &q["worst"];
        let tick: u32 = serde_json::from_value(w["tick"].clone()).context("缺少最差刻")?;
        let gap = w["missing"].as_u64().context("缺少最差刻缺口数")?;
        ensure!(
            q["samples"] == samples
                && q["sites"] == sites
                && missing <= sites
                && (0.0..=1.).contains(&rate)
                && (rate - missing as f64 / sites as f64).abs() <= 0.000000501
                && (0.0..=1_000_000.).contains(&px)
                && w["longestPx"].as_f64() == Some(px)
                && gap <= missing.min(self.intervals)
                && w["sites"] == self.intervals
                && tick
                    .checked_sub(shift)
                    .is_some_and(|t| self.phases.contains(&t)),
            "同阶段测量与拍摄计划或采样数量不符"
        );
        if gap > 0 {
            let [a, b]: [u64; 2] = serde_json::from_value(w["arc"].clone())?;
            ensure!(a < b && b <= self.intervals && b - a <= gap, "断口范围无效");
        } else {
            ensure!(px == 0. && missing == 0, "最差刻缺口与轮廓不符");
        }
        Ok(Reading {
            missing,
            rate,
            px,
            tick,
        })
    }
    fn pair(&self, q: &Value, shift: u32, cameras: usize) -> Result<[Reading; 2]> {
        let a = self.measure(&q["reference"], 0, cameras)?;
        let b = self.measure(&q["candidate"], shift, cameras)?;
        for (k, diff) in [("gapRate", b.rate - a.rate), ("longestPx", b.px - a.px)] {
            ensure!(
                q["delta"][k]
                    .as_f64()
                    .is_some_and(|v| (diff - v).abs() < 1e-8),
                "同阶段差值有误"
            );
        }
        Ok([a, b])
    }
}

fn isolation(fx: &Effect, revision: &str, ledger: &Value) -> Result<Value> {
    let inputs = ledger["inputs"].as_object().context("缺少对照作品")?;
    let decisions = ledger["decisions"].as_object().context("缺少候选作品")?;
    ensure!(
        ledger["minecraft"] == fx.version
            && ledger["inputs"][&fx.id]["source"] == revision
            && (2..=8).contains(&inputs.len())
            && decisions.len() + 1 == inputs.len()
            && decisions.keys().all(|k| inputs.contains_key(k))
            && inputs.iter().all(|(id, src)| crate::effect::valid_id(id)
                && digest(&src["source"])
                && digest(&src["pack"])),
        "同阶段记录与当前作品、修订或对照组不符"
    );
    let bundled = PUFF_REVISIONS.contains(&revision);
    if bundled {
        let mut normalized = ledger.clone();
        normalize(&mut normalized);
        ensure!(
            crate::pack::hash(&serde_json::to_vec(&normalized)?)
                == "75757d9ae220af413abd031d08d26b37b00fcf6befa06d4ab5e62b64d7368b69",
            "蒲风定向复测记录与封存内容不符"
        );
    }
    let reference = inputs
        .keys()
        .find(|k| !decisions.contains_key(*k))
        .context("缺少原作")?;
    let original = reference == &fx.id;
    let plan = &ledger["plan"];
    let study = Study {
        phases: serde_json::from_value(plan["phase"].clone())?,
        intervals: ledger["intervals"]
            .as_u64()
            .filter(|n| (1..=65536).contains(n))
            .context("采样间隔无效")?,
    };
    let starts: std::collections::BTreeMap<String, Vec<u32>> =
        serde_json::from_value(plan["start"].clone())?;
    let clock: Vec<u32> = serde_json::from_value(plan["clock"].clone())?;
    let ticks: Vec<u32> = serde_json::from_value(plan["ticks"].clone())?;
    let ordered = |v: &[u32]| {
        v.len() <= 32
            && v.windows(2).all(|w| w[0] < w[1])
            && v.iter().all(|t| *t > 1 && *t < fx.duration)
    };
    ensure!(
        starts.keys().eq(inputs.keys())
            && !study.phases.is_empty()
            && ordered(&study.phases)
            && ordered(&clock)
            && ticks.len() <= 32,
        "阶段偏移或时刻表不完整"
    );
    let members = starts[reference].len();
    ensure!(
        (1..=8).contains(&members) && starts[reference].iter().all(|n| *n == 0),
        "原作应从零刻起演"
    );
    let mut planned = BTreeSet::from([1]);
    planned.extend(clock);
    for shifts in starts.values() {
        ensure!(
            shifts.len() == members && shifts.iter().all(|n| *n < fx.duration),
            "成员偏移表无效"
        );
        for &shift in shifts {
            planned.extend(study.phases.iter().map(|t| t + shift));
        }
    }
    let runs = inputs.len() * CAMERAS.len();
    ensure!(
        planned.iter().copied().eq(ticks.iter().copied())
            && ticks.iter().all(|t| *t < fx.duration)
            && plan["images"] == ticks.len() * runs * 2,
        "采集时刻或画面数量不符"
    );
    let mut summary = json!({});
    let mut flagged = vec![];
    let mut layers = BTreeSet::new();
    for mode in ["vanilla", "shader"] {
        let m = &ledger["modes"][mode];
        let receipt = &m["receipt"];
        let count = decisions.len() * members;
        ensure!(
            receipt["frames"] == ticks.len() * runs
                && receipt["runs"] == runs
                && receipt["missing"] == json!([])
                && digest(&receipt["sha256"])
                && digest(&receipt["imageDigest"])
                && m["phase"].as_object().is_some_and(|x| x.len() == count)
                && m["views"]
                    .as_object()
                    .is_some_and(|x| x.len() == count * CAMERAS.len()),
            "{mode} 缺少完整机位或回执"
        );
        let mut references = std::collections::BTreeMap::new();
        for (candidate, decision) in decisions {
            let mut shifts = vec![];
            let mut losses = json!({});
            let chosen = candidate == &fx.id || original && summary[mode].is_null();
            let field = if original { "reference" } else { "candidate" };
            let mut rows = json!({});
            for (key, row) in m["phase"].as_object().context("缺少分层记录")? {
                let (name, id) = key.split_once('/').context("同阶段图层名无效")?;
                if name != candidate {
                    continue;
                }
                let layer = fx
                    .emitters
                    .iter()
                    .find(|e| e.id == id && e.geometry.stroke.is_some())
                    .context("作品不含被测笔触")?;
                let shift: u32 = serde_json::from_value(row["shift"].clone())?;
                shifts.push(shift);
                let local = if original { 0 } else { shift };
                if chosen {
                    let time = layer.clock.as_ref().map(|c| c.timing).unwrap_or_default();
                    ensure!(
                        time == (crate::effect::component::Timing {
                            start: local,
                            ..Default::default()
                        }),
                        "作品的局部时钟与记录不符"
                    );
                }
                layers.insert(id);
                let pair = study.pair(row, shift, CAMERAS.len())?;
                let mut sums = [0_u64; 2];
                let mut peaks = [0_f64; 2];
                let mut worst = [false; 2];
                for view in CAMERAS {
                    let path = format!("{key}/{view}");
                    let data = &m["views"][&path];
                    let read = study.pair(data, shift, 1)?;
                    let mut issues = vec![];
                    if read[1].rate > read[0].rate {
                        issues.push("gapRate");
                    }
                    if read[1].px > read[0].px {
                        issues.push("longestPx");
                    }
                    ensure!(data["loss"] == json!(issues), "局部退步标记不符");
                    if !issues.is_empty() {
                        losses[&path] = json!(issues);
                    }
                    if let Some(old) = references.insert((id, view), &data["reference"]) {
                        ensure!(old == &data["reference"], "各对照的原作测量不一致");
                    }
                    for (i, k) in ["reference", "candidate"].into_iter().enumerate() {
                        sums[i] += read[i].missing;
                        peaks[i] = peaks[i].max(read[i].px);
                        let w = &row[k]["worst"];
                        if w["view"] == view {
                            worst[i] = w["tick"] == read[i].tick
                                && w["longestPx"].as_f64() == Some(read[i].px)
                                && w["arc"] == data[k]["worst"]["arc"]
                                && w["missing"] == data[k]["worst"]["missing"];
                        }
                    }
                    let observed = &read[usize::from(!original)];
                    if chosen && observed.px > 0. {
                        if original {
                            issues.clear();
                        }
                        flagged.push(json!({"mode":mode,"layer":id,"view":view,"tick":observed.tick,
                            "phase":observed.tick-local,"gapRate":observed.rate,"longestPx":observed.px,
                            "reason":if issues.is_empty(){"gap"}else{"loss"},"loss":issues}));
                    }
                }
                for i in 0..2 {
                    ensure!(
                        sums[i] == pair[i].missing && peaks[i] == pair[i].px && worst[i],
                        "逐机位结果与分层汇总不符"
                    );
                }
                if chosen {
                    let sample = &pair[usize::from(!original)];
                    rows[id] = json!({"shift":local,"gapRate":sample.rate,"longestPx":sample.px,
                        "tick":sample.tick,"view":row[field]["worst"]["view"]});
                }
            }
            let mut expected = starts[candidate].clone();
            expected.sort_unstable();
            shifts.sort_unstable();
            ensure!(
                shifts == expected && losses == decision["losses"][mode],
                "成员偏移或退步汇总不符"
            );
            if chosen {
                summary[mode] = rows;
            }
        }
    }
    ensure!(layers.len() == members, "双环境的图层名单不一致");
    flagged.sort_by(|a, b| {
        (b["reason"] == "loss")
            .cmp(&(a["reason"] == "loss"))
            .then_with(|| {
                b["longestPx"]
                    .as_f64()
                    .unwrap_or_default()
                    .total_cmp(&a["longestPx"].as_f64().unwrap_or_default())
            })
    });
    Ok(
        json!({"type":"isolation","evidence":"supplied_ledger","bundled":bundled,
        "revision":revision,"reference":reference,"summary":summary,"attention":flagged,
        "phases":study.phases,"proposal":null}),
    )
}
