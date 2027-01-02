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
