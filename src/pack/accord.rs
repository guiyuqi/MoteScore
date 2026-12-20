//! A clock owns a collection of isolated skill runtimes. Fixed rehearsals
//! specialize only the visual passes. Contacts, game decisions and lifetimes
//! still execute in the member functions.
use super::*;
use crate::accord::{Lane, Plan, Policy, Run};
use crate::skill::fidelity::passes;
use ensemble::phase;

fn sub(h: &str, i: usize) -> String {
    format!("{h}{i:x}")
}
fn begin(
    files: &mut Files,
    h: &str,
    i: usize,
    l: &Lane,
    trigger: Option<(String, usize)>,
) -> Result<String> {
    let s = sub(h, i);
    let b = format!("{h}.b");
    let [x, y, z] = l.cue.offset.map(num);
    let mut body = format!("scoreboard players operation #begin {s}.b = #clock {b}\n");
    let gate = if let Some((parent, tr)) = trigger {
        let link = l.cue.after.as_ref().unwrap();
        let path = format!(
            "data/{parent}/function/skill/notify/{tr}/{}.mcfunction",
            link.signal.key()
        );
        let event = files.get_mut(&path).context("联动事件入口不存在")?;
        let tag = format!("{h}.wait{i}");
        writeln!(
            event,
            "execute if score #due{i} {b} matches -1 positioned ~{x} ~{y} ~{} summon minecraft:marker run function {h}:arm/{i}",
            num(l.cue.offset[2] + 6.)
        )?;
        function(
            files,
            h,
            &format!("arm/{i}"),
            &format!(
                "tag @s add {tag}\ntag @s add {h}.pending\nscoreboard players operation #due{i} {b} = #clock {b}\nscoreboard players add #due{i} {b} {}\n",
                l.cue.start
            ),
        );
        writeln!(body, "function {s}:spawn\nkill @s")?;
        format!("if score #clock {b} = #due{i} {b} as @e[tag={tag},limit=1] at @s")
    } else {
        writeln!(
            body,
            "execute positioned ~{x} ~{y} ~{z} run function {s}:spawn"
        )?;
        format!("if score #clock {b} matches {}", l.start)
    };
    function(files, h, &format!("begin/{i}"), &body);
    Ok(format!("execute {gate} run function {h}:begin/{i}\n"))
}

// A bounded dispatch tree shares repeated frame bodies, including identical
// rotations of the pass order in different rounds.
fn select(files: &mut Files, h: &str, from: usize, ids: &[String]) -> Result<String> {
    if ids.iter().all(|v| v == &ids[0]) {
        return Ok(ids[0].clone());
    }
    let mut out = String::new();
    let size = ids.len().div_ceil(8);
    for (k, part) in ids.chunks(size).enumerate() {
        let a = from + k * size;
        let child = select(files, h, a, part)?;
        if !child.is_empty() {
            writeln!(
                out,
                "execute if score #clock {h}.b matches {a}..{} run function {h}:{child}",
                a + part.len() - 1
            )?;
        }
    }
    let key = format!("select/{from}_{}", ids.len());
    function(files, h, &key, &out);
    Ok(key)
}

