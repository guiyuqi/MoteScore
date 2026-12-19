//! Real marker instances share a token bucket. Only the layer chooser is
//! budgeted. The launch clock, callbacks and retirement always run.
use super::*;
use crate::battle::{Battle, Mode, Roster, cost};

impl Battle {
    pub fn compile(&self, roster: &Roster, ns: &str) -> Result<Artifact> {
        namespace(ns)?;
        let run = self.simulate(roster, None)?;
        if let Some((t, slot)) = run.first_failure {
            anyhow::bail!(
                "第 {t} t 实例 {slot} 无法保障预警。检查是否有发射点，降低保底点数、分开发射或提高可用预算"
            );
        }
        let duration = run.duration;
        let dynamic = self.mode == Mode::Dynamic;
        let guarded = dynamic && self.casts.iter().any(|c| c.min_points > 0);
        let mut files = Files::new();
        files.insert(
            "pack.mcmeta".into(),
            pretty(
                json!({"pack":{"pack_format":81,"description":format!("MCFX / {}",self.label)}}),
            ),
        );
        let b = format!("{ns}.b");
        let mut load = String::new();
        for s in ["b", "t", "id", "owner", "q", "key", "cap", "hot", "calls"] {
            writeln!(load, "scoreboard objectives add {ns}.{s} dummy")?;
        }
        writeln!(
            load,
            "scoreboard players add #next {ns}.id 0\nscoreboard players set #bank {b} {}\nscoreboard players set #ceil {b} {}",
            self.requested, self.requested
        )?;
        for (tag, name) in [("tick", "dispatch"), ("load", "load")] {
            files.insert(
                format!("data/minecraft/tags/function/{tag}.json"),
                pretty(json!({"values":[format!("{ns}:{name}")]})),
            );
        }
        let mut reset = String::new();
        let anchored = self.casts.iter().any(|c| c.anchor.is_some());
        let retire = if anchored {
            anchor::shared(&mut files, ns, &mut load, &mut reset)?;
            format!("function {ns}:anchor/retire")
        } else {
            "kill @s".into()
        };
        let mut resolve = String::new();
        for name in [
            "peak", "max", "total", "events", "q0", "q1", "q2", "q3", "q4", "done", "starts",
            "maxreq", "need", "shown", "miss", "culled",
        ] {
            writeln!(reset, "scoreboard players set #{name} {b} 0")?;
        }
        writeln!(reset, "scoreboard players set #bank {b} {}", self.requested)?;
        function(&mut files, ns, "reset", &reset);
        function(
            &mut files,
            ns,
            "spawn",
            &format!(
                "execute if score #next {ns}.id matches 2147483647 run return fail
execute unless entity @e[tag={ns}.actor] run function {ns}:reset
execute summon minecraft:marker run function {ns}:init
return run scoreboard players get #next {ns}.id
"
            ),
        );
        let init = format!(
            "scoreboard players add #next {ns}.id 1
scoreboard players operation @s {ns}.id = #next {ns}.id
scoreboard players set @s {ns}.t 0
tag @s add {ns}.actor
"
        );
        function(
            &mut files,
            ns,
            "init",
            &format!("{init}tag @s add {ns}.instance\n"),
        );
        let mut schedule = format!("scoreboard players operation #owner {b} = @s {ns}.id\n");
        if guarded {
            let mut t = 0;
            while t < duration as usize {
                let hold = run.rows[t].reserved;
                let mut end = t + 1;
                while end < duration as usize && run.rows[end].reserved == hold {
                    end += 1
                }
                if hold > 0 {
                    writeln!(
                        schedule,
                        "execute if score @s {ns}.t matches {t}..{} run scoreboard players add #hold {b} {hold}",
                        end - 1
                    )?;
                }
                t = end;
            }
        }
        let mut variants = BTreeMap::new();
        let mut chunks = BTreeMap::new();
        let mut events = vec![];
        let mut stored = 0;
        let mut post = String::new();
        let mut focus = String::new();
        let mut deps = BTreeMap::new();
        for (i, c) in self.casts.iter().enumerate() {
            let n = i + 1;
            let (doc, lib) = &roster[&c.scene];
            deps.entry(&c.scene).or_insert_with(|| json!({"scene_sha256":hash(&serde_json::to_vec(doc).unwrap()),"effects":doc.dependencies(lib)}));
            let [x, y, z] = c.offset.map(num);
            writeln!(
                schedule,
                "execute if score @s {ns}.t matches {} positioned ~{x} ~{y} ~{z} run function {ns}:join/{n}",
                c.begin(self.mode)
            )?;
            function(
                &mut files,
                ns,
                &format!("cast/{n}"),
                &format!(
                    "execute unless entity @e[tag={ns}.actor] run function {ns}:reset
scoreboard players set #owner {b} 0
return run function {ns}:join/{n}
"
                ),
            );
            function(
                &mut files,
                ns,
                &format!("join/{n}"),
                &format!(
                    "execute if score #next {ns}.id matches 2147483647 run return fail
execute summon minecraft:marker run function {ns}:start/{n}
return run scoreboard players get #next {ns}.id
"
                ),
            );
            let mut binding = String::new();
            if let Some(a) = &c.anchor {
                anchor::emit(&mut files, ns, n, a, c.scale)?;
                writeln!(binding, "function {ns}:anchor/{n}/start")?;
                writeln!(
                    resolve,
                    "execute if entity @s[tag={ns}.u{n}] run function {ns}:anchor/{n}/update"
                )?;
            }
            let cap = if self.mode == Mode::Static {
                c.static_tier
            } else {
                4
            };
            function(
                &mut files,
                ns,
                &format!("start/{n}"),
                &format!(
                    "{init}tag @s add {ns}.unit
tag @s add {ns}.u{n}
scoreboard players operation @s {ns}.owner = #owner {b}
scoreboard players set @s {ns}.key {}
scoreboard players set @s {ns}.cap {cap}
scoreboard players add #starts {b} 1
{binding}",
                    i * 4096
                ),
            );
            if let Some([a, e]) = c.focus {
                writeln!(
                    focus,
                    "execute if entity @s[tag={ns}.u{n}] if score @s {ns}.t matches {a}..{} run scoreboard players set @s {ns}.hot 1",
                    e - 1
                )?;
            }
            let mut callbacks = String::new();
            if let Some(i) = c.anchor.as_ref().and_then(|a| a.impact.as_ref()) {
                writeln!(
                    callbacks,
                    "execute if score @s {ns}.t matches {} run function {ns}:anchor/{n}/impact",
                    i.tick
                )?;
            }
            for (t, cursor) in run.routes[i].iter().enumerate() {
                for hook in &doc.runtime.hooks {
                    if hook.at(doc) != Some(cursor.pos) {
                        continue;
                    }
                    let key = format!("h/{n}/{}", hook.id);
                    let mut script = format!(
                        "scoreboard players add #events {b} 1\nscoreboard players add #{} {ns}.calls 1\n",
                        hook.id
                    );
                    if !hook.function.is_empty() {
                        ensure!(
                            !hook.function.starts_with(&format!("{ns}:")),
                            "回调不可递归指向战斗包"
                        );
                        writeln!(script, "function {}", hook.function)?;
                    }
                    function(&mut files, ns, &key, &script);
                    writeln!(
                        callbacks,
                        "execute if entity @s[tag={ns}.unit] if score @s {ns}.t matches {t} run function {ns}:{key}"
                    )?;
                }
                let layers = self.layers(roster, i, cursor)?;
                if layers.iter().all(Vec::is_empty) {
                    continue;
                }
                let mut paint = String::new();
                for (k, sites) in layers.iter().enumerate().take(cap as usize) {
                    let q = k + 1;
                    let charge = cost(sites)?;
                    let cmds = charge.cmds;
                    let req = charge.req;
                    let mut body = format!("scoreboard players set @s {ns}.q {q}\n");
                    if dynamic {
                        writeln!(
                            body,
                            "scoreboard players remove #cmd {b} {cmds}\nscoreboard players remove #bank {b} {req}"
                        )?;
                    }
                    writeln!(
                        body,
                        "scoreboard players add #used {b} {cmds}\nscoreboard players add #ask {b} {req}"
                    )?;
                    if c.anchor.as_ref().is_some_and(|a| a.link) && !sites.is_empty() {
                        anchor::link(&mut files, ns, &mut body, sites)?;
                    } else {
                        for p in sites {
                            let mut line = particle(p);
                            if c.anchor.is_some() {
                                line = line.replace('~', "^");
                            }
                            body.push_str(&line);
                        }
                    }
                    let id = chunks.len();
                    let name = chunks.entry(hash(body.as_bytes())).or_insert_with(|| {
                        let path = format!("layer/{id}");
                        stored += sites.len();
                        function(&mut files, ns, &path, &body);
                        path
                    });
                    if dynamic {
                        let pass = usize::from(k > 0);
                        writeln!(
                            paint,
                            "execute if score #pass {b} matches {pass} if score @s {ns}.q matches {k} if score @s {ns}.cap matches {q}.. if score #cmd {b} matches {cmds}.. if score #bank {b} matches {req}.. run function {ns}:{name}"
                        )?;
                    } else {
                        writeln!(paint, "function {ns}:{name}")?;
                    }
                }
                if dynamic {
                    writeln!(paint, "execute if score #pass {b} matches 0 run return 0")?;
                }
                if guarded && c.min_points > 0 {
                    writeln!(paint,"execute if score @s {ns}.cap matches 0 run scoreboard players add #culled {b} 1
execute if score @s {ns}.cap matches 1.. run scoreboard players add #need {b} 1
execute if score @s {ns}.q matches 1.. run scoreboard players add #shown {b} 1
execute if score @s {ns}.cap matches 1.. if score @s {ns}.q matches 0 run scoreboard players add #miss {b} 1")?;
                }
                for q in 0..=cap {
                    writeln!(
                        paint,
                        "execute if score @s {ns}.q matches {q} run scoreboard players add #q{q} {b} 1"
                    )?;
                }
                let id = variants.len();
                let name = variants.entry(hash(paint.as_bytes())).or_insert_with(|| {
                    let path = format!("paint/{id}");
                    function(&mut files, ns, &path, &paint);
                    path
                });
                let key = (i * 4096 + t) as u32;
                events.push((
                    key,
                    format!(
                        "execute if score @s {ns}.key matches {key} run function {ns}:{name}\n"
                    ),
                ));
            }
            writeln!(
                callbacks,
                "execute unless entity @s[tag={ns}.unit] run return 0
scoreboard players add @s {ns}.t 1
scoreboard players add @s {ns}.key 1
execute if score @s {ns}.t matches {}.. run scoreboard players add #done {b} 1
execute if score @s {ns}.t matches {}.. run {retire}",
                run.length(i),
                run.length(i)
            )?;
            function(&mut files, ns, &format!("end/{n}"), &callbacks);
            writeln!(
                post,
                "execute as @e[tag={ns}.live,tag={ns}.u{n}] at @s run function {ns}:end/{n}"
            )?;
        }
        ensure!(!events.is_empty(), "没有粒子可发射");
        let (paint, checks) =
            optimized::route_clock(&mut files, ns, &format!("{ns}:"), &events, "key");
        function(&mut files, ns, "paint", &paint);
        function(&mut files, ns, "schedule", &schedule);
        function(&mut files, ns, "load", &load);
        let mut ready = format!(
            "tag @s remove {ns}.live
execute if score @s {ns}.owner matches 1.. run function {ns}:owner
execute unless entity @s[tag={ns}.unit] run return 0
execute if score @s {ns}.owner matches 1.. unless score #ok {b} matches 1 run return 0
execute if entity @s[tag={ns}.paused] run return 0
{resolve}execute unless entity @s[tag={ns}.unit] run return 0
tag @s add {ns}.live
scoreboard players add #active {b} 1
scoreboard players set @s {ns}.q 0
scoreboard players set @s {ns}.hot 0
{focus}"
        );
        function(&mut files,ns,"owner",&format!("scoreboard players set #ok {b} 0
scoreboard players operation #find {b} = @s {ns}.owner
execute as @e[tag={ns}.instance] if score @s {ns}.id = #find {b} run scoreboard players set #ok {b} 1
execute as @e[tag={ns}.instance,tag={ns}.paused] if score @s {ns}.id = #find {b} run scoreboard players set #ok {b} 2
execute if score #ok {b} matches 0 run {retire}
"));
        if dynamic && let Some([a, m, f]) = self.distances {
            writeln!(
                ready,
                "scoreboard players set @s {ns}.cap 0
execute at @s if entity @a[distance=..{f}] run scoreboard players set @s {ns}.cap 2
execute at @s if entity @a[distance=..{m}] run scoreboard players set @s {ns}.cap 3
execute at @s if entity @a[distance=..{a}] run scoreboard players set @s {ns}.cap 4"
            )?;
        }
        function(&mut files, ns, "ready", &ready);
        for (name, action) in [
            ("pause", format!("tag @s add {ns}.paused")),
            ("resume", format!("tag @s remove {ns}.paused")),
            ("kill", format!("function {ns}:stop")),
        ] {
            function(
                &mut files,
                ns,
                name,
                &format!(
                    "scoreboard players reset #target {b}
$scoreboard players set #target {b} $(id)
execute as @e[tag={ns}.actor] if score @s {ns}.id = #target {b} run {action}
scoreboard players reset #target {b}
"
                ),
            );
        }
        function(
            &mut files,
            ns,
            "stop",
            &format!(
                "execute if entity @s[tag={ns}.instance] as @e[tag={ns}.unit] if score @s {ns}.owner = #target {b} run {retire}\n{retire}\n"
            ),
        );
        function(
            &mut files,
            ns,
            "advance",
            &format!(
                "scoreboard players add @s {ns}.t 1\nexecute if score @s {ns}.t matches {duration}.. run kill @s\n"
            ),
        );
        let mut tick = format!(
            "execute unless entity @e[tag={ns}.actor] run return 0
scoreboard players set #active {b} 0
scoreboard players set #hold {b} 0
scoreboard players set #used {b} 0
scoreboard players set #ask {b} 0
scoreboard players set #cmd {b} {}
scoreboard players add #bank {b} {}
scoreboard players operation #bank {b} < #ceil {b}
execute as @e[tag={ns}.instance,tag=!{ns}.paused] at @s run function {ns}:schedule
execute as @e[tag={ns}.unit] at @s run function {ns}:ready
",
            self.commands, self.sustain
        );
        if dynamic {
            for pass in 0..=1 {
                writeln!(tick, "scoreboard players set #pass {b} {pass}")?;
                for protected in [true, false] {
                    if guarded && !protected && pass == 0 {
                        writeln!(
                            tick,
                            "scoreboard players operation #hold {b} < #bank {b}\nscoreboard players operation #bank {b} -= #hold {b}"
                        )?;
                    }
                    for hot in [1, 0] {
                        for i in self.order() {
                            if (self.casts[i].min_points > 0) != protected
                                || (hot == 1 && self.casts[i].focus.is_none())
                            {
                                continue;
                            }
                            writeln!(
                                tick,
                                "execute as @e[tag={ns}.live,tag={ns}.u{},scores={{{ns}.hot={hot}}}] at @s run function {ns}:paint",
                                i + 1
                            )?;
                        }
                    }
                }
            }
            if guarded {
                writeln!(tick, "scoreboard players operation #bank {b} += #hold {b}")?;
            }
        } else {
            writeln!(
                tick,
                "execute as @e[tag={ns}.live] at @s run function {ns}:paint"
            )?;
        }
        writeln!(
            tick,
            "scoreboard players operation #max {b} > #active {b}
scoreboard players operation #peak {b} > #used {b}
scoreboard players operation #maxreq {b} > #ask {b}
scoreboard players operation #total {b} += #used {b}
execute as @e[tag={ns}.instance,tag=!{ns}.paused] run function {ns}:advance
{post}"
        )?;
        function(&mut files, ns, "dispatch", &tick);
        let mut stats = run.summary;
        stats["battle"] = json!({"version":1,"mode":self.mode,"commands":self.commands,"requested":self.requested,"sustain":self.sustain,"distances":self.distances});
        if guarded {
            stats["battle"]["guard"] = json!(true);
        }
        if anchored {
            stats["battle"]["anchors"] = json!(true);
        }
        stats["dependencies"] = json!(deps);
        stats["stored_particle_commands"] = json!(stored);
        stats["dispatch_checks_per_pass"] = json!(checks);
        let outputs: BTreeMap<_, _> = files.iter().map(|(k, v)| (k, hash(v.as_bytes()))).collect();
        files.insert(MANIFEST.into(),pretty(json!({"generator":GENERATOR,"compiler_version":env!("CARGO_PKG_VERSION"),
            "backend":"scene","namespace":ns,"id":self.id,"minecraft_version":"1.21.8","pack_format":81,"duration_ticks":duration,
            "loop":false,"battle_sha256":hash(&serde_json::to_vec(self)?),"stats":stats,"outputs":outputs})));
        Ok(Artifact { files, stats })
    }
}
