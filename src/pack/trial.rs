//! Trial links complete Skill programs. Game packs never include the
//! rehearsal clock, scripted actors, or event capture.
use super::*;
use crate::{
    accord::{Lane, Policy as Sharing},
    skill::fidelity::passes,
    trial::{Output, Plan, Trigger},
};

mod field;
mod guide;
mod space;
fn body<'a>(files: &'a mut Files, s: &str, key: &str) -> Result<&'a mut String> {
    let path = format!("data/{s}/function/{key}.mcfunction");
    files
        .get_mut(&path)
        .with_context(|| format!("缺少运行时入口 {path}"))
}
fn before(dst: &mut String, at: &str, insert: &str) -> Result<()> {
    let offset = dst
        .rfind(at)
        .with_context(|| format!("运行时入口缺少 {at}"))?;
    dst.insert_str(offset, insert);
    Ok(())
}
// Only test builds pay the storage/selector cost. Read the cast's actual
// age at the notification, never the predicted timestamp from rehearsal.
fn monitor(files: &mut Files, s: &str, l: &Lane) -> Result<()> {
    let b = format!("{s}.b");
    let pages = (0..43)
        .map(|i| format!("p{i}:[]"))
        .collect::<Vec<_>>()
        .join(",");
    writeln!(
        body(files, s, "reset")?,
        "scoreboard players set #ev {b} 0\nscoreboard players set #stride {b} 512\nscoreboard players set #per {b} 96\ndata modify storage {s}:trail pages set value {{{pages}}}"
    )?;
    function(
        files,
        s,
        "trail/append",
        &format!(
            "$data modify storage {s}:trail pages.p$(page) append from storage {s}:trail item.v\n"
        ),
    );
    function(files,s,"trail/log",&format!("scoreboard players set #stamp {b} -1
execute as @e[tag={s}.cast] if score @s {s}.id = #cast {b} run scoreboard players operation #stamp {b} = @s {s}.t
scoreboard players operation #stamp {b} *= #stride {b}
scoreboard players operation #stamp {b} += #eventID {b}
scoreboard players operation #page {b} = #ev {b}
scoreboard players operation #page {b} /= #per {b}
execute store result storage {s}:trail item.page int 1 run scoreboard players get #page {b}
execute store result storage {s}:trail item.v int 1 run scoreboard players get #stamp {b}
function {s}:trail/append with storage {s}:trail item
scoreboard players add #ev {b} 1\n"));
    ensure!(l.run.events.len() <= 4096, "每次施法最多记录 4096 条事件");
    for &i in &l.plan.order {
        let emit = |code: usize| {
            format!(
                "scoreboard players set #eventID {b} {}\nfunction {s}:trail/log\n",
                i * 8 + code
            )
        };
        body(files, s, &format!("skill/start/{i}"))?.insert_str(0, &emit(0));
        if l.plan.lanes.contains_key(&i) {
            for (j, name) in ["end", "hit", "block", "lost"].iter().enumerate() {
                body(files, s, &format!("skill/notify/{i}/{name}"))?.insert_str(0, &emit(j + 1));
            }
        } else {
            before(
                body(files, s, &format!("skill/tick/{i}"))?,
                "scoreboard players operation #parent",
                &emit(1),
            )?;
        }
    }
    Ok(())
}

// The same isolated world fixtures as a Skill rehearsal, but real caster
// entities call :live. Target motion and hit tests run server-side.
fn actors(f: &mut Files, h: &str, i: usize, l: &Lane) -> Result<()> {
    let s = format!("{h}{i:x}");
    let b = format!("{s}.b");
    let tr = &l.plan.doc.training;
    let yaw = tr.heading;
    let begin = body(f, h, &format!("begin/{i}"))?;
    *begin = begin.replace(
        &format!("run function {s}:spawn"),
        &format!("summon minecraft:marker run function {h}:role/{i}"),
    );
    function(
        f,
        h,
        &format!("role/{i}"),
        &format!(
            "tag @s add {h}.role
tag @s add {s}.driver
scoreboard players set @s {s}.t 0
scoreboard players set @s {s}.wave 0
scoreboard players set @s {s}.id 0
execute positioned ~ ~ ~-6 summon minecraft:marker run function {h}:caller/{i}\n"
        ),
    );
    let mut caller = format!("tag @s add {h}.role\ntp @s ~ ~ ~ {yaw} 0\n");
    let mut fixtures = std::collections::BTreeMap::new();
    for (n, shot) in l.plan.flight.shots.iter().enumerate() {
        ensure!(
            shot.wall.is_none(),
            "{} 有虚拟墙，实战排练需要真实场地。可改用联合排练",
            l.cue.skill
        );
        for target in &shot.targets {
            let [x, y, z] = [target.from[0], target.from[1] - 1., target.from[2]].map(num);
            let id = fixtures.len();
            if fixtures
                .insert((x.clone(), y.clone(), z.clone()), id)
                .is_some()
            {
                continue;
            }
            writeln!(
                caller,
                "execute positioned ~{x} ~{y} ~{z} summon minecraft:marker run function {s}:fixture/{id}"
            )?;
            function(
                f,
                &s,
                &format!("fixture/{id}"),
                &format!(
                    "tag @s add {h}.role\ntag @s add {s}.hurt\ntag @s add {s}.target\ntag @s add {s}.f{id}\n"
                ),
            );
            if target.from != target.to {
                let [dx, dy, dz] =
                    [0, 1, 2].map(|j| num((target.to[j] - target.from[j]) / target.travel as f64));
                let step = body(f, &s, &format!("step/{}", n + 1))?;
                step.insert_str(0,&format!("execute if score @s {s}.t matches 1..{} as @e[tag={s}.f{id}] at @s run tp @s ~{dx} ~{dy} ~{dz}\n",target.travel));
            }
        }
    }
    writeln!(caller, "function {s}:live")?;
    function(f, h, &format!("caller/{i}"), &caller);
    if !tr.targets.is_empty() {
        before(
            body(f, &s, "quality/start")?,
            &format!(
                "execute as @e[tag={s}.cast,tag=!{s}.pause] at @s run function {s}:skill/clock"
            ),
            &format!(
                "execute as @e[tag={s}.driver] at @s run function {s}:zone/targets
scoreboard players add @e[tag={s}.driver] {s}.t 1
scoreboard players add @e[tag={s}.driver] {s}.wave 1\n"
            ),
        )?;
        for j in 0..tr.targets.len() {
            let dummy = body(f, &s, &format!("zone/target/{j}"))?;
            *dummy = dummy.replace(
                &format!("tag @s add {s}.owned"),
                &format!(
                    "tag @s add {s}.zhurt\nscoreboard players set @s {s}.bind {}",
                    10000 + j
                ),
            );
        }
    }
    // Area targets are sampled separately from projectile target fixtures.
    // A stable index replaces the world identity only in the trace.
    for (path, dst) in f
        .iter_mut()
        .filter(|(p, _)| p.starts_with(&format!("data/{s}/function/zone/")))
    {
        if path.ends_with("/origin.mcfunction") {
            *dst = dst.replace(&format!("tag={s}.hurt,"), &format!("tag={s}.zhurt,"));
        }
        if path.ends_with("/test.mcfunction") {
            *dst = dst.replace(
                &format!("execute if score #mode {b} matches 0 run function {s}:zone/log"),
                &format!(
                    "scoreboard players operation #who {b} = @s {s}.idx\nfunction {s}:zone/log"
                ),
            );
        }
    }
    Ok(())
}

impl Plan {
    pub fn output_id(&self, out: Output) -> String {
        match out {
            Output::Solo => format!("{}1", self.doc.id),
            Output::Score => format!("{}2", self.doc.id),
            _ => self.doc.id.clone(),
        }
    }
    pub fn compile(&self, h: &str, out: Output) -> Result<Artifact> {
        namespace(h)?;
        for cb in self.dependencies["external_functions"].as_array().unwrap() {
            let name = cb.as_str().unwrap().split(':').next().unwrap();
            ensure!(
                name != h && !(0..16).any(|i| name == format!("{h}{i:x}")),
                "回调 {cb} 与生成命名空间冲突"
            );
        }
        ensure!(h.len() <= 8, "技能组命名空间最多 8 字符");
        if out == Output::Game {
            return self.game(h, false);
        }
        if self.doc.field.is_some() {
            ensure!(
                out == Output::Practice,
                "战场输入请用实战排练，单技能和联合编排可用源技能对照"
            );
            return self.game(h, true);
        }
        ensure!(
            self.doc
                .casts
                .iter()
                .any(|c| self.score.doc.skills.contains_key(&c.skill)),
            "请先放置一次施法"
        );
        let solo = out == Output::Solo;
        let mut art = if solo {
            let l = &self.score.lanes[0];
            ensure!(
                self.score.lanes.len() == 1 && l.start == 0 && l.origin == [0.; 3],
                "单技能验证需在默认位置第 0 刻仅释放一次"
            );
            l.plan.compile(h)?
        } else {
            self.score.compile(h)?
        };
        let f = &mut art.files;
        for (i, l) in self.score.lanes.iter().enumerate() {
            let s = if solo {
                h.to_owned()
            } else {
                format!("{h}{i:x}")
            };
            monitor(f, &s, l)?;
            if out == Output::Practice {
                actors(f, h, i, l)?;
            }
        }
        if out == Output::Practice {
            let cleanup = format!("kill @e[type=minecraft:marker,tag={h}.role]\n");
            body(f, h, "cleanup")?.push_str(&cleanup);
            let end = format!(
                "execute if score @s {h}.t matches {}.. run ",
                self.score.duration
            );
            before(body(f, h, "tick")?, &end, &format!("{end}{cleanup}"))?;
        }
        // A test package must never trigger project-side gameplay hooks.
        for cb in self.dependencies["external_functions"].as_array().unwrap() {
            let call = format!("function {}", cb.as_str().unwrap());
            for (path, text) in f.iter_mut().filter(|(p, _)| p.ends_with(".mcfunction")) {
                if text.contains(&call) {
                    *text = text
                        .lines()
                        .filter(|line| !line.ends_with(&call) && !line.contains(" add #zcall "))
                        .map(|line| format!("{line}\n"))
                        .collect();
                    ensure!(!text.contains(&call), "无法隔离排练回调 {path}");
                }
            }
        }
        art.stats["battle"]["trial"] = json!(true);
        art.stats["environment"] = json!(out);
        art.stats["dependencies"] = self.dependencies.clone();
        art.stats["revision"] = json!(self.revision);
        let mut m: Value = serde_json::from_str(&f.remove(MANIFEST).unwrap())?;
        m["id"] = json!(self.output_id(out));
        m["stats"] = art.stats.clone();
        m["outputs"] = json!(
            f.iter()
                .map(|(k, v)| (k, hash(v.as_bytes())))
                .collect::<BTreeMap<_, _>>()
        );
        f.insert(MANIFEST.into(), pretty(m));
        Ok(art)
    }
}

impl Plan {
    fn game(&self, h: &str, capture: bool) -> Result<Artifact> {
        let mut f = Files::new();
        let b = format!("{h}.b");
        let mut load = format!(
            "scoreboard objectives add {b} dummy\nscoreboard players set #lock {b} 0\nscoreboard players set #clock {b} 0\nscoreboard players set #hold {b} {}\n",
            self.doc.hold
        );
        let mut tick = format!("execute if score #lock {b} matches 1 run return 0\n");
        let mut triggers = String::new();
        let mut start = format!(
            "scoreboard players set #lock {b} 1\nscoreboard players set #free {b} {}\nscoreboard players set #quota {b} {}\n",
            self.doc.commands, self.doc.requests
        );
        let mut finish = String::new();
        let mut groups: BTreeMap<u8, Vec<Vec<String>>> = BTreeMap::new();
        let mut entries = vec![];
        let mut uses = std::collections::BTreeSet::new();
        let mut seen = std::collections::BTreeSet::new();
        for (i, a) in self.doc.slots.iter().filter(|a| a.enabled).enumerate() {
            let id = &a.id;
            let s = format!("{h}{i:x}");
            let p = self.score.doc.skills[id].resolve(None)?;
            let q = p.doc.quality.unwrap();
            let art = p.compile(&s)?;
            for (path, text) in art.files {
                if !path.starts_with(&format!("data/{s}/")) {
                    continue;
                }
                let mut value = text
                    .replace(&format!("tag={s}.hurt,"), &format!("tag={h}.target,"))
                    .replace(&format!("@s {s}.hw"), &format!("@s {h}.hw"))
                    .replace(&format!("@s {s}.hh"), &format!("@s {h}.hh"))
                    .replace(&format!("tag={s}.blink"), &format!("tag={h}.blink"));
                if path.ends_with(".mcfunction") {
                    // The release roots admit only live casts. Remove training-only
                    // branches before following edges into the function graph.
                    let mock = format!("execute if score #mode {s}.b matches 0 ");
                    let instance = format!("tag={s}.instance");
                    value = value
                        .lines()
                        .filter(|line| !line.starts_with(&mock) && !line.contains(&instance))
                        .map(|line| format!("{line}\n"))
                        .collect();
                }
                if path.ends_with("/skill/cast.mcfunction") {
                    writeln!(value, "tag @s add {h}.active")?;
                }
                f.insert(path, value);
            }
            let cd = format!("{h}.c{}", &hash(id.as_bytes())[..6]);
            writeln!(
                load,
                "function {s}:load\nscoreboard objectives add {cd} dummy"
            )?;
            writeln!(
                tick,
                "scoreboard players remove @e[scores={{{cd}=1..}}] {cd} 1"
            )?;
            let mut cast=format!("execute unless entity @s run return fail
execute if score #lock {b} matches 1 run return fail
execute if score @s {cd} matches 1.. run return fail
scoreboard players set #busy {b} 0
execute as @e[tag={h}.active,limit=12] run scoreboard players add #busy {b} 1
execute if score #busy {b} matches 12.. run return fail
tag @s add {h}.self
scoreboard players set #wanted {b} 0
execute at @s as @e[tag={h}.target,tag=!{h}.self,sort=nearest,limit=1,distance=..{}] store result score #wanted {b} run function {s}:identify
tag @s remove {h}.self\n",a.range);
            if a.require_target {
                writeln!(
                    cast,
                    "execute unless score #wanted {b} matches 1.. run return fail"
                )?;
            }
            writeln!(
                cast,
                "scoreboard players operation @s {s}.pick = #wanted {b}
execute store result score #ticket {b} run function {s}:live
execute unless score #ticket {b} matches 1.. run return fail
scoreboard players set @s {cd} {}
scoreboard players add #accepted {b} 1
return run scoreboard players get #ticket {b}",
                a.cooldown
            )?;
            function(&mut f, h, &format!("cast/{id}"), &cast);
            match a.trigger {
                Trigger::Item => {
                    let arg=self.items.get(id).cloned().unwrap_or_else(||format!("minecraft:carrot_on_a_stick[minecraft:custom_data~{{mcfx_spell:\"{h}.{id}\"}}]"));
                    ensure!(seen.insert(arg.clone()), "两个触发器使用了相同物品");
                    let base = arg.split_once('[').unwrap().0;
                    let counter = format!(
                        "{h}.use{}",
                        if base == "minecraft:carrot_on_a_stick" {
                            0
                        } else {
                            1
                        }
                    );
                    if uses.insert(counter.clone()) {
                        writeln!(
                            load,
                            "scoreboard objectives add {counter} minecraft.used:{}",
                            base.replace(':', ".")
                        )?;
                    }
                    if a.item.is_none() {
                        function(
                            &mut f,
                            h,
                            &format!("give/{id}"),
                            &format!("give @s {}\n", arg.replacen('~', "=", 1)),
                        );
                    }
                    function(
                        &mut f,
                        h,
                        &format!("use/{id}"),
                        &format!(
                            "execute if items entity @s weapon.mainhand {arg} run return run function {h}:cast/{id}\n"
                        ),
                    );
                    writeln!(
                        triggers,
                        "execute as @a[scores={{{counter}=1..}}] at @s run function {h}:use/{id}"
                    )?;
                }
                Trigger::Timer => {
                    let auto = format!("{h}.auto.{id}");
                    function(
                        &mut f,
                        h,
                        &format!("start/{id}"),
                        &format!("tag @s add {auto}\n"),
                    );
                    function(
                        &mut f,
                        h,
                        &format!("stop/{id}"),
                        &format!("tag @s remove {auto}\n"),
                    );
                    writeln!(
                        triggers,
                        "scoreboard players add #time{i} {b} 1
execute if score #time{i} {b} matches {}.. as @e[tag={auto}] at @s run function {h}:cast/{id}
execute if score #time{i} {b} matches {}.. run scoreboard players set #time{i} {b} 0",
                        a.interval, a.interval
                    )?;
                }
                Trigger::External => (),
            }
            entries.push(json!({"skill":id,"runtime":s,"cast":format!("{h}:cast/{id}"),"trigger":a.trigger,"cooldown":cd,"item":a.item}));
            if self.doc.policy == Sharing::Independent {
                writeln!(
                    start,
                    "execute if entity @e[tag={s}.actor] run function {s}:dispatch"
                )?;
            } else {
                writeln!(
                    start,
                    "scoreboard players set #left {s}.b {}\nscoreboard players set #room {s}.b {}",
                    p.doc.budget, q.requests
                )?;
                ensemble::phase(&mut f, h, &s, "start", &mut start)?;
                let mut levels = vec![];
                for k in 0..passes(q) {
                    let mut call = String::new();
                    ensemble::phase(&mut f, h, &s, &format!("pass/{k}"), &mut call)?;
                    levels.push(call);
                }
                groups
                    .entry(if self.doc.policy == Sharing::Fair {
                        a.priority
                    } else {
                        0
                    })
                    .or_default()
                    .push(levels);
                writeln!(
                    finish,
                    "execute if score #lock {s}.b matches 1 run function {s}:quality/end"
                )?;
            }
        }
        for u in uses {
            writeln!(
                triggers,
                "scoreboard players reset @a[scores={{{u}=1..}}] {u}"
            )?;
        }
        let mut draw = String::new();
        // Rotate only within the same priority. Every level is visited across
        // all skills before admitting details from the next level.
        for (priority, group) in groups.iter().rev() {
            let n = group.len();
            if self.doc.policy == Sharing::Fair && n > 1 {
                writeln!(
                    start,
                    "scoreboard players set #n {b} {n}
scoreboard players operation #p{priority} {b} = #clock {b}
scoreboard players operation #p{priority} {b} /= #hold {b}
scoreboard players operation #p{priority} {b} %= #n {b}"
                )?;
            }
        }
        for level in 0..5 {
            for (priority, group) in groups.iter().rev() {
                let n = group.len();
                for j in 0..if self.doc.policy == Sharing::Fair {
                    n
                } else {
                    1
                } {
                    let mut row = String::new();
                    for k in 0..n {
                        if let Some(s) = group[(k + j) % n].get(level) {
                            row += s;
                        }
                    }
                    if row.is_empty() {
                        continue;
                    }
                    if self.doc.policy == Sharing::Fair && n > 1 {
                        let key = format!("round/{priority}/{level}/{j}");
                        function(&mut f, h, &key, &row);
                        writeln!(
                            draw,
                            "execute if score #p{priority} {b} matches {j} run function {h}:{key}"
                        )?;
                    } else {
                        draw += &row;
                    }
                }
            }
        }
        function(&mut f, h, "load", &load);
        function(
            &mut f,
            h,
            "dispatch",
            &format!(
                "{tick}{triggers}execute unless entity @e[tag={h}.active] run return 0\n{start}{draw}{finish}scoreboard players set #lock {b} 0\nscoreboard players add #clock {b} 1\nexecute if score #clock {b} matches 2147483647 run scoreboard players set #clock {b} 0\n"
            ),
        );
        for (tag, name) in [("load", "load"), ("tick", "dispatch")] {
            f.insert(
                format!("data/minecraft/tags/function/{tag}.json"),
                pretty(json!({"values":[format!("{h}:{name}")]})),
            );
        }
        f.insert(
            "pack.mcmeta".into(),
            pretty(json!({"pack":{"pack_format":81,"description":self.doc.label}})),
        );
        // Remove unreachable training roots, including their entire subtrees.
        if let Some(arena) = &self.doc.field {
            field::install(&mut f, h, self, arena, capture)?;
        }
        let pruned = prune(&mut f, h);
        let mut stats = json!({"environment":"game","revision":self.revision,"dependencies":self.dependencies,"entry_points":entries,"limit":12,"policy":self.doc.policy,"target":format!("{h}.target"),"pruned_functions":pruned,"files":f.len()+1});
        if let Some(arena) = &self.doc.field {
            stats["field"] = json!({"states":arena.states,"rules":arena.rules,"team":format!("{h}.team"),"pick":format!("{h}.pick"),"interrupt":format!("{h}:interrupt"),"leave":format!("{h}:leave")});
            if capture {
                return field::rehearsal(f, h, self, arena);
            }
            stats["physics"] = json!({"budget":arena.space.allowance(),"current":"#physics","peak":"#physics_peak","overruns":"#physics_over","hook":format!("#{h}:on_physics_over")});
        }
        let outputs: BTreeMap<_, _> = f.iter().map(|(k, v)| (k, hash(v.as_bytes()))).collect();
        f.insert(MANIFEST.into(),pretty(json!({"generator":GENERATOR,"compiler_version":env!("CARGO_PKG_VERSION"),"backend":"skill-library","namespace":h,"id":self.doc.id,"minecraft_version":"1.21.8","pack_format":81,"stats":stats,"outputs":outputs})));
        Ok(Artifact { files: f, stats })
    }
}
fn prune(f: &mut Files, h: &str) -> usize {
    let roots = [
        "cast/",
        "give/",
        "start/",
        "stop/",
        "dispatch.",
        "load.",
        "interrupt.",
        "identify.",
        "leave.",
        "spawn.",
        "state/",
        "equip/",
    ];
    let mut queue: Vec<_> = f
        .keys()
        .filter(|p| {
            p.strip_prefix(&format!("data/{h}/function/"))
                .is_some_and(|k| roots.iter().any(|v| k.starts_with(v)))
        })
        .cloned()
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    while let Some(k) = queue.pop() {
        if !seen.insert(k.clone()) {
            continue;
        }
        if let Some(v) = f.get(&k) {
            for line in v.lines() {
                if let Some((_, call)) = line.split_once("function ")
                    && let Some((s, path)) = call
                        .split_whitespace()
                        .next()
                        .and_then(|n| n.split_once(':'))
                {
                    queue.push(format!("data/{s}/function/{path}.mcfunction"));
                }
            }
        }
    }
    let n = f.len();
    f.retain(|k, _| !k.ends_with(".mcfunction") || seen.contains(k));
    n - f.len()
}
