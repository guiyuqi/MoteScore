//! Binding and gameplay are independent of particle LOD. Only live/<slot>
//! resolves a public target tag. Subsequent ticks compare stable entity IDs.
use super::*;
use crate::anchor::{Anchor, BASIS, GRID, Heading, Impact, Origin, Region, half_angle};

pub(super) const COUNTERS: [&str; 6] = ["locked", "checks", "hits", "dodged", "lost", "tracking"];

pub(super) fn shared(
    files: &mut Files,
    ns: &str,
    load: &mut String,
    reset: &mut String,
) -> Result<()> {
    for name in ["bind", "pick", "src", "dst", "ref", "x", "y", "z"] {
        writeln!(load, "scoreboard objectives add {ns}.{name} dummy")?;
    }
    writeln!(load, "scoreboard players add #serial {ns}.b 0")?;
    for k in COUNTERS {
        writeln!(reset, "scoreboard players set #{k} {ns}.b 0")?;
    }
    function(
        files,
        ns,
        "anchor/id",
        &format!(
            "execute if score @s {ns}.bind matches 1.. run return 0
execute if score #serial {ns}.b matches 2147483647 run return fail
scoreboard players add #serial {ns}.b 1
scoreboard players operation @s {ns}.bind = #serial {ns}.b
"
        ),
    );
    function(
        files,
        ns,
        "identify",
        &format!(
            "execute unless entity @s run return fail\nfunction {ns}:anchor/id\nreturn run scoreboard players get @s {ns}.bind\n"
        ),
    );
    function(
        files,
        ns,
        "anchor/retire",
        &format!(
            "scoreboard players operation #ref {ns}.b = @s {ns}.id
execute as @e[type=marker,tag={ns}.mock] if score @s {ns}.ref = #ref {ns}.b run kill @s
kill @s
"
        ),
    );
    function(
        files,
        ns,
        "anchor/lost",
        &format!(
            "scoreboard players add #lost {ns}.b 1
scoreboard players add #done {ns}.b 1
function {ns}:anchor/retire
"
        ),
    );
    Ok(())
}

