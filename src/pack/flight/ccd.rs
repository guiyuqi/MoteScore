//! One relative-motion solve per target, before drawing. The clock has nine
//! fractional bits. Keep the projection as a remainder to avoid i32 overflow.
use super::*;
use crate::flight::{
    Move,
    ccd::{Detection, Q},
};

pub(crate) fn history(ns: &str) -> String {
    format!("execute as @e[tag={ns}.hurt,tag=!{ns}.owned] run function {ns}:ccd/save\n")
}
pub(super) fn install(files: &mut Files, ns: &str, n: usize, s: &Shot) -> Result<()> {
    let b = format!("{ns}.b");
    let mut save = String::new();
    let mut start = String::new();
    let mut scan = String::new();
    let mut pair = format!(
        "scoreboard players set #wide {b} 0
scoreboard players set #tall {b} 0
execute if score @s {ns}.hw matches 1..128 run scoreboard players operation #wide {b} = @s {ns}.hw
execute if score @s {ns}.hh matches 1..128 run scoreboard players operation #tall {b} = @s {ns}.hh
scoreboard players set #lift {b} 64
execute if score #tall {b} matches 1.. run scoreboard players operation #lift {b} = #tall {b}
scoreboard players set #proj {b} {}
scoreboard players operation #wide {b} *= #c4 {b}
scoreboard players operation #wide {b} += #proj {b}
",
        (s.radius * 256.).round() as i32
    );
    for k in 0..3 {
        writeln!(
            save,
            "execute store result score @s {ns}.p{k} run data get entity @s Pos[{k}] 64"
        )?;
        writeln!(
            start,
            "execute store result score #a{k} {b} run data get entity @s Pos[{k}] 64"
        )?;
        writeln!(
            scan,
            "execute store result score #b{k} {b} run data get entity @s Pos[{k}] 64"
        )?;
        writeln!(
            pair,
            "execute store result score #now{k} {b} run data get entity @s Pos[{k}] 64
scoreboard players operation #x{k} {b} = #now{k} {b}"
        )?;
        if s.detection == Detection::Sweep {
            writeln!(
                pair,
                "execute if score #age {b} matches 1.. unless entity @s[tag={ns}.blink] if score @s {ns}.p{k} = @s {ns}.p{k} run scoreboard players operation #x{k} {b} = @s {ns}.p{k}"
            )?;
        }
        writeln!(
            pair,
            "scoreboard players operation #d{k} {b} = #b{k} {b}
scoreboard players operation #d{k} {b} -= #a{k} {b}
scoreboard players operation #d{k} {b} -= #now{k} {b}
scoreboard players operation #d{k} {b} += #x{k} {b}
scoreboard players operation #x{k} {b} -= #a{k} {b}"
        )?;
        if k == 1 {
            writeln!(pair, "scoreboard players operation #x1 {b} += #lift {b}")?;
        }
        writeln!(
            pair,
            "execute unless score #x{k} {b} matches -12288..12288 run return 0
execute unless score #d{k} {b} matches -12288..12288 run return 0"
        )?;
    }
    writeln!(
        pair,
        "scoreboard players set #entry {b} 513
execute if score #tall {b} matches 1.. run function {ns}:ccd/box/{n}
execute if score #tall {b} matches 0 run function {ns}:ccd/sphere/{n}
execute if score #entry {b} >= #wallq {b} run return 0
scoreboard players operation @s {ns}.toi = #entry {b}
tag @s add {ns}.pending
scoreboard players operation #soon {b} < #entry {b}"
    )?;
    function(files, ns, "ccd/end", &scan);
    scan.clear();
    writeln!(scan,"tag @e[tag={ns}.pending] remove {ns}.pending
scoreboard players set #soon {b} 513
scoreboard players set #picked {b} 0
execute if entity @s[tag={ns}.real] as @e[tag={ns}.hurt,tag=!{ns}.owned,distance=..192] unless score @s {ns}.bind = #caster {b} run function {ns}:ccd/pair/{n}
execute unless entity @s[tag={ns}.real] as @e[tag={ns}.dummy] if score @s {ns}.ref = #ship {b} run function {ns}:ccd/pair/{n}")?;
    function(files, ns, "ccd/save", &save);
    function(files, ns, "ccd/start", &start);
    function(files, ns, &format!("ccd/scan/{n}"), &scan);
    function(files, ns, &format!("ccd/pair/{n}"), &pair);
    let endpoint = s.detection == Detection::Endpoint;
    let mut slab = format!(
        "scoreboard players set #lo {b} {}
scoreboard players set #hi {b} 512
scoreboard players operation #tall {b} *= #c4 {b}
scoreboard players operation #tall {b} += #proj {b}\n",
        if endpoint { 512 } else { 0 }
    );
    let mut sphere = format!(
        "scoreboard players operation #wide {b} *= #wide {b}
scoreboard players set #dot {b} 0
scoreboard players set #len {b} 0\n"
    );
    let mut inside = format!(
        "scoreboard players set #inside {b} 0
scoreboard players set #sum {b} 0\n"
    );
    for k in 0..3 {
        let width = if k == 1 { "tall" } else { "wide" };
        writeln!(slab,"execute if score #d{k} {b} matches ..-1 run scoreboard players operation #x{k} {b} *= #neg {b}
execute if score #d{k} {b} matches ..-1 run scoreboard players operation #d{k} {b} *= #neg {b}
scoreboard players operation #x{k} {b} *= #c4 {b}
scoreboard players operation #d{k} {b} *= #c4 {b}
scoreboard players operation #low {b} = #{width} {b}
scoreboard players operation #low {b} -= #x{k} {b}
scoreboard players operation #high {b} = #{width} {b}
scoreboard players operation #high {b} += #x{k} {b}
execute if score #high {b} matches ..-1 run return 0
execute if score #d{k} {b} matches 0 if score #low {b} matches ..-1 run return 0
execute if score #d{k} {b} matches 1.. run function {ns}:ccd/slab/{k}
execute if score #hi {b} < #lo {b} run return 0")?;
        function(
            files,
            ns,
            &format!("ccd/slab/{k}"),
            &format!(
                "scoreboard players operation #low {b} *= #c512 {b}
scoreboard players operation #low {b} /= #d{k} {b}
scoreboard players operation #low {b} *= #neg {b}
scoreboard players operation #high {b} *= #c512 {b}
scoreboard players operation #high {b} /= #d{k} {b}
scoreboard players operation #lo {b} > #low {b}
scoreboard players operation #hi {b} < #high {b}\n"
            ),
        );
        writeln!(
            sphere,
            "scoreboard players operation #tmp {b} = #x{k} {b}
scoreboard players operation #tmp {b} *= #d{k} {b}
scoreboard players operation #dot {b} += #tmp {b}
scoreboard players operation #tmp {b} = #d{k} {b}
scoreboard players operation #tmp {b} *= #d{k} {b}
scoreboard players operation #len {b} += #tmp {b}"
        )?;
        writeln!(
            inside,
            "scoreboard players operation #dif {b} = #x{k} {b}
scoreboard players operation #dif {b} *= #c512 {b}
scoreboard players operation #tmp {b} = #d{k} {b}
scoreboard players operation #tmp {b} *= #test {b}
scoreboard players operation #dif {b} -= #tmp {b}
execute unless score #dif {b} matches -131136..131136 run return 0
execute if score #dif {b} matches ..-1 run scoreboard players operation #dif {b} *= #neg {b}
scoreboard players add #dif {b} 64
scoreboard players operation #dif {b} /= #c128 {b}
scoreboard players operation #dif {b} *= #dif {b}
scoreboard players operation #sum {b} += #dif {b}
execute if score #sum {b} > #wide {b} run return 0"
        )?;
    }
    writeln!(slab, "scoreboard players operation #entry {b} = #lo {b}")?;
    function(files, ns, &format!("ccd/box/{n}"), &slab);
    writeln!(inside, "scoreboard players set #inside {b} 1")?;
    function(files, ns, "ccd/inside", &inside);
    if endpoint {
        writeln!(
            sphere,
            "scoreboard players set #test {b} 512
function {ns}:ccd/inside
execute if score #inside {b} matches 1 run scoreboard players set #entry {b} 512"
        )?;
    } else {
        writeln!(
            sphere,
            "scoreboard players set #test {b} 0
function {ns}:ccd/inside
execute if score #inside {b} matches 1 run return run scoreboard players set #entry {b} 0
execute if score #dot {b} matches ..0 run return 0
scoreboard players set #test {b} 512
execute if score #dot {b} < #len {b} run function {ns}:ccd/project
function {ns}:ccd/inside
execute if score #inside {b} matches 0 if score #test {b} matches 512 run return 0
execute if score #inside {b} matches 0 run scoreboard players add #test {b} 1
execute if score #inside {b} matches 0 run function {ns}:ccd/inside
execute if score #inside {b} matches 0 run return 0
scoreboard players set #lo {b} 0
scoreboard players operation #hi {b} = #test {b}
function {ns}:ccd/bisect
scoreboard players operation #entry {b} = #hi {b}"
        )?;
    }
    function(files, ns, &format!("ccd/sphere/{n}"), &sphere);
    let mut project = format!("scoreboard players set #test {b} 0\n");
    for bit in (0..9).rev() {
        writeln!(
            project,
            "scoreboard players operation #dot {b} *= #c2 {b}
execute if score #dot {b} >= #len {b} run scoreboard players add #test {b} {}
execute if score #dot {b} >= #len {b} run scoreboard players operation #dot {b} -= #len {b}",
            1 << bit
        )?;
    }
    function(files, ns, "ccd/project", &project);
    function(
        files,
        ns,
        "ccd/bisect",
        &format!(
            "scoreboard players operation #test {b} = #lo {b}
scoreboard players operation #test {b} += #hi {b}
scoreboard players operation #test {b} /= #c2 {b}
execute if score #test {b} = #lo {b} run return 0
function {ns}:ccd/inside
execute if score #inside {b} matches 1 run scoreboard players operation #hi {b} = #test {b}
execute if score #inside {b} matches 0 run scoreboard players operation #lo {b} = #test {b}
function {ns}:ccd/bisect\n"
        ),
    );
    Ok(())
}

/// All positions are relative to the same tick origin. Reconstruct an exact
/// impact with at most ten local offsets, only when an actual contact occurs.
pub(super) fn movement(files: &mut Files, ns: &str, n: usize, m: &Move) -> Result<String> {
    let b = format!("{ns}.b");
    let v = m.steps.last().unwrap().d;
    let [x, y, z] = v.map(num);
    let mut body = format!(
        "function {ns}:ccd/start
tp @s ^{x} ^{y} ^{z}
function {ns}:ccd/end
scoreboard players set #wallq {b} 513
scoreboard players set #until {b} 513\n"
    );
    for p in &m.steps {
        let [x, y, z] = p.d.map(num);
        writeln!(
            body,
            "scoreboard players set #sampleq {b} {}
execute if score #wallq {b} matches 513 positioned ^{x} ^{y} ^{z} run function {ns}:probe/{n}",
            p.q
        )?;
    }
    let mut place = format!(
        "tp @s ~ ~ ~
scoreboard players operation #bits {b} = #until {b}\n"
    );
    for k in (0..=9).rev() {
        let bit = 1 << k;
        let [x, y, z] = v.map(|a| num(a * bit as f64 / Q as f64));
        writeln!(
            place,
            "execute if score #bits {b} matches {bit}.. at @s run tp @s ^{x} ^{y} ^{z}
execute if score #bits {b} matches {bit}.. run scoreboard players remove #bits {b} {bit}"
        )?;
    }
    let id = &hash(place.as_bytes())[..16];
    function(files, ns, &format!("ccd/place/{id}"), &place);
    let resolve = format!("ccd/resolve/{n}/{id}");
    function(
        files,
        ns,
        &format!("ccd/pick/{n}"),
        &format!(
            "execute if score #picked {b} matches 1 run return 0
scoreboard players set #picked {b} 1
tag @s remove {ns}.pending
function {ns}:contact/{n}\n"
        ),
    );
    function(files,ns,&resolve,&format!("scoreboard players operation #until {b} = #soon {b}
function {ns}:ccd/place/{id}
scoreboard players set #picked {b} 0
execute at @s as @e[tag={ns}.pending] if score @s {ns}.toi = #soon {b} run function {ns}:ccd/pick/{n}
execute if score #stop {b} matches 1 run return 0
scoreboard players set #soon {b} 513
execute as @e[tag={ns}.pending] run scoreboard players operation #soon {b} < @s {ns}.toi
execute if score #soon {b} matches ..512 run function {ns}:{resolve}\n"));
    writeln!(body,"function {ns}:ccd/scan/{n}
execute if score #soon {b} matches ..512 run function {ns}:{resolve}
tag @e[tag={ns}.pending] remove {ns}.pending
execute if score #stop {b} matches 0 run scoreboard players operation #until {b} = #wallq {b}
execute if score #stop {b} matches 0 if score #wallq {b} matches ..512 if score #picked {b} matches 1 run function {ns}:ccd/place/{id}
execute if score #stop {b} matches 0 if score #wallq {b} matches ..512 at @s run function {ns}:impact/{n}
execute if score #stop {b} matches 0 run tp @s ^{x} ^{y} ^{z}")?;
    for &(p, q) in &m.trails {
        let [x, y, z] = p.map(num);
        writeln!(
            body,
            "execute if score #until {b} matches {}.. positioned ^{x} ^{y} ^{z} run function {ns}:event/{n}/trail",
            q + 1
        )?;
    }
    writeln!(body, "execute if score #stop {b} matches 1 run return 0")?;
    Ok(body)
}
// Use the sub-block position only for live slabs and stairs. Complex stairs
// deliberately keep a solid envelope, rather than creating invisible gaps.
pub(crate) fn terrain(files: &mut Files, ns: &str) -> Result<()> {
    let b = format!("{ns}.b");
    function(
        files,
        ns,
        "ccd/terrain",
        &format!(
            "scoreboard players set #solid {b} 1
execute if block ~ ~ ~ #minecraft:slabs summon minecraft:marker run function {ns}:ccd/partial
execute if block ~ ~ ~ #minecraft:stairs summon minecraft:marker run function {ns}:ccd/partial\n"
        ),
    );
    let mut p = format!("scoreboard players set #unit {b} 64\n");
    for k in 0..3 {
        writeln!(
            p,
            "execute store result score #frac{k} {b} run data get entity @s Pos[{k}] 64
scoreboard players operation #frac{k} {b} %= #unit {b}"
        )?;
    }
    for (half, y) in [("bottom", "32.."), ("top", "..31")] {
        writeln!(
            p,
            "execute if block ~ ~ ~ #minecraft:slabs[type={half}] if score #frac1 {b} matches {y} run scoreboard players set #solid {b} 0"
        )?;
        for (dir, k, hole) in [
            ("north", 2, "32.."),
            ("south", 2, "..31"),
            ("east", 0, "..31"),
            ("west", 0, "32.."),
        ] {
            writeln!(
                p,
                "execute if block ~ ~ ~ #minecraft:stairs[shape=straight,half={half},facing={dir}] if score #frac1 {b} matches {y} if score #frac{k} {b} matches {hole} run scoreboard players set #solid {b} 0"
            )?;
        }
    }
    p += "kill @s\n";
    function(files, ns, "ccd/partial", &p);
    Ok(())
}
