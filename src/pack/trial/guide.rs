//! Project only points admitted by the quality allocator. The probe allowance
//! belongs to rendering. Gameplay rays never consume it or read its state.
use super::*;
use crate::skill::{
    Action, Plan as Program,
    warning::{PROBES, Surface},
};
pub(super) fn shared(f: &mut Files, h: &str) -> Result<()> {
    let b = format!("{h}.b");
    let mut probe = format!(
        "execute if score #fuel {b} matches ..0 run return run function {h}:guide/exhausted
scoreboard players remove #fuel {b} 1
scoreboard players add #wprobes {b} 1
function {h}:space/point\n"
    );
    function(f, h, "guide/point", &probe);
    function(
        f,
        h,
        "guide/exhausted",
        &format!("scoreboard players set #overflow {b} 1\nscoreboard players set #solid {b} 1\n"),
    );
    let ray = body(f, h, "space/ray")?
        .replace(":space/point", ":guide/point")
        .replace(":space/ray", ":guide/ray");
    function(f, h, "guide/ray", &ray);
    let sight = body(f, h, "space/sight")?.replace(":space/ray", ":guide/ray");
    function(f, h, "guide/sight", &sight);
    probe.clear();
    for j in 0..=10 {
        writeln!(
            probe,
            "execute align y positioned ~ ~{} ~ run function {h}:guide/point\nexecute if score #solid {b} matches 1.. run return {}",
            1 - j,
            j + 1
        )?;
    }
    probe += "return 0\n";
    function(f, h, "guide/level", &probe);
    body(f, h, "dispatch")?.insert_str(0, &format!("scoreboard players set #fuel {b} {PROBES}\n"));
    Ok(())
}

pub(super) fn install(
    f: &mut Files,
    h: &str,
    s: &str,
    p: &Program,
    i: usize,
    cover: bool,
) -> Result<()> {
    let Action::Warning(w) = &p.doc.tracks[i].action else {
        return Ok(());
    };
    let b = format!("{h}.b");
    let z = p.doc.area(&w.area)?;
    let offset = num(z.offset_y);
    let skip = format!(
        "scoreboard players remove #used {s}.b 1
scoreboard players remove #ask {s}.b 1
scoreboard players add #wclip {b} 1
execute if score #overflow {b} matches 1 run scoreboard players add #wspill {b} 1\n"
    );
    function(f, s, "guide/skip", &skip);
    for point in p.visuals[&i].iter().flatten() {
        let id = super::super::skill::guide_key(i, point);
        let [x, _, zpos] = point.position.map(num);
        let at = format!("positioned ^{x} ^ ^{zpos}");
        let mut dot = point.clone();
        dot.position = [0., w.lift, 0.];
        let mut paint = String::new();
        let core = point.emitter == "boundary";
        if cover {
            // Stand at the source, face the projected point, and use the
            // exact same 0.25-block ray as this zone's hit test.
            writeln!(
                paint,
                "execute positioned as @e[tag={s}.worigin,limit=1] positioned ~ ~{offset} ~ run function {h}:guide/sight"
            )?;
        } else {
            writeln!(paint, "scoreboard players set #solid {b} 0")?;
        }
        writeln!(
            paint,
            "execute if score #solid {b} matches 1.. run function {s}:guide/skip
execute if score #solid {b} matches 0 run scoreboard players add #wsent {b} 1"
        )?;
        if core {
            writeln!(
                paint,
                "execute if score #solid {b} matches 0 run scoreboard players add #wedge {b} 1"
            )?;
        }
        writeln!(
            paint,
            "execute if score #solid {b} matches 0 run {}",
            particle(&dot).trim()
        )?;
        if cover {
            paint += "kill @s\n";
        }
        let draw = format!("guide/draw/{}", &hash(paint.as_bytes())[..16]);
        function(f, s, &draw, &paint);
        let mark = if cover {
            "summon minecraft:marker "
        } else {
            ""
        };
        let mut start = format!("scoreboard players set #overflow {b} 0\n");
        if cover {
            writeln!(start, "tag @s add {s}.worigin")?;
        }
        let mut point_fn = String::new();
        if w.surface != Surface::Plane {
            // Minecraft local ^ axes can leave an integer face a few
            // millionths below the voxel. Nudge the lookup only, not the
            // particle, ray, or hit centre.
            writeln!(point_fn,"execute positioned ~0.000001 ~ ~0.000001 store result score #layer {b} run function {h}:guide/level
execute if score #overflow {b} matches 1 run return run function {s}:guide/skip")?;
            for n in 1i32..=11 {
                let layer = n - 3;
                let pos = if layer.abs() as f64 > z.height {
                    format!("run function {s}:guide/skip")
                } else {
                    let y = num(-layer as f64
                        + if layer != 0 && w.surface == Surface::Ledge {
                            0.28
                        } else {
                            0.
                        });
                    format!("align y positioned ~ ~{y} ~ {mark}run function {s}:{draw}")
                };
                writeln!(
                    point_fn,
                    "execute if score #layer {b} matches {n} run return run execute {pos}"
                )?;
            }
        }
        writeln!(point_fn, "execute {mark}run function {s}:{draw}")?;
        let route = format!("guide/place/{}", &hash(point_fn.as_bytes())[..16]);
        function(f, s, &route, &point_fn);
        if w.surface == Surface::Center {
            writeln!(
                start,
                "execute positioned ~ ~{offset} ~ store result score #layer {b} run function {h}:guide/level"
            )?;
            // Query at the centre, then move along local X/Z.
            let center = point_fn.lines().skip(1).collect::<Vec<_>>().join("\n");
            let key = format!("guide/center/{}", &hash(center.as_bytes())[..16]);
            function(f, s, &key, &center);
            writeln!(
                start,
                "execute positioned ~ ~{offset} ~ {at} run function {s}:{key}"
            )?;
        } else {
            writeln!(
                start,
                "execute positioned ~ ~{offset} ~ {at} run function {s}:{route}"
            )?;
        }
        if cover {
            writeln!(start, "tag @s remove {s}.worigin")?;
        }
        function(f, s, &id, &start);
    }
    Ok(())
}
