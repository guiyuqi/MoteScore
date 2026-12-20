//! The server classifies actual marker/entity coordinates. Nothing in the
//! command stream reads the simulated outcomes from the manifest.
use super::*;
use crate::effect::Site;
use crate::{
    anchor::GRID,
    skill::{Zone, zone::dummy},
};

fn particles(ns: &str, sites: &[Site<'_>], local: bool) -> String {
    if sites.is_empty() {
        return String::new();
    }
    let b = format!("{ns}.b");
    let count = sites.len();
    let mut out=format!("execute unless score #free {b} matches {count}.. run return run scoreboard players add #dropped {b} {count}
scoreboard players remove #free {b} {count}
scoreboard players add #used {b} {count}
scoreboard players add #ask {b} {count}\n");
    for site in sites {
        let line = particle(site);
        if local {
            out.push_str(&line.replace('~', "^"));
        } else {
            out.push_str(&line);
        }
    }
    out
}

pub(super) fn shared(
    plan: &Plan,
    files: &mut Files,
    ns: &str,
    dispatch: &mut String,
) -> Result<()> {
    let b = format!("{ns}.b");
    let tr = &plan.doc.training;
    let reset = files
        .get_mut(&format!("data/{ns}/function/reset.mcfunction"))
        .unwrap();
    let lists = (0..32)
        .map(|i| format!("p{i}:[]"))
        .collect::<Vec<_>>()
        .join(",");
    writeln!(
        reset,
        "data modify storage {ns}:debug pages set value {{{lists}}}"
    )?;
    for v in [4, 64, 128, 49152] {
        writeln!(reset, "scoreboard players set #k{v} {b} {v}")?;
    }
    let finish = files
        .get_mut(&format!("data/{ns}/function/skill/finish.mcfunction"))
        .unwrap();
    *finish=finish.replace("scoreboard players add #done",&format!("execute as @e[tag={ns}.memory] if score @s {ns}.parent = #cast {b} run kill @s\nscoreboard players add #done"));
    if !tr.targets.is_empty() {
        writeln!(
            dispatch,
            "execute as @e[tag={ns}.instance,tag=!{ns}.pause] at @s run function {ns}:zone/targets"
        )?;
        let mut body = format!(
            "scoreboard players operation #party {b} = @s {ns}.id
scoreboard players operation #now {b} = @s {ns}.t
scoreboard players operation #hint {b} = @s {ns}.wave
scoreboard players operation #hint {b} %= #k4 {b}\n"
        );
        if let Some(t) = tr.interrupt {
            writeln!(
                body,
                "execute if score @s {ns}.wave matches {t}.. run return 0"
            )?;
        }
        function(files, ns, "zone/dummy", &particles(ns, &dummy(), false));
        for (j, target) in tr.targets.iter().enumerate() {
            let until = if target.from == target.to {
                0
            } else {
                target.travel.min(plan.period - 1)
            };
            for t in 0..=until {
                let [x, y, z] = tr.feet(j, t).map(num);
                let range = if t == until {
                    format!("{t}..")
                } else {
                    t.to_string()
                };
                writeln!(
                    body,
                    "execute if score @s {ns}.wave matches {range} positioned ~{x} ~{y} ~{z} summon minecraft:marker run function {ns}:zone/target/{j}"
                )?;
            }
            function(
                files,
                ns,
                &format!("zone/target/{j}"),
                &format!(
                    "tag @s add {ns}.sample
tag @s add {ns}.owned
scoreboard players operation @s {ns}.ref = #party {b}
scoreboard players operation @s {ns}.age = #now {b}
scoreboard players set @s {ns}.idx {j}
execute if score #hint {b} matches 0 run function {ns}:zone/dummy\n"
                ),
            );
        }
        function(files, ns, "zone/targets", &body);
    }
    function(
        files,
        ns,
        "zone/basis",
        &format!(
            "execute store result score #vx {b} run data get entity @s Pos[0] {GRID}
execute store result score #vz {b} run data get entity @s Pos[2] {GRID}
scoreboard players operation #vx {b} -= #ox {b}
scoreboard players operation #vz {b} -= #oz {b}
kill @s\n"
        ),
    );
    function(
        files,
        ns,
        "zone/remember",
        &format!(
            "tag @s add {ns}.memory
tag @s add {ns}.owned
scoreboard players operation @s {ns}.parent = #cast {b}
scoreboard players operation @s {ns}.ref = #zone {b}
scoreboard players operation @s {ns}.victim = #who {b}
scoreboard players operation @s {ns}.age = #nextHit {b}\n"
        ),
    );
    // Compact pages keep each RCON response below the vanilla packet bound.
    function(files,ns,"zone/log",&format!("execute if score #ztests {b} matches 4097.. run return run scoreboard players add #ztrim {b} 1
scoreboard players operation #code {b} = @s {ns}.age
scoreboard players operation #code {b} *= #k49152 {b}
scoreboard players operation #code {b} += #prefix {b}
scoreboard players operation #part {b} = #who {b}
scoreboard players operation #part {b} *= #k4 {b}
scoreboard players operation #code {b} += #part {b}
scoreboard players operation #code {b} += #reason {b}
scoreboard players operation #page {b} = #ztests {b}
scoreboard players remove #page {b} 1
scoreboard players operation #page {b} /= #k128 {b}
execute store result storage {ns}:debug item.page int 1 run scoreboard players get #page {b}
execute store result storage {ns}:debug item.value int 1 run scoreboard players get #code {b}
function {ns}:zone/append with storage {ns}:debug item\n"));
    function(
        files,
        ns,
        "zone/append",
        &format!(
            "$data modify storage {ns}:debug pages.p$(page) append from storage {ns}:debug item.value\n"
        ),
    );
    Ok(())
}

pub(super) fn track(
    plan: &Plan,
    files: &mut Files,
    ns: &str,
    i: usize,
    z: &Zone,
) -> Result<String> {
    let b = format!("{ns}.b");
    let prefix = format!("zone/{i}");
    let mut pulse=format!("scoreboard players operation #zone {b} = @s {ns}.id
scoreboard players operation #since {b} = @s {ns}.t
scoreboard players operation #nextHit {b} = #since {b}
scoreboard players add #nextHit {b} {}
scoreboard players operation #prefix {b} = #seed {b}
scoreboard players remove #prefix {b} {}
scoreboard players operation #prefix {b} *= #k64 {b}
scoreboard players add #prefix {b} {}
execute as @e[tag={ns}.cast] if score @s {ns}.id = #cast {b} run scoreboard players operation #party {b} = @s {ns}.ref
execute positioned ~ ~{} ~ rotated ~ 0 summon minecraft:marker run function {ns}:{prefix}/origin
scoreboard players operation #victim {b} = @s {ns}.victim\n",if z.cooldown==0{z.duration}else{z.cooldown},plan.doc.seed,i*1024,num(z.offset_y));
    if z.duration > 1 {
        pulse = format!(
            "scoreboard players operation #step {b} = @s {ns}.t
scoreboard players set #every {b} {}
scoreboard players operation #step {b} %= #every {b}
execute unless score #step {b} matches 0 run return 0\n{pulse}",
            z.interval
        );
    }
    function(files, ns, &format!("{prefix}/pulse"), &pulse);
    let mut origin = String::new();
    let mut test = format!(
        "scoreboard players add #ztests {b} 1
execute if score #mode {b} matches 0 run scoreboard players operation #who {b} = @s {ns}.idx
execute if score #mode {b} matches 1 store result score #who {b} run function {ns}:identify\n"
    );
    for (j, key) in ["x", "y", "z"].iter().enumerate() {
        writeln!(
            origin,
            "execute store result score #o{key} {b} run data get entity @s Pos[{j}] {GRID}"
        )?;
        writeln!(
            test,
            "execute store result score #{key} {b} run data get entity @s Pos[{j}] {GRID}\nscoreboard players operation #{key} {b} -= #o{key} {b}"
        )?;
    }
    if z.feedback {
        function(
            files,
            ns,
            &format!("{prefix}/sweep"),
            &particles(ns, &z.sweep(), true),
        );
        function(
            files,
            ns,
            &format!("{prefix}/flash"),
            &particles(ns, &z.flash(), false),
        );
        writeln!(origin, "function {ns}:{prefix}/sweep")?;
    }
    writeln!(origin,"execute positioned ^ ^ ^16 summon minecraft:marker run function {ns}:zone/basis
execute if score #mode {b} matches 0 as @e[tag={ns}.sample] if score @s {ns}.ref = #party {b} run function {ns}:{prefix}/test
execute if score #mode {b} matches 1 as @e[tag={ns}.hurt,tag=!{ns}.owned,distance=..40] unless score @s {ns}.bind = #caster {b} run function {ns}:{prefix}/test
kill @s")?;
    function(files, ns, &format!("{prefix}/origin"), &origin);
    function(
        files,
        ns,
        &format!("{prefix}/shape"),
        &anchor::shape(ns, z.region, 1.)?,
    );
    let h = (z.height * GRID as f64).floor() as i32;
    writeln!(test,"scoreboard players set #reason {b} 0
scoreboard players set #inside {b} 0
execute unless score #y {b} matches -{h}..{h} run scoreboard players set #reason {b} 1
execute if score #reason {b} matches 0 if score #x {b} matches -4096..4096 if score #z {b} matches -4096..4096 run function {ns}:{prefix}/shape
execute if score #inside {b} matches 1 run scoreboard players set #reason {b} 3")?;
    if z.interval < z.duration && (z.cooldown == 0 || z.cooldown > z.interval) {
        writeln!(test,"execute if score #inside {b} matches 1 as @e[tag={ns}.memory] if score @s {ns}.ref = #zone {b} if score @s {ns}.victim = #who {b} run function {ns}:{prefix}/lookup
execute if score #reason {b} matches 3 summon minecraft:marker run function {ns}:zone/remember")?;
        function(
            files,
            ns,
            &format!("{prefix}/lookup"),
            &format!(
                "execute if score @s {ns}.age > #since {b} run return run scoreboard players set #reason {b} 2\nkill @s\n"
            ),
        );
    }
    for (v, key) in ["zout", "zheight", "zrepeat", "zhit"].iter().enumerate() {
        writeln!(
            test,
            "execute if score #reason {b} matches {v} run scoreboard players add #{key} {b} 1"
        )?;
    }
    writeln!(
        test,
        "execute if score #mode {b} matches 0 run function {ns}:zone/log
execute unless score #reason {b} matches 3 run return 0"
    )?;
    if z.feedback {
        writeln!(test, "execute at @s run function {ns}:{prefix}/flash")?;
    }
    if !z.callback.is_empty() {
        writeln!(
            test,
            "execute unless score #mode {b} matches 1 run return 0
scoreboard players operation #victim {b} = #who {b}
scoreboard players add #zcall {b} 1
function {}",
            z.callback
        )?;
    }
    function(files, ns, &format!("{prefix}/test"), &test);
    Ok(format!(
        "execute unless score #mode {b} matches 2 run function {ns}:{prefix}/pulse\n"
    ))
}
