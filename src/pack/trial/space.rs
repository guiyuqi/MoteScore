//! Practice tests against the captured half-open boxes, game against live blocks.
//! No setblock/fill or prerecorded outcomes are emitted in either mode.
use super::*;
use crate::trial::{
    field::Field,
    space::{Bind, Source, Turn},
};

pub(super) fn shared(f: &mut Files, h: &str, field: &Field, capture: bool) -> Result<()> {
    let b = format!("{h}.b");
    let mut point =
        format!("scoreboard players add #samples {b} 1\nscoreboard players set #solid {b} 0\n");
    if capture {
        if field.space.obstacles.iter().any(|v| v.solid) {
            point += &format!("execute summon minecraft:marker run function {h}:space/test\n");
            let mut test = String::new();
            // The instance origin is the only translation applied to the boxes.
            for j in 0..3 {
                writeln!(
                    test,
                    "execute store result score #v{j} {b} run data get entity @s Pos[{j}] 64\nscoreboard players operation #v{j} {b} -= #base{j} {b}"
                )?;
            }
            for (i, o) in field
                .space
                .obstacles
                .iter()
                .enumerate()
                .filter(|(_, v)| v.solid)
            {
                for (lo, hi) in o.parts() {
                    write!(test, "execute")?;
                    for j in 0..3 {
                        write!(
                            test,
                            " if score #v{j} {b} matches {}..{}",
                            (lo[j] * 64.) as i32,
                            (hi[j] * 64.) as i32 - 1
                        )?;
                    }
                    writeln!(test, " run scoreboard players set #solid {b} {}", i + 1)?;
                }
            }
            test += "kill @s\n";
            function(f, h, "space/test", &test);
        }
    } else {
        crate::pack::flight::ccd::terrain(f, h)?;
        f.insert(format!("data/{h}/tags/block/pass.json"),pretty(json!({"values":["minecraft:air","minecraft:cave_air","minecraft:void_air","minecraft:water"]})));
        writeln!(
            point,
            "execute unless block ~ ~ ~ #{h}:pass run function {h}:ccd/terrain"
        )?;
    }
    function(f, h, "space/point", &point);
    function(
        f,
        h,
        "space/sight",
        &format!(
            "scoreboard players set #steps {b} 256
scoreboard players set #solid {b} 0
execute facing entity @s feet run function {h}:space/ray\n"
        ),
    );
    function(
        f,
        h,
        "space/ray",
        &format!(
            "execute if entity @s[distance=..0.25] run return 0
execute if score #steps {b} matches ..0 run return 0
scoreboard players remove #steps {b} 1
execute positioned ^ ^ ^0.25 positioned ~ ~1 ~ run function {h}:space/point
execute if score #solid {b} matches 0 positioned ^ ^ ^0.25 run function {h}:space/ray\n"
        ),
    );
    let mut ground = String::new();
    for n in 0..=8 {
        writeln!(
            ground,
            "execute align y positioned ~ ~-{} ~ run function {h}:space/point\nexecute if score #solid {b} matches 1.. align y run return run tp @s ~ ~-{} ~",
            n + 1,
            n
        )?;
    }
    function(f, h, "space/ground", &ground);
    Ok(())
}
pub(super) fn props(init: &mut String, h: &str, field: &Field) -> Result<()> {
    let b = format!("{h}.b");
    for j in 0..3 {
        writeln!(
            init,
            "execute store result score #base{j} {b} run data get entity @s Pos[{j}] 64"
        )?;
    }
    for o in &field.space.obstacles {
        for (lo, hi) in o.parts() {
            let [x, y, z] = lo;
            let [u, v, w] = [0, 1, 2].map(|i| hi[i] - lo[i]);
            let block = if o.solid {
                "polished_deepslate"
            } else {
                "cyan_stained_glass"
            };
            writeln!(
                init,
                r#"summon minecraft:block_display ~{x} ~{y} ~{z} {{Tags:["{h}.prop"],block_state:{{Name:"minecraft:{block}"}},transformation:{{translation:[0f,0f,0f],scale:[{u}f,{v}f,{w}f],left_rotation:[0f,0f,0f,1f],right_rotation:[0f,0f,0f,1f]}}}}"#
            )?;
        }
    }
    Ok(())
}

