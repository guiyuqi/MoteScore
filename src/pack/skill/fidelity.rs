//! Leave visual notes alive until every event (including same-tick children)
//! has run. An ensemble can call each pass across all its members.
use super::*;
use crate::skill::fidelity::{Quality, chunk, ordered, passes};
pub(super) fn queue(plan: &Plan, ns: &str, i: usize) -> String {
    let k = &plan.doc.tracks[i];
    let b = format!("{ns}.b");
    let mut s = format!(
        "scoreboard players operation @s {ns}.age = @s {ns}.t\nscoreboard players set @s {ns}.wait 0\n"
    );
    let n = k.style_count();
    if n > 1 {
        s += &format!(
            "scoreboard players operation @s {ns}.count = @s {ns}.seed
scoreboard players remove @s {ns}.count {}
scoreboard players set #cycle {b} {n}
scoreboard players operation @s {ns}.count %= #cycle {b}\n",
            plan.doc.seed
        );
    }
    if let Some(slot) = k.paint_slot {
        s += &format!(
            "execute if score @s {ns}.seed matches {} run ",
            plan.doc.seed + slot - 1
        );
    }
    s + &format!("tag @s add {ns}.ready\n")
}

pub(super) fn stages(
    plan: &Plan,
    files: &mut Files,
    ns: &str,
    q: Quality,
    start: &str,
) -> Result<String> {
    let b = format!("{ns}.b");
    let reset = files
        .get_mut(&format!("data/{ns}/function/reset.mcfunction"))
        .unwrap();
    for k in ["protected", "short", "trim"] {
        writeln!(reset, "scoreboard players set #{k} {b} 0")?;
    }
    function(files, ns, "quality/start", start);
    let mut root = format!(
        "execute if score #lock {b} matches 1 run return 0
execute unless entity @e[tag={ns}.actor] run return 0
scoreboard players set #free {b} {}
scoreboard players set #quota {b} {}
function {ns}:quality/start\n",
        plan.doc.budget, q.requests
    );
    for level in 0..passes(q) {
        let mut pass = String::new();
        for i in ordered(&plan.doc) {
            let key = format!("quality/{level}/{i}");
            let k = &plan.doc.tracks[i];
            let mut choose = String::new();
            let n = k.style_count().max(1);
            for (age, p) in plan.visuals[&i].iter().enumerate() {
                let ids = &plan.grades[&i][age][level];
                if ids.is_empty() {
                    continue;
                }
                for slot in 0..n {
                    let p = k.styled(slot, p);
                    let mut body = String::new();
                    for batch in ids.chunks(chunk(level, q)) {
                        let count = batch.len();
                        let ask: u32 = batch.iter().map(|&j| p[j].dust.count.max(1)).sum();
                        let mut denied = format!("scoreboard players set @s {ns}.wait 1\n");
                        if level == 0 {
                            writeln!(
                                denied,
                                "scoreboard players add #short {b} 1\nscoreboard players add #dropped {b} {count}"
                            )?;
                        } else {
                            writeln!(denied, "scoreboard players add #trim {b} 1")?;
                        }
                        let fail = format!("quality/skip/{level}_{count}");
                        function(files, ns, &fail, &denied);
                        writeln!(body,"execute unless score #free {b} matches {count}.. run return run function {ns}:{fail}
execute unless score #quota {b} matches {ask}.. run return run function {ns}:{fail}
scoreboard players remove #free {b} {count}
scoreboard players remove #quota {b} {ask}
scoreboard players add #used {b} {count}
scoreboard players add #ask {b} {ask}")?;
                        if level == 0 {
                            writeln!(body, "scoreboard players add #protected {b} 1")?;
                        }
                        for &j in batch {
                            if matches!(k.action, Action::Warning(_)) {
                                let id = guide_key(i, &p[j]);
                                function(files, ns, &id, &particle(&p[j]).replace(" ~", " ^"));
                                writeln!(body, "function {ns}:{id}")?;
                            } else {
                                body += &particle(&p[j]);
                            }
                        }
                    }
                    let id = format!("skill/paint/{}", &hash(body.as_bytes())[..20]);
                    function(files, ns, &id, &body);
                    let gate = if n > 1 {
                        format!(" if score @s {ns}.count matches {slot}")
                    } else {
                        String::new()
                    };
                    writeln!(
                        choose,
                        "execute if score @s {ns}.age matches {age}{gate} run return run function {ns}:{id}"
                    )?;
                }
            }
            if !choose.is_empty() {
                function(files, ns, &key, &choose);
                writeln!(
                    pass,
                    "execute as @e[tag={ns}.note{i},tag={ns}.ready,scores={{{ns}.wait=0}}] at @s run function {ns}:{key}"
                )?;
            }
        }
        if pass.is_empty() {
            pass.push_str("return 0\n");
        }
        function(files, ns, &format!("quality/pass/{level}"), &pass);
        writeln!(root, "function {ns}:quality/pass/{level}")?;
    }
    writeln!(root, "function {ns}:quality/end")?;
    Ok(root)
}
