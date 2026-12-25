//! Install the same admission, hit and state handlers in the field and the
//! deployable library. Only the test build owns a clock, inputs and counters.
use super::*;
use crate::{
    skill::Action,
    trial::field::{Field, Side},
};

fn team(h: &str, side: Side) -> String {
    let b = format!("{h}.b");
    match side {
        Side::Any => String::new(),
        Side::Enemy => format!("execute if score @s {h}.team = #team {b} run return 0\n"),
        Side::Ally => format!("execute unless score @s {h}.team = #team {b} run return 0\n"),
    }
}
fn state_log(h: &str, k: usize, kind: u32) -> String {
    let b = format!("{h}.b");
    let base = kind * 1000 + k as u32 * 10 - 50;
    format!(
        "scoreboard players operation #value {b} = @s {h}.who
scoreboard players operation #value {b} *= #k50 {b}
scoreboard players add #value {b} {base}
scoreboard players operation #value {b} += @s {h}.m{k}
function {h}:trace/e\n"
    )
}
fn event(h: &str, key: &str, capture: bool) -> String {
    if capture {
        String::new()
    } else {
        format!("function #{h}:on_{key}\n")
    }
}
pub(super) fn install(
    f: &mut Files,
    h: &str,
    p: &Plan,
    field: &Field,
    capture: bool,
) -> Result<()> {
    let b = format!("{h}.b");
    space::shared(f, h, field, capture)?;
    let guides = p.score.doc.skills.values().any(|sk| {
        sk.tracks
            .iter()
            .any(|k| matches!(k.action, Action::Warning(_)))
    });
    if guides {
        guide::shared(f, h)?;
    }
    let mut load = format!("scoreboard players add #serial {b} 0\n");
    for key in ["team", "who", "pick", "req", "hh", "hw"] {
        writeln!(load, "scoreboard objectives add {h}.{key} dummy")?;
    }
    if !capture {
        writeln!(
            load,
            "scoreboard players set #physics_limit {b} {}",
            field.space.allowance()
        )?;
        for key in [
            "grant",
            "spend",
            "expire",
            "interrupt",
            "cast",
            "hit",
            "physics_over",
        ] {
            f.insert(
                format!("data/{h}/tags/function/on_{key}.json"),
                pretty(json!({"values":[]})),
            );
        }
    }
    function(
        f,
        h,
        "identify",
        &format!(
            "execute unless entity @s run return fail
execute if score @s {h}.who matches 1.. run return run scoreboard players get @s {h}.who
execute if score #serial {b} matches 2147483647 run return fail
scoreboard players add #serial {b} 1
scoreboard players operation @s {h}.who = #serial {b}
return run scoreboard players get @s {h}.who\n"
        ),
    );
    let mut age = String::new();
    let mut leave =
        format!("function {h}:interrupt\ntag @s add {h}.gone\ntag @s remove {h}.target\n");
    for (j, state) in field.states.iter().enumerate() {
        let k = j + 1;
        let cap = state.cap;
        for key in ["m", "ttl"] {
            writeln!(load, "scoreboard objectives add {h}.{key}{k} dummy")?;
        }
        let log = |kind| {
            if capture {
                state_log(h, k, kind)
            } else {
                String::new()
            }
        };
        function(
            f,
            h,
            &format!("state/grant/{k}"),
            &format!(
                "scoreboard players add @s {h}.m{k} 1
execute if score @s {h}.m{k} matches {cap}.. run scoreboard players set @s {h}.m{k} {cap}
scoreboard players set @s {h}.ttl{k} {}
scoreboard players set #state {b} {k}
{}{}",
                state.ttl,
                log(1),
                event(h, "grant", capture)
            ),
        );
        function(
            f,
            h,
            &format!("state/expire/{k}"),
            &format!(
                "scoreboard players set @s {h}.m{k} 0
scoreboard players set @s {h}.ttl{k} 0
scoreboard players set #state {b} {k}
{}{}{}",
                if capture {
                    format!("scoreboard players set #token {b} 640000\n")
                } else {
                    String::new()
                },
                log(3),
                event(h, "expire", capture)
            ),
        );
        writeln!(
            age,
            "scoreboard players remove @e[scores={{{h}.ttl{k}=1..}}] {h}.ttl{k} 1
execute as @e[scores={{{h}.ttl{k}=0,{h}.m{k}=1..}}] at @s run function {h}:state/expire/{k}"
        )?;
        writeln!(
            leave,
            "execute if score @s {h}.m{k} matches 1.. run function {h}:state/expire/{k}"
        )?;
    }
    let mut interrupt = format!(
        "execute if score #lock {b} matches 1 run return fail
scoreboard players set #cutNow {b} 0\n"
    );
    for (idx, a) in p.doc.slots.iter().filter(|a| a.enabled).enumerate() {
        let id = &a.id;
        let s = format!("{h}{idx:x}");
        let r = field.rule(id);
        let cd = format!("{h}.c{}", &hash(id.as_bytes())[..6]);
        let side = team(h, r.side);
        // Clear stale selectors even on failure. A requested target cannot
        // fall back to another enemy when the original leaves or moves.
        let mut select = format!(
            "{side}execute if score #wanted {b} matches 1.. run return 0
execute if score #pick {b} matches 1.. unless score @s {h}.who = #pick {b} run return 0
execute store result score #chosen {b} run function {h}:identify
execute store result score #wanted {b} run function {s}:identify\n"
        );
        if r.need > 0 {
            writeln!(
                select,
                "execute if score @s {h}.m{} matches {}.. run scoreboard players set #enough {b} 1",
                r.need, r.stacks
            )?;
        }
        if r.sight {
            before(
                &mut select,
                "execute store result score #chosen",
                &format!(
                    "function {h}:space/sight\nexecute if score #solid {b} matches 1.. run return 0\n"
                ),
            )?;
        }
        function(f, h, &format!("select/{id}"), &select);
        let mut gate=format!("execute unless entity @s run return fail
execute if score #lock {b} matches 1 run return fail
scoreboard players set #chosen {b} 0
scoreboard players set #pick {b} 0
execute if score @s {h}.pick matches 1.. run scoreboard players operation #pick {b} = @s {h}.pick
scoreboard players reset @s {h}.pick
scoreboard players set #answer {b} 5
execute if entity @s[tag={h}.gone] run return fail
scoreboard players set #answer {b} 6
execute if entity @s[tag={h}.limited,tag=!{h}.use.{id}] run return fail
scoreboard players set #answer {b} 1
execute if score @s {cd} matches 1.. run return fail
scoreboard players set #answer {b} 2
scoreboard players set #busy {b} 0
execute as @e[tag={h}.active,limit=12] run scoreboard players add #busy {b} 1
execute if score #busy {b} matches 12.. run return fail
scoreboard players add @s {h}.team 0
scoreboard players operation #team {b} = @s {h}.team
execute store result score #source {b} run function {h}:identify
scoreboard players set #wanted {b} 0
scoreboard players set #enough {b} 0
tag @s add {h}.self
execute at @s as @e[tag={h}.target,tag=!{h}.self,tag=!{h}.gone,sort=nearest,distance=..{}] run function {h}:select/{id}
tag @s remove {h}.self
scoreboard players set #answer {b} 3
execute if score #pick {b} matches 1.. unless score #wanted {b} matches 1.. run return fail\n",a.range);
        if capture {
            // Entity iteration does not specify the order of equidistant
            // actors. Rehearsal ties use the stable role order. Range, sight,
            // departure and team are still evaluated at cast time.
            let mut ties = String::new();
            let mut regular = String::new();
            for (n, input) in field
                .inputs
                .iter()
                .enumerate()
                .filter(|(_, v)| v.skill == *id && v.target.is_none())
            {
                let ordered = field.candidates(input, r);
                if !ordered
                    .windows(2)
                    .any(|w| field.distance(input, w[0]) == field.distance(input, w[1]))
                {
                    continue;
                }
                let token = n * 10000;
                write!(regular, " unless score #token {b} matches {token}")?;
                for j in ordered {
                    writeln!(
                        ties,
                        "execute if score #token {b} matches {token} at @s as @e[tag={h}.a{j},tag={h}.target,tag=!{h}.gone,distance=..{},limit=1] run function {h}:select/{id}",
                        a.range
                    )?;
                }
            }
            if !ties.is_empty() {
                let needle = format!("execute at @s as @e[tag={h}.target,tag=!{h}.self");
                gate = gate.replace(
                    &needle,
                    &format!("{ties}execute{regular} at @s as @e[tag={h}.target,tag=!{h}.self"),
                );
            }
        }
        if a.require_target || r.need > 0 {
            writeln!(
                gate,
                "execute unless score #wanted {b} matches 1.. run return fail"
            )?;
        }
        if r.need > 0 {
            writeln!(
                gate,
                "scoreboard players set #answer {b} 4\nexecute unless score #enough {b} matches 1 run return fail"
            )?;
        }
        writeln!(
            gate,
            "scoreboard players operation @s {s}.pick = #wanted {b}
execute store result score #ticket {b} run function {s}:live
execute unless score #ticket {b} matches 1.. run return fail
scoreboard players set @s {cd} {}
scoreboard players add #accepted {b} 1
scoreboard players set #answer {b} 0
scoreboard players set #skill {b} {idx}",
            a.cooldown
        )?;
        if !capture {
            writeln!(gate, "scoreboard players set #lock {b} 1")?;
        }
        if r.need > 0 && r.consume {
            let k = r.need as usize;
            let log = if capture {
                state_log(h, k, 2)
            } else {
                String::new()
            };
            function(
                f,
                h,
                &format!("spend/{id}"),
                &format!(
                    "scoreboard players remove @s {h}.m{k} {}
scoreboard players set #state {b} {k}
{log}{}",
                    r.stacks,
                    event(h, "spend", capture)
                ),
            );
            writeln!(
                gate,
                "execute as @e[tag={h}.target] if score @s {h}.who = #chosen {b} at @s run function {h}:spend/{id}"
            )?;
        }
        if !capture {
            writeln!(
                gate,
                "function #{h}:on_cast\nscoreboard players set #lock {b} 0"
            )?;
        }
        writeln!(gate, "return run scoreboard players get #ticket {b}")?;
        function(f, h, &format!("cast/{id}"), &gate);
        writeln!(interrupt,"execute if score @s {s}.bind matches 1.. run scoreboard players operation #operator {b} = @s {s}.bind
execute if score @s {s}.bind matches 1.. as @e[tag={s}.cast] if score @s {s}.src = #operator {b} run function {s}:skill/kill")?;
        writeln!(leave, "scoreboard players reset @s {s}.bind")?;
        body(f, &s, "skill/kill")?
            .insert_str(0, &format!("scoreboard players add #cutNow {b} 1\n"));
        let new = body(f, &s, "skill/cast")?;
        writeln!(
            new,
            "scoreboard players operation @s {h}.team = #team {b}\nscoreboard players operation @s {h}.who = #source {b}"
        )?;
        if capture {
            writeln!(
                new,
                "scoreboard players operation @s {h}.req = #token {b}\nscoreboard players add #starts {b} 1"
            )?;
            body(f, &s, "skill/finish")?
                .insert_str(0, &format!("scoreboard players add #done {b} 1\n"));
        }
        let source = |key: &str| {
            format!(
                "execute as @e[tag={s}.cast] if score @s {s}.id = #{key} {s}.b run function {h}:context\n"
            )
        };
        let hit = |projectile: bool| {
            let mut out = format!(
                "scoreboard players set #skill {b} {idx}
execute store result score #chosen {b} run function {h}:identify\n"
            );
            if r.grant > 0 && r.projectile == projectile {
                out += &format!("function {h}:state/grant/{}\n", r.grant);
            }
            if capture {
                out += &format!("scoreboard players add #hits {b} 1\n");
            }
            out + &event(h, "hit", capture)
        };
        let program = p.score.doc.skills[id].resolve(None)?;
        for &i in &program.order {
            let trace = |v: usize| {
                if capture {
                    format!(
                        "scoreboard players set #value {b} {}\nfunction {h}:trace/s\n",
                        8 * i + v
                    )
                } else {
                    String::new()
                }
            };
            if capture {
                body(f, &s, &format!("skill/start/{i}"))?
                    .insert_str(0, &(source("cast") + &trace(0)));
                if !program.lanes.contains_key(&i) {
                    before(
                        body(f, &s, &format!("skill/tick/{i}"))?,
                        "scoreboard players operation #parent",
                        &(source("cast") + &trace(1)),
                    )?;
                }
            }
            match &program.doc.tracks[i].action {
                Action::Warning(_) => guide::install(f, h, &s, &program, i, r.cover)?,
                Action::Zone(_) => {
                    let test = body(f, &s, &format!("zone/{i}/test"))?;
                    test.insert_str(0, &(source("cast") + &side));
                    if r.cover {
                        let call = format!(
                            "execute if score #inside {s}.b matches 1 run scoreboard players set #reason {s}.b 3"
                        );
                        ensure!(test.contains(&call), "缺少区域范围判定");
                        *test=test.replace(&call,&format!("execute if score #inside {s}.b matches 1 run function {h}:space/sight\nexecute if score #inside {s}.b matches 1 if score #solid {b} matches 1.. run scoreboard players set #inside {s}.b 0\n{call}"));
                    }
                    let line =
                        format!("execute unless score #reason {s}.b matches 3 run return 0\n");
                    let log = if capture {
                        format!(
                            "scoreboard players operation #value {b} = @s {h}.who
scoreboard players operation #value {b} *= #k256 {b}
scoreboard players add #value {b} {}
scoreboard players operation #value {b} += #reason {s}.b
function {h}:trace/s\n",
                            500 - 256 + 4 * i
                        )
                    } else {
                        String::new()
                    };
                    ensure!(test.contains(&line), "缺少区域判定入口");
                    *test = test.replace(&line, &(log + &line + &hit(false)));
                }
                Action::Area { callback, .. } if !callback.is_empty() => {
                    body(f, &s, &format!("skill/area/{i}"))?
                        .insert_str(0, &(source("cast") + &side));
                }
                Action::Projectile { .. } => {
                    let n = program.lanes[&i] + 1;
                    if field.space.bindings.get(id).is_some_and(|map| {
                        program.doc.tracks.iter().any(|k| {
                            k.after.as_ref() == Some(&program.doc.tracks[i].id)
                                && map.get(&k.id).is_some_and(|v| {
                                    v.source == crate::trial::space::Source::Projectile
                                })
                        })
                    }) {
                        space::projectile_head(f, &s, n)?;
                    }
                    // Live worlds can have more (or fewer) actors than a rehearsal.
                    // Count the actual solver entries after the team filter.
                    if !capture {
                        body(f, &s, &format!("ccd/pair/{n}"))?.insert_str(
                            0,
                            &(source("owner")
                                + &side
                                + &format!("scoreboard players add #physics {b} 16\n")),
                        );
                    }
                    let probe = body(f, &s, &format!("probe/{n}"))?;
                    if !capture {
                        let weight = if !r.pass && program.flight.shots[n - 1].blocks {
                            2
                        } else {
                            1
                        };
                        probe.insert_str(
                            0,
                            &format!("scoreboard players add #physics {b} {weight}\n"),
                        );
                    }
                    if program.flight.shots[n - 1].blocks {
                        let check = format!(
                            "execute if entity @s[tag={s}.real] unless block ~ ~ ~ #{s}:pass run function {s}:ccd/terrain\nexecute if score #solid {s}.b matches 1.. run return run function {s}:wall/{n}"
                        );
                        ensure!(probe.contains(&check), "缺少方块测试入口");
                        let replace = if r.pass {
                            String::new()
                        } else {
                            format!(
                                "function {h}:space/point\nexecute if score #solid {b} matches 1.. run return run function {s}:wall/{n}"
                            )
                        };
                        *probe = probe.replace(&check, &replace);
                    }
                    body(f, &s, &format!("contact/{n}"))?.insert_str(0, &(source("owner") + &side));
                    for (code, key) in ["end", "hit", "block", "lost"].iter().enumerate() {
                        let mut insert = source("owner") + &trace(code + 1);
                        if code == 1 {
                            if capture {
                                writeln!(
                                    insert,
                                    "scoreboard players operation #value {b} = @s {h}.who
scoreboard players operation #value {b} *= #k64 {b}
scoreboard players add #value {b} {}
function {h}:trace/s",
                                    5000 - 64 + i
                                )?;
                            }
                            insert += &hit(true);
                        }
                        body(f, &s, &format!("skill/notify/{i}/{key}"))?.insert_str(0, &insert);
                    }
                }
                _ => {}
            }
            if let Some(k) = field
                .space
                .bindings
                .get(id)
                .and_then(|m| m.get(&program.doc.tracks[i].id))
            {
                space::bind(f, h, &s, i, *k)?;
            }
        }
    }
    let mut ctx = format!(
        "scoreboard players operation #team {b} = @s {h}.team\nscoreboard players operation #source {b} = @s {h}.who\n"
    );
    if capture {
        writeln!(ctx, "scoreboard players operation #token {b} = @s {h}.req")?;
    }
    function(f, h, "context", &ctx);
    writeln!(
        interrupt,
        "execute if score #cutNow {b} matches 0 run return 0\n{}return run scoreboard players get #cutNow {b}",
        event(h, "interrupt", capture)
    )?;
    function(f, h, "interrupt", &interrupt);
    function(f, h, "leave", &leave);
    body(f, h, "load")?.push_str(&load);
    let mut dispatch = body(f, h, "dispatch")?.clone();
    if !capture {
        dispatch.insert_str(0, &format!("scoreboard players set #physics {b} 0\n"));
    }
    function(f, h, "engine", &dispatch);
    let extra = if capture {
        format!("scoreboard players add #stamp {b} 1000000\n")
    } else {
        format!(
            "scoreboard players operation #physics_peak {b} > #physics {b}
execute if score #physics {b} > #physics_limit {b} run scoreboard players add #physics_over {b} 1
execute if score #physics {b} > #physics_limit {b} run scoreboard players set #lock {b} 1
execute if score #lock {b} matches 1 run function #{h}:on_physics_over
scoreboard players set #lock {b} 0\n"
        )
    };
    function(
        f,
        h,
        "dispatch",
        &format!(
            "execute if score #lock {b} matches 1 run return 0\nfunction {h}:engine\n{extra}{age}"
        ),
    );
    // In a rotated formation draw strokes along the local axes of each
    // note. Neutral rehearsal headings need no coordinate conversion.
    if !capture
        || !field.space.bindings.is_empty()
        || field
            .actors
            .iter()
            .any(|a| a.yaw != 0 || !a.keys.is_empty() || a.face != Default::default())
    {
        for (key, lines) in f.iter_mut() {
            if key.contains("/function/skill/paint/") {
                *lines = lines
                    .lines()
                    .map(|line| {
                        if line.starts_with("particle ") {
                            line.replace(" ~", " ^")
                        } else {
                            line.into()
                        }
                    })
                    .collect::<Vec<String>>()
                    .join("\n")
                    + "\n";
            }
        }
    }
    if capture {
        driver(f, h, p, field)?;
    }
    Ok(())
}

fn driver(f: &mut Files, h: &str, p: &Plan, field: &Field) -> Result<()> {
    let b = format!("{h}.b");
    writeln!(
        body(f, h, "load")?,
        "scoreboard objectives add {h}.id dummy
scoreboard objectives add {h}.t dummy"
    )?;
    let mut init = format!(
        "tag @s add {h}.instance
scoreboard players set @s {h}.id 1
scoreboard players set @s {h}.t 0\n"
    );
    space::props(&mut init, h, field)?;
    for key in "samples clock starts done events rejected hits combos marks walls lost cut max peak maxreq total work peakops missing records".split_whitespace(){
        writeln!(init,"scoreboard players set #{key} {b} 0")?;
    }
    if p.score.doc.skills.values().any(|sk| {
        sk.tracks
            .iter()
            .any(|k| matches!(k.action, Action::Warning(_)))
    }) {
        for key in ["wedge", "wsent", "wclip", "wprobes", "wspill"] {
            writeln!(init, "scoreboard players set #{key} {b} 0")?;
        }
    }
    for k in [32, 50, 64, 96, 256, 1000000] {
        writeln!(init, "scoreboard players set #k{k} {b} {k}")?;
    }
    let mut pages = vec![];
    for (name, counter) in [("s", "records"), ("e", "events")] {
        pages.extend((0..209).map(|i| format!("{name}{i}:[]")));
        function(
            f,
            h,
            &format!("trace/add_{name}"),
            &format!(
                "$data modify storage {h}:trace pages.{name}$(page) append from storage {h}:trace item.v\n"
            ),
        );
        function(
            f,
            h,
            &format!("trace/{name}"),
            &format!(
                "scoreboard players operation #value {b} += #token {b}
scoreboard players operation #value {b} += #stamp {b}
scoreboard players operation #page {b} = #{counter} {b}
scoreboard players operation #page {b} /= #k96 {b}
execute store result storage {h}:trace item.page int 1 run scoreboard players get #page {b}
execute store result storage {h}:trace item.v int 1 run scoreboard players get #value {b}
function {h}:trace/add_{name} with storage {h}:trace item
scoreboard players add #{counter} {b} 1\n"
            ),
        );
    }
    writeln!(
        init,
        "data modify storage {h}:trace pages set value {{{}}}",
        pages.join(",")
    )?;
    let mut tick = format!(
        "scoreboard players operation #now {b} = @s {h}.t
scoreboard players operation #stamp {b} = #now {b}
scoreboard players operation #stamp {b} *= #k1000000 {b}
scoreboard players set #used {b} 0
scoreboard players set #ask {b} 0
scoreboard players set #ops {b} 0\n"
    );
    for (j, a) in field.actors.iter().enumerate() {
        let pose = field.pose(j, 0);
        let [x, y, z] = pose.pos.map(num);
        writeln!(
            init,
            "execute positioned ~{x} ~{y} ~{z} summon minecraft:marker run function {h}:role/{j}"
        )?;
        let mut role = format!(
            "tag @s add {h}.role\ntag @s add {h}.a{j}\ntag @s add {h}.target
scoreboard players set @s {h}.team {}
scoreboard players set @s {h}.who {}
tp @s ~ ~ ~ {} 0\n",
            a.team,
            j + 1,
            num(pose.yaw)
        );
        let (w, v) = a.hurt.units();
        writeln!(
            role,
            "scoreboard players set @s {h}.hw {w}\nscoreboard players set @s {h}.hh {v}"
        )?;
        if !a.gear.is_empty() {
            writeln!(role, "tag @s add {h}.limited")?;
            for id in &a.gear {
                writeln!(role, "tag @s add {h}.use.{id}")?;
            }
        }
        function(f, h, &format!("role/{j}"), &role);
        let mut prev = pose;
        for t in 1..p.score.duration.min(a.exit.unwrap_or(u32::MAX)) {
            if a.blinks(t) {
                writeln!(
                    tick,
                    "execute if score #now {b} matches {t} run tag @e[tag={h}.a{j}] add {h}.blink\nexecute if score #now {b} matches {} run tag @e[tag={h}.a{j}] remove {h}.blink",
                    t + 1
                )?;
            }
            let pose = field.pose(j, t);
            if pose.pos == prev.pos && pose.yaw == prev.yaw {
                continue;
            }
            let [x, y, z] = pose.pos.map(num);
            writeln!(
                tick,
                "execute if score #now {b} matches {t} run tp @e[tag={h}.a{j}] ~{x} ~{y} ~{z} {} 0",
                num(pose.yaw)
            )?;
            prev = pose;
        }
        if let Some(t) = a.exit {
            writeln!(
                tick,
                "execute if score #now {b} matches {t} as @e[tag={h}.a{j}] at @s run function {h}:leave"
            )?;
        }
    }
    for cut in [true, false] {
        for (n, a) in field
            .inputs
            .iter()
            .enumerate()
            .filter(|(_, v)| v.skill.is_empty() == cut)
        {
            writeln!(
                tick,
                "execute if score #now {b} matches {} as @e[tag={h}.a{},limit=1] at @s run function {h}:input/{n}",
                a.tick, a.actor
            )?;
            let mut input = format!(
                "scoreboard players set #token {b} {}
scoreboard players set #chosen {b} 0
scoreboard players set #answer {b} 5\n",
                n * 10000
            );
            if cut {
                writeln!(input,"execute unless entity @s[tag={h}.gone] store result score #interrupted {b} run function {h}:interrupt
execute unless entity @s[tag={h}.gone] run scoreboard players set #answer {b} 8
execute unless entity @s[tag={h}.gone] if score #interrupted {b} matches 1.. run scoreboard players set #answer {b} 7
execute if score #answer {b} matches 7 run scoreboard players add #cut {b} 1")?;
            } else if p.score.doc.skills.contains_key(&a.skill) {
                if let Some(j) = a.target {
                    writeln!(input, "scoreboard players set @s {h}.pick {}", j + 1)?;
                }
                writeln!(input, "function {h}:cast/{}", a.skill)?;
            } else {
                writeln!(
                    input,
                    "execute unless entity @s[tag={h}.gone] run scoreboard players set #answer {b} 6"
                )?;
            }
            writeln!(input,"execute if score #answer {b} matches 1..6 run scoreboard players add #rejected {b} 1
scoreboard players operation #value {b} = #answer {b}
scoreboard players operation #value {b} *= #k32 {b}
scoreboard players operation #value {b} += #chosen {b}
function {h}:trace/e")?;
            function(f, h, &format!("input/{n}"), &input);
        }
    }
    let clock = body(f, h, "dispatch")?.clone();
    writeln!(
        tick,
        "scoreboard players set #active {b} 0
execute as @e[tag={h}.active] run scoreboard players add #active {b} 1
scoreboard players operation #max {b} > #active {b}
{clock}"
    )?;
    for i in 0..p.score.doc.skills.len() {
        let s = format!("{h}{i:x}");
        let end = body(f, &s, "quality/end")?;
        for key in ["used", "ask", "ops"] {
            writeln!(
                end,
                "scoreboard players operation #{key} {b} += #{key} {s}.b"
            )?;
        }
    }
    writeln!(
        tick,
        "scoreboard players operation #peak {b} > #used {b}
scoreboard players operation #maxreq {b} > #ask {b}
scoreboard players operation #total {b} += #used {b}
scoreboard players operation #work {b} += #ops {b}
scoreboard players operation #peakops {b} > #ops {b}
scoreboard players add @s {h}.t 1
execute if score @s {h}.t matches {}.. run function {h}:cleanup",
        p.score.duration
    )?;
    function(f, h, "tick", &tick);
    function(
        f,
        h,
        "cleanup",
        &format!(
            "kill @e[type=minecraft:marker,tag={h}.role]\nkill @e[type=minecraft:block_display,tag={h}.prop]\nkill @s\n"
        ),
    );
    function(
        f,
        h,
        "dispatch",
        &format!("execute as @e[tag={h}.instance] at @s run function {h}:tick\n"),
    );
    function(f, h, "init", &init);
    function(
        f,
        h,
        "spawn",
        &format!(
            "execute if entity @e[tag={h}.instance] run return fail
kill @e[type=minecraft:marker,tag={h}.role]
kill @e[type=minecraft:block_display,tag={h}.prop]
execute summon minecraft:marker run function {h}:init
return 1\n"
        ),
    );
    // Tests own their triggers. Never listen to players or invoke gameplay code.
    for (path, text) in f
        .iter_mut()
        .filter(|(path, _)| path.ends_with(".mcfunction"))
    {
        let callbacks = p.dependencies["external_functions"].as_array().unwrap();
        *text = text
            .lines()
            .filter(|line| {
                !callbacks
                    .iter()
                    .any(|v| line.ends_with(&format!("function {}", v.as_str().unwrap())))
                    && !line.contains(" add #zcall ")
                    && !(path.ends_with("/engine.mcfunction")
                        && (line.contains("@a[") || line.contains(".auto.")))
            })
            .map(|line| format!("{line}\n"))
            .collect();
    }
    Ok(())
}
pub(super) fn rehearsal(mut f: Files, h: &str, p: &Plan, _field: &Field) -> Result<Artifact> {
    let log = p.battle.as_ref().unwrap();
    let mut stats = p.score.simulate().playback.stats;
    let mode = match p.doc.policy {
        Sharing::Independent => "full",
        Sharing::Ordered => "static",
        Sharing::Fair => "dynamic",
    };
    stats["battle"] = json!({"version":1,"mode":mode,"melee":true,"clash":true});
    if stats.get("warnings").is_some() {
        stats["battle"]["guides"] = json!(true);
    }
    stats["instances"] = json!(log.peak.max(1));
    stats["environment"] = json!("practice");
    stats["revision"] = json!(p.revision);
    stats["receipts"] = json!(log.receipts);
    stats["changes"] = json!(log.changes);
    let outputs: BTreeMap<_, _> = f.iter().map(|(k, v)| (k, hash(v.as_bytes()))).collect();
    f.insert(MANIFEST.into(),pretty(json!({"generator":GENERATOR,"compiler_version":env!("CARGO_PKG_VERSION"),"backend":"scene","namespace":h,"id":p.doc.id,"duration_ticks":p.score.duration,"loop":false,"minecraft_version":"1.21.8","pack_format":81,"stats":stats,"outputs":outputs})));
    Ok(Artifact { files: f, stats })
}