fn visuals(files: &mut Files, h: &str, p: &Plan, run: &Run) -> Result<String> {
    let mut ids = vec![];
    let mut calls = vec![];
    if !p.baked {
        for (i, l) in p.lanes.iter().enumerate() {
            let mut names = vec![];
            for level in 0..passes(l.plan.doc.quality.unwrap()) {
                let mut name = String::new();
                phase(files, h, &sub(h, i), &format!("pass/{level}"), &mut name)?;
                names.push(name);
            }
            calls.push(names);
        }
    }
    for (t, tick) in run.ticks.iter().enumerate() {
        let mut body = String::new();
        if p.baked {
            let mut n = 0;
            for (i, c) in tick.lanes.iter().enumerate() {
                let visible = c.levels.iter().sum::<u32>();
                let fixed = c.commands - visible;
                n += fixed as usize;
                if visible == 0 {
                    continue;
                }
                let l = &p.lanes[i];
                let age = l.age(t as u32).unwrap();
                let ask = c.requests
                    - l.run.playback.rows[age].sites[..fixed as usize]
                        .iter()
                        .map(|a| a.dust.count.max(1))
                        .sum::<u32>();
                let s = sub(h, i);
                writeln!(
                    body,
                    "scoreboard players add #used {s}.b {visible}\nscoreboard players add #ask {s}.b {ask}"
                )?;
                if c.detail_cuts > 0 {
                    writeln!(body, "scoreboard players add #trim {s}.b {}", c.detail_cuts)?;
                }
            }
            for site in &run.playback.rows[t].sites[n..] {
                body += &particle(site);
            }
        } else {
            let order = p.order(t as u32);
            for level in 0..5 {
                for &i in &order {
                    if let Some(name) = calls[i].get(level) {
                        body += name;
                    }
                }
            }
        }
        let mut key = String::new();
        if !body.is_empty() {
            key = format!("draw/{}", &hash(body.as_bytes())[..24]);
            function(files, h, &key, &body);
        }
        ids.push(key);
    }
    select(files, h, 0, &ids)
}
fn trace(files: &mut Files, h: &str, i: usize, len: u32) -> Result<()> {
    // Record what each member actually spent, independently of client
    // packet fences. 2048 * 262145 + 262144 fits in a signed score.
    let s = sub(h, i);
    let b = format!("{h}.b");
    let mut body = format!(
        "scoreboard players operation #pair {b} = #used {s}.b
scoreboard players operation #pair {b} *= #radix {b}
scoreboard players operation #pair {b} += #ask {s}.b
execute store result storage {s}:joint value int 1 run scoreboard players get #pair {b}\n"
    );
    for page in 0..len.div_ceil(96) {
        writeln!(
            body,
            "execute if score #clock {b} matches {}..{} run data modify storage {s}:joint p{page} append from storage {s}:joint value",
            page * 96,
            page * 96 + 95
        )?;
    }
    function(files, h, &format!("trace/{i}"), &body);
    Ok(())
}
impl Plan {
    pub fn compile(&self, h: &str) -> Result<Artifact> {
        namespace(h)?;
        ensure!(h.len() <= 8, "联合包命名空间最多 8 字符");
        let run = self.simulate();
        let mut stats = run.playback.stats.clone();
        if let Some(t) = run.ticks.iter().position(|r| r.missing > 0) {
            anyhow::bail!(
                "第 {t} 刻无法保障轮廓，全程至少需 {} 条 / {} 颗",
                stats["minimum_commands"],
                stats["minimum_requests"]
            );
        }
        let mut files = Files::new();
        let b = format!("{h}.b");
        let mut load = format!(
            "scoreboard objectives add {b} dummy\nscoreboard objectives add {h}.id dummy\nscoreboard objectives add {h}.t dummy\nscoreboard players set #lock {b} 0\nscoreboard players add #next {b} 0\n"
        );
        let mut reset = format!("kill @e[type=minecraft:marker,tag={h}.pending]\n");
        let mut init = format!(
            "tag @s add {h}.instance\nscoreboard players set @s {h}.t 0\nscoreboard players operation @s {h}.id = #next {b}\nscoreboard players set #radix {b} 262145\n"
        );
        for key in ["peak", "maxreq", "work", "peakops", "total", "max", "scans"] {
            writeln!(init, "scoreboard players set #{key} {b} 0")?;
        }
        let mut start = String::new();
        let mut finish = String::new();
        let mut measured = String::new();

        let mut members = vec![];
        let mut limit = 0;
        for (i, l) in self.lanes.iter().enumerate() {
            let s = sub(h, i);
            namespace(&s)?;
            let artifact = l.plan.compile(&s)?;
            let prefix = format!("data/{s}/");
            for (path, body) in artifact.files {
                if !path.starts_with(&prefix)
                    || (self.doc.policy != Policy::Independent
                        && path == format!("{prefix}function/dispatch.mcfunction"))
                {
                    continue;
                }
                if self.baked
                    && (path.starts_with(&format!("{prefix}function/skill/paint/"))
                        || (path.starts_with(&format!("{prefix}function/quality/"))
                            && !path.ends_with("start.mcfunction")
                            && !path.ends_with("end.mcfunction")))
                {
                    continue;
                }

                files.insert(path, body);
            }
            let trigger = if let Some(a) = &l.cue.after {
                let n = self.lanes.iter().position(|v| v.cue.id == a.cue).unwrap();
                let tr = self.lanes[n]
                    .plan
                    .doc
                    .tracks
                    .iter()
                    .position(|v| v.id == a.track)
                    .unwrap();
                Some((sub(h, n), tr))
            } else {
                None
            };
            let tr = &l.plan.doc.training;
            let q = l.plan.doc.quality.unwrap();
            limit += tr.instances;
            members.push(json!({"id":l.cue.id,"score":s,"start":l.start,"end":l.end,"casts":tr.instances*tr.rounds,"decisions":l.run.codes(tr.rounds)}));
            writeln!(load, "function {s}:load")?;
            writeln!(
                reset,
                "kill @e[type=minecraft:marker,tag={s}.owned]\nscoreboard players set #lock {s}.b 0"
            )?;
            writeln!(
                init,
                "scoreboard players set #due{i} {b} -1\nscoreboard players set #begin {s}.b -1\nscoreboard players set #scans {s}.b 0\nscoreboard players set #ops {s}.b 0"
            )?;
            for page in 0..self.duration.div_ceil(96) {
                writeln!(init, "data modify storage {s}:joint p{page} set value []")?;
            }
            start += &begin(&mut files, h, i, l, trigger)?;
            writeln!(
                start,
                "scoreboard players set #active {s}.b 0\nscoreboard players set #used {s}.b 0\nscoreboard players set #ask {s}.b 0"
            )?;
            if self.doc.policy == Policy::Independent {
                writeln!(
                    start,
                    "execute if entity @e[tag={s}.actor] run function {s}:dispatch"
                )?;
            } else if self.baked {
                writeln!(
                    start,
                    "scoreboard players set #free {s}.b {}\nscoreboard players set #quota {s}.b {}\nexecute if entity @e[tag={s}.actor] run function {s}:quality/start",
                    l.plan.doc.budget, q.requests
                )?;
                writeln!(
                    finish,
                    "execute if score #lock {s}.b matches 1 run function {s}:quality/end"
                )?;
            } else {
                writeln!(
                    start,
                    "scoreboard players set #left {s}.b {}\nscoreboard players set #room {s}.b {}",
                    l.plan.doc.budget, q.requests
                )?;
                phase(&mut files, h, &s, "start", &mut start)?;
                writeln!(
                    finish,
                    "execute if score #lock {s}.b matches 1 run function {s}:quality/end"
                )?;
            }
            trace(&mut files, h, i, self.duration)?;
            writeln!(
                measured,
                "scoreboard players operation #used {b} += #used {s}.b
scoreboard players operation #ask {b} += #ask {s}.b
scoreboard players operation #ops {b} += #ops {s}.b
scoreboard players set #ops {s}.b 0
scoreboard players operation #scans {b} += #scans {s}.b
scoreboard players operation #active {b} += #active {s}.b
execute if entity @s[tag=mcfx_review] run function {h}:trace/{i}"
            )?;
        }
        let draw = if self.doc.policy == Policy::Independent {
            String::new()
        } else {
            visuals(&mut files, h, self, &run)?
        };
        if !draw.is_empty() {
            writeln!(start, "function {h}:{draw}")?;
        }
        let duration = self.duration;
        function(&mut files, h, "cleanup", &reset);
        function(&mut files, h, "init", &init);
        function(
            &mut files,
            h,
            "spawn",
            &format!(
                "execute if entity @e[tag={h}.instance] run return fail
function {h}:cleanup
scoreboard players add #next {b} 1
execute summon minecraft:marker run function {h}:init
return run scoreboard players get #next {b}\n"
            ),
        );
        function(
            &mut files,
            h,
            "dispatch",
            &format!(
                "execute if score #lock {b} matches 1 run return 0
execute as @e[type=minecraft:marker,tag={h}.instance,limit=1] at @s run function {h}:tick\n"
            ),
        );
        function(
            &mut files,
            h,
            "tick",
            &format!(
                "scoreboard players set #lock {b} 1
scoreboard players operation #clock {b} = @s {h}.t
scoreboard players set #free {b} {}
scoreboard players set #quota {b} {}
scoreboard players set #used {b} 0
scoreboard players set #ask {b} 0
scoreboard players set #active {b} 0
scoreboard players set #scans {b} 0
{start}{finish}{measured}scoreboard players operation #peak {b} > #used {b}
scoreboard players operation #maxreq {b} > #ask {b}
scoreboard players operation #max {b} > #active {b}
scoreboard players operation #total {b} += #used {b}
scoreboard players operation #peakops {b} > #ops {b}
scoreboard players operation #work {b} += #ops {b}
scoreboard players set #lock {b} 0
scoreboard players add @s {h}.t 1
execute if score @s {h}.t matches {duration}.. run kill @s\n",
                self.doc.commands, self.doc.requests
            ),
        );
        let mut lines = 0;
        for (path, body) in &mut files {
            if !path.ends_with(".mcfunction") {
                continue;
            }
            let n = body.lines().count();
            lines += n;
            if !path.starts_with(&format!("data/{h}/function/")) || path.contains("/trace/") {
                continue;
            }
            let op = if path.ends_with("/tick.mcfunction") {
                "set"
            } else {
                "add"
            };
            body.insert_str(
                body.find('\n').unwrap() + 1,
                &format!("scoreboard players {op} #ops {b} {n}\n"),
            );
        }
        for (tag, name) in [("load", "load"), ("tick", "dispatch")] {
            files.insert(
                format!("data/minecraft/tags/function/{tag}.json"),
                pretty(json!({"values":[format!("{h}:{name}")]})),
            );
        }
        function(&mut files, h, "load", &load);
        files.insert(
            "pack.mcmeta".into(),
            pretty(json!({"pack":{"pack_format":81,"description":self.doc.label}})),
        );
        stats["runtime_function_lines"] = json!(lines);
        stats["instances"] = json!(limit);
        stats["battle"] = json!({"version":1,"mode":match self.doc.policy{Policy::Independent=>"full",Policy::Ordered=>"static",Policy::Fair=>"dynamic"},"accord":members});
        let outputs: BTreeMap<_, _> = files.iter().map(|(k, v)| (k, hash(v.as_bytes()))).collect();
        files.insert(MANIFEST.into(),pretty(json!({"generator":GENERATOR,"compiler_version":env!("CARGO_PKG_VERSION"),"backend":"scene","namespace":h,"id":self.doc.id,"minecraft_version":"1.21.8","pack_format":81,"duration_ticks":duration,"loop":false,"stats":stats,"outputs":outputs})));
        Ok(Artifact { files, stats })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accord::Accord;
    #[test]
    fn specialisation_retains_contacts_and_strips_unused_passes() -> Result<()> {
        let fixed = Accord::demo(1, Policy::Fair)
            .resolve(None)?
            .compile("duel")?;
        assert!(fixed.files.keys().all(|k| !k.contains("/quality/pass/")));
        let gate = Accord::demo(2, Policy::Fair)
            .resolve(None)?
            .compile("gate")?;
        assert!(gate.files.keys().any(|k| k.contains("/quality/pass/")));
        assert!(
            gate.files
                .iter()
                .any(|(k, s)| k.ends_with("/hit.mcfunction") && s.contains("gate:arm/1"))
        );
        Ok(())
    }
}