// Each note already owns an event position and caster/target IDs. Resolve
// them at execution time, then refresh the command context after teleport.
pub(super) fn bind(f: &mut Files, h: &str, s: &str, i: usize, k: Bind) -> Result<()> {
    let b = format!("{s}.b");
    let tick = body(f, s, &format!("skill/tick/{i}"))?;
    let start = format!("execute if score @s {s}.t matches 0 run function {s}:skill/start/{i}");
    let tail = tick.split_off(tick.find(&start).context("缺少轨道起点")?);
    let lock = if k.source == Source::Event {
        Some(0)
    } else {
        k.lock
    };
    let gate = lock.map_or(String::new(), |n| {
        format!(" if score @s {s}.t matches ..{n}")
    });
    writeln!(
        tick,
        "execute{gate} run function {s}:space/bind/{i}\nexecute at @s run function {s}:space/emit/{i}"
    )?;
    function(f, s, &format!("space/emit/{i}"), &tail);
    let owner = |id: &str| {
        format!("as @e[tag=!{h}.gone,scores={{{s}.bind=1..}}] if score @s {s}.bind = #{id} {b} ")
    };
    let source = match k.source {
        Source::Projectile => format!("as @e[tag={s}.head] if score @s {s}.parent = #parent {b} "),
        Source::Start => format!("as @e[tag={s}.cast] if score @s {s}.id = #cast {b} "),
        Source::Caster => owner("caster"),
        Source::Target => owner("target"),
        Source::Victim => owner("victim"),
        Source::Event => String::new(),
    };
    let turn = match k.turn {
        Turn::Caster => owner("caster"),
        Turn::Target => owner("target"),
        _ => String::new(),
    };
    let rotation = if k.turn == Turn::World {
        "rotated 0 0".into()
    } else {
        format!("rotated as @e[tag={s}.angle,limit=1] rotated ~ 0")
    };
    let [x, y, z] = k.offset.map(num);
    let mut script = format!(
        "execute {source}run tag @s add {s}.pivot
execute {turn}run tag @s add {s}.angle
execute positioned as @e[tag={s}.pivot,limit=1] {rotation} run tp @s ^{x} ^{y} ^{z} ~ 0
tag @e[tag={s}.pivot] remove {s}.pivot
tag @e[tag={s}.angle] remove {s}.angle\n"
    );
    if k.ground {
        writeln!(script, "execute at @s run function {h}:space/ground")?;
    }
    function(f, s, &format!("space/bind/{i}"), &script);
    Ok(())
}

pub(super) fn projectile_head(f: &mut Files, s: &str, n: usize) -> Result<()> {
    let b = format!("{s}.b");
    // A marker lives until cast cleanup so delayed children see the final
    // contact. It is keyed by the unique launching note, not by skill ID.
    writeln!(
        body(f, s, &format!("start/{n}"))?,
        "scoreboard players operation @s {s}.parent = #parent {b}\nexecute at @s summon minecraft:marker run function {s}:space/head"
    )?;
    function(
        f,
        s,
        "space/head",
        &format!(
            "tag @s add {s}.head
tag @s add {s}.note
tag @s add {s}.owned
scoreboard players operation @s {s}.ref = #owner {b}
scoreboard players operation @s {s}.parent = #parent {b}\n"
        ),
    );
    before(
        body(f, s, &format!("step/{n}"))?,
        &format!("tag @s remove {s}.current"),
        &format!(
            "scoreboard players operation #head {b} = @s {s}.parent
execute at @s as @e[tag={s}.head] if score @s {s}.parent = #head {b} run tp @s ~ ~ ~\n"
        ),
    )?;
    Ok(())
}