pub(super) fn emit(files: &mut Files, ns: &str, n: usize, a: &Anchor, scale: f64) -> Result<()> {
    let b = format!("{ns}.b");
    let bind = &a.bind;
    let reach = bind.reach;
    let needs = bind.needs_target();
    let mut live = format!(
        "execute unless entity @s run return fail
execute unless entity @e[tag={ns}.actor] run function {ns}:reset
function {ns}:anchor/id
execute unless score @s {ns}.bind matches 1.. run return fail
scoreboard players operation #src {b} = @s {ns}.bind
scoreboard players set #dst {b} 0
"
    );
    if needs {
        let target =
            format!("@e[tag={ns}.target,tag=!{ns}.self,distance=..{reach},limit=1,sort=nearest]");
        writeln!(
            live,
            "scoreboard players set #wanted {b} -1
execute if score @s {ns}.pick matches 0.. run scoreboard players operation #wanted {b} = @s {ns}.pick
scoreboard players reset @s {ns}.pick
tag @s add {ns}.self
execute if score #wanted {b} matches -1 at @s as {target} run function {ns}:anchor/id
execute if score #wanted {b} matches -1 at @s if entity {target} run scoreboard players operation #dst {b} = {target} {ns}.bind
execute if score #wanted {b} matches 1.. at @s as @e[tag=!{ns}.self,scores={{{ns}.bind=1..}},distance=..{reach}] if score @s {ns}.bind = #wanted {b} run scoreboard players operation #dst {b} = #wanted {b}
tag @s remove {ns}.self
execute unless score #dst {b} matches 1.. run return fail"
        )?;
    }
    writeln!(
        live,
        "scoreboard players set #owner {b} -1
return run execute at @s run function {ns}:join/{n}"
    )?;
    function(files, ns, &format!("live/{n}"), &live);

    let mut mock = format!("scoreboard players operation #ref {b} = @s {ns}.id\n");
    let mut step = String::new();
    for (name, path, yaw) in [("src", bind.caster, bind.yaw), ("dst", bind.target, [0, 0])] {
        let [x, z] = path[0].map(num);
        let ticks = bind.travel;
        let speed = |v: f64| num(v / ticks as f64);
        let dx = speed(path[1][0] - path[0][0]);
        let dz = speed(path[1][1] - path[0][1]);
        let dyaw = speed((yaw[1] - yaw[0]) as f64);
        let initial = yaw[0];
        writeln!(
            mock,
            "execute positioned ~{x} ~ ~{z} summon minecraft:marker run function {ns}:anchor/{n}/{name}"
        )?;
        function(
            files,
            ns,
            &format!("anchor/{n}/{name}"),
            &format!(
                "tag @s add {ns}.mock
scoreboard players operation @s {ns}.ref = #ref {b}
function {ns}:anchor/id
scoreboard players operation #{name} {b} = @s {ns}.bind
tp @s ~ ~ ~ {initial} 0
"
            ),
        );
        writeln!(
            step,
            "execute if score @s {ns}.t matches 1..{ticks} as @e[tag={ns}.mock] if score @s {ns}.bind = #{name} {b} at @s run tp @s ~{dx} ~ ~{dz} ~{dyaw} 0"
        )?;
    }
    function(files, ns, &format!("anchor/{n}/mock"), &mock);
    function(
        files,
        ns,
        &format!("anchor/{n}/start"),
        &format!(
            "execute unless score @s {ns}.owner matches -1 run function {ns}:anchor/{n}/mock
scoreboard players operation @s {ns}.src = #src {b}
scoreboard players operation @s {ns}.dst = #dst {b}
execute if score @s {ns}.owner matches -1 run function {ns}:anchor/{n}/update
"
        ),
    );
    let src = format!("@e[tag={ns}.from,limit=1]");
    let dst = format!("@e[tag={ns}.aim,limit=1]");
    let mut update=format!("scoreboard players operation #src {b} = @s {ns}.src
scoreboard players operation #dst {b} = @s {ns}.dst
{step}execute if entity @s[tag={ns}.locked] run return 0
execute as @e[scores={{{ns}.bind=1..}},distance=..256] if score @s {ns}.bind = #src {b} run tag @s add {ns}.from
");
    if needs {
        writeln!(
            update,
            "execute at {src} as @e[scores={{{ns}.bind=1..}},distance=..{reach}] if score @s {ns}.bind = #dst {b} run tag @s add {ns}.aim"
        )?;
    }
    let pos = if bind.origin == Origin::Target {
        &dst
    } else {
        &src
    };
    let rotation = match bind.heading {
        Heading::Caster => format!("rotated as {src}"),
        Heading::World => "rotated 0 0".into(),
        Heading::Target => format!("facing entity {dst} feet"),
    };
    writeln!(update,"scoreboard players set #found {b} 0
execute if entity {src} {}positioned as {pos} {rotation} rotated ~ 0 store success score #found {b} run tp @s ~ ~ ~ ~ 0", if needs{format!("if entity {dst} ")}else{String::new()})?;
    if bind.heading == Heading::Target {
        writeln!(
            update,
            "execute at {src} if entity @e[tag={ns}.aim,distance=..0.00001] run tp @s ~ ~ ~ ~ 0"
        )?;
    }
    if a.link {
        for (j, k) in ["x", "y", "z"].iter().enumerate() {
            writeln!(
                update,
                "execute store result score @s {ns}.{k} run data get entity {dst} Pos[{j}] {GRID}"
            )?;
        }
    }
    writeln!(
        update,
        "tag @e[tag={ns}.from] remove {ns}.from
tag @e[tag={ns}.aim] remove {ns}.aim
execute unless score #found {b} matches 1 run return run function {ns}:anchor/lost
scoreboard players add #tracking {b} 1"
    )?;
    if let Some(lock) = bind.lock {
        writeln!(
            update,
            "execute if score @s {ns}.t matches {lock} run tag @s add {ns}.locked
execute if score @s {ns}.t matches {lock} run scoreboard players add #locked {b} 1"
        )?;
    }
    function(files, ns, &format!("anchor/{n}/update"), &update);
    if let Some(hit) = &a.impact {
        impact(files, ns, n, hit, scale)?;
    }
    Ok(())
}

fn impact(files: &mut Files, ns: &str, n: usize, i: &Impact, scale: f64) -> Result<()> {
    let b = format!("{ns}.b");
    let mut start = format!(
        "scoreboard players operation #src {b} = @s {ns}.src
scoreboard players operation #dst {b} = @s {ns}.dst
scoreboard players operation #cast {b} = @s {ns}.id
scoreboard players operation #play {b} = @s {ns}.owner
"
    );
    let height = (i.height * GRID as f64).floor() as i32;
    let mut test =
        format!("scoreboard players add #checks {b} 1\nscoreboard players set #inside {b} 0\n");
    let mut basis = String::new();
    for (j, k) in ["x", "y", "z"].iter().enumerate() {
        writeln!(
            start,
            "execute store result score #o{k} {b} run data get entity @s Pos[{j}] {GRID}"
        )?;
        writeln!(
            test,
            "execute store result score #{k} {b} run data get entity @s Pos[{j}] {GRID}
scoreboard players operation #{k} {b} -= #o{k} {b}"
        )?;
        if j != 1 {
            writeln!(
                basis,
                "execute store result score #v{k} {b} run data get entity @s Pos[{j}] {GRID}
scoreboard players operation #v{k} {b} -= #o{k} {b}"
            )?;
        }
    }
    if !matches!(i.region, Region::Circle { .. }) {
        basis.push_str("kill @s\n");
        function(files, ns, "anchor/basis", &basis);
        writeln!(
            start,
            "execute positioned ^ ^ ^16 summon minecraft:marker run function {ns}:anchor/basis"
        )?;
    }
    // Only the bound dummy participates in rehearsal. No game entity or
    // external callback is touched by a stress test or Observer.
    writeln!(start,"execute unless score #play {b} matches -1 as @e[tag={ns}.mock] if score @s {ns}.bind = #dst {b} at @s run function {ns}:anchor/{n}/test
execute if score #play {b} matches -1 as @e[tag={ns}.hurt,tag=!{ns}.mock,distance=..40] unless score @s {ns}.bind = #src {b} at @s run function {ns}:anchor/{n}/test")?;
    function(files, ns, &format!("anchor/{n}/impact"), &start);
    writeln!(test,"execute if score #y {b} matches -{height}..{height} if score #x {b} matches -4096..4096 if score #z {b} matches -4096..4096 run function {ns}:anchor/{n}/shape
execute if score #inside {b} matches 0 run return run scoreboard players add #dodged {b} 1
scoreboard players add #hits {b} 1")?;
    if !i.on_hit.is_empty() {
        ensure!(
            !i.on_hit.starts_with(&format!("{ns}:")),
            "命中函数不能递归指向战斗包"
        );
        writeln!(
            test,
            "execute if score #play {b} matches -1 run function {}",
            i.on_hit
        )?;
    }
    function(files, ns, &format!("anchor/{n}/test"), &test);
    function(
        files,
        ns,
        &format!("anchor/{n}/shape"),
        &shape(ns, i.region, scale)?,
    );
    Ok(())
}

pub(super) fn shape(ns: &str, region: Region, scale: f64) -> Result<String> {
    let b = format!("{ns}.b");
    let mut shape = String::new();
    let size = |r: f64| (r * scale * GRID as f64).floor() as i32;
    if let Region::Circle { radius } | Region::Sector { radius, .. } = region {
        writeln!(
            shape,
            "scoreboard players operation #r {b} = #x {b}
scoreboard players operation #r {b} *= #x {b}
scoreboard players operation #sq {b} = #z {b}
scoreboard players operation #sq {b} *= #z {b}
scoreboard players operation #r {b} += #sq {b}
execute if score #r {b} matches {}.. run return 0",
            size(radius).pow(2) + 1
        )?;
    }
    if !matches!(region, Region::Circle { .. }) {
        writeln!(
            shape,
            "scoreboard players operation #f {b} = #x {b}
scoreboard players operation #f {b} *= #vx {b}
scoreboard players operation #tmp {b} = #z {b}
scoreboard players operation #tmp {b} *= #vz {b}
scoreboard players operation #f {b} += #tmp {b}
scoreboard players operation #side {b} = #x {b}
scoreboard players operation #side {b} *= #vz {b}
scoreboard players operation #tmp {b} = #z {b}
scoreboard players operation #tmp {b} *= #vx {b}
scoreboard players operation #side {b} -= #tmp {b}"
        )?;
    }
    match region {
        Region::Lane { length, width } => {
            let w = size(width / 2.) * BASIS;
            writeln!(
                shape,
                "execute unless score #side {b} matches -{w}..{w} run return 0
execute unless score #f {b} matches 0..{} run return 0",
                size(length) * BASIS
            )?;
        }
        Region::Sector { angle, .. } => {
            let (sin, cos) = half_angle(angle);
            writeln!(
                shape,
                "scoreboard players set #minus {b} -1
execute if score #side {b} matches ..-1 run scoreboard players operation #side {b} *= #minus {b}
scoreboard players set #sin {b} {sin}
scoreboard players set #cos {b} {cos}
scoreboard players operation #f {b} *= #sin {b}
scoreboard players operation #side {b} *= #cos {b}
execute if score #f {b} < #side {b} run return 0"
            )?;
        }
        _ => {}
    }
    writeln!(shape, "scoreboard players set #inside {b} 1")?;
    Ok(shape)
}

// Interpolate both endpoints in all three dimensions. A short-lived marker
// carries the result. One helper per emitted tier, no name or UUID macros.
pub(super) fn link(
    files: &mut Files,
    ns: &str,
    body: &mut String,
    sites: &[Site<'_>],
) -> Result<()> {
    let b = format!("{ns}.b");
    let mut beam = format!("scoreboard players set #den {b} 4096\n");
    for (j, k) in ["x", "y", "z"].iter().enumerate() {
        writeln!(
            body,
            "execute store result score #o{k} {b} run data get entity @s Pos[{j}] {GRID}
scoreboard players operation #d{k} {b} = @s {ns}.{k}
scoreboard players operation #d{k} {b} -= #o{k} {b}"
        )?;
    }
    for p in sites {
        let mut point = p.clone();
        let u = (point.position[2] * 4096.).round() as u32;
        point.position[2] = 0.;
        writeln!(beam, "scoreboard players set #u {b} {u}")?;
        for (j, k) in ["x", "y", "z"].iter().enumerate() {
            writeln!(
                beam,
                "scoreboard players operation #p {b} = #d{k} {b}
scoreboard players operation #p {b} *= #u {b}
scoreboard players operation #p {b} /= #den {b}
scoreboard players operation #p {b} += #o{k} {b}
execute store result entity @s Pos[{j}] double 0.015625 run scoreboard players get #p {b}"
            )?;
        }
        write!(beam, "execute at @s run {}", particle(&point))?;
    }
    beam.push_str("kill @s\n");
    let name = format!("anchor/beam_{}", &hash(beam.as_bytes())[..16]);
    function(files, ns, &name, &beam);
    writeln!(
        body,
        "execute summon minecraft:marker run function {ns}:{name}"
    )?;
    Ok(())
}
