//! Sub-effects retain their cast until the last delayed frame. Child creation
//! is non-recursive. The dispatch loop visits the same topological order as
//! the preview and only allocates a marker after every admission check passes.
use super::*;
use crate::flight::chain::{Anchor, Facing, Node, Seek};

pub fn load(ns: &str, body: &mut String) -> Result<()> {
    for key in ["made", "order", "prev", "goal"] {
        writeln!(body, "scoreboard objectives add {ns}.{key} dummy")?;
    }
    writeln!(
        body,
        "scoreboard players set #step {ns}.b 37\nscoreboard players set #mod {ns}.b 100"
    )?;
    Ok(())
}
pub fn reset(ns: &str, body: &mut String) -> Result<()> {
    for key in [
        "children", "ended", "blocked", "skipped", "chpeak", "born", "impacts", "chlost",
    ] {
        writeln!(body, "scoreboard players set #{key} {ns}.b 0")?;
    }
    Ok(())
}
pub fn begin(ns: &str, body: &mut String) -> Result<()> {
    let b = format!("{ns}.b");
    writeln!(
        body,
        "scoreboard players set #batch {b} 0
scoreboard players set #pending {b} 0
execute as @e[tag={ns}.fx] run scoreboard players add #pending {b} 1
execute as @e[tag={ns}.hold,tag=!{ns}.pause] run function {ns}:fx/wait"
    )?;
    Ok(())
}
pub fn retention(files: &mut Files, ns: &str, n: usize, movement: &str) -> Result<()> {
    function(
        files,
        ns,
        &format!("fx/hold/{n}"),
        &format!("tag @s remove {ns}.u{n}\ntag @s add {ns}.hold\ntag @s add {ns}.h{n}\n"),
    );
    function(
        files,
        ns,
        &format!("fx/advance/{n}"),
        &format!("{movement}scoreboard players add @s {ns}.t 1\n"),
    );
    Ok(())
}
pub fn compile(
    files: &mut Files,
    ns: &str,
    doc: &Flight,
    tree: &Tree,
    dispatch: &mut String,
) -> Result<()> {
    let b = format!("{ns}.b");
    function(
        files,
        ns,
        "fx/caster",
        &format!(
            "tag @s add {ns}.child
tag @s add {ns}.owned
scoreboard players operation @s {ns}.ref = #creating {b}
execute store result score #newsrc {b} run function {ns}:identify
"
        ),
    );
    // A selector fans out before its child functions run. Recheck the
    // latch in each invocation, or later candidates overwrite the nearest.
    function(
        files,
        ns,
        "fx/nearest",
        &format!(
            "execute if score #pick {b} matches 0 store result score #pick {b} run function {ns}:identify\n"
        ),
    );
    let mut wait = format!("scoreboard players operation #ship {b} = @s {ns}.id\n");
    for n in 1..=doc.shots.len() {
        writeln!(
            wait,
            "execute if entity @s[tag={ns}.h{n}] run function {ns}:fx/advance/{n}"
        )?;
    }
    function(files, ns, "fx/wait", &wait);
    function(
        files,
        ns,
        "fx/clean",
        &format!(
            "scoreboard players operation #ship {b} = @s {ns}.id
scoreboard players set #keep {b} 0
execute as @e[tag={ns}.fx] if score @s {ns}.ref = #ship {b} run scoreboard players set #keep {b} 1
execute if score #keep {b} matches 0 run function {ns}:retire
"
        ),
    );
    function(
        files,
        ns,
        "fx/close",
        &format!(
            "scoreboard players add #ended {b} 1
scoreboard players remove #pending {b} 1
kill @s
"
        ),
    );
    for (i, node) in tree.nodes.iter().enumerate() {
        admit(files, ns, i, node, doc)?;
        if node.depth > doc.chain.depth {
            continue;
        }
        writeln!(
            dispatch,
            "execute as @e[tag={ns}.fx{i},tag=!{ns}.pause] at @s run function {ns}:fx/{i}/tick"
        )?;
        animate(files, ns, i, node, tree, &doc.shots[node.slot])?;
    }
    writeln!(
        dispatch,
        "execute as @e[tag={ns}.hold,tag=!{ns}.pause] run function {ns}:fx/clean
scoreboard players operation #born {b} > #batch {b}"
    )?;
    Ok(())
}

pub fn fire(
    files: &mut Files,
    ns: &str,
    s: &Shot,
    n: usize,
    event: Event,
    tree: &Tree,
    body: &mut String,
) -> Result<()> {
    let b = format!("{ns}.b");
    let edges: Vec<_> = tree.edges(n - 1, None, event).collect();
    if edges.is_empty() {
        return Ok(());
    }
    let root = format!("@e[tag={ns}.current,limit=1]");
    writeln!(body, "scoreboard players set #prev {b} 0")?;
    if event == Event::Hit {
        writeln!(
            body,
            "execute store result score #dest {b} run function {ns}:identify"
        )?;
    } else if s.motion == Motion::Homing {
        writeln!(
            body,
            "scoreboard players operation #dest {b} = {root} {ns}.dst"
        )?;
    } else {
        writeln!(body, "scoreboard players set #dest {b} 0")?;
    }
    let mut incoming = String::new();
    for (i, node) in edges {
        let call = format!("function {ns}:fx/{i}/request");
        match node.edge.facing {
            Facing::Incoming if s.motion != Motion::Homing => writeln!(incoming, "{call}")?,
            Facing::Normal => writeln!(body, "function {ns}:fx/{i}/normal")?,
            _ => writeln!(body, "{call}")?,
        }
    }
    if !incoming.is_empty() {
        let name = format!("fx/incoming/{n}/{}", event.key());
        function(files, ns, &name, &incoming);
        let mut phases = Vec::<(u32, u32, String)>::new();
        for t in 0..s.ticks {
            let [x, y, z] = s.delta(t).map(num);
            let facing = format!("facing ^{x} ^{y} ^{z}");
            if let Some(last) = phases.last_mut()
                && last.2 == facing
            {
                last.1 = t;
            } else {
                phases.push((t, t, facing));
            }
        }
        for (a, z, rotation) in phases {
            writeln!(
                body,
                "execute if score #age {b} matches {a}..{z} {rotation} run function {ns}:{name}"
            )?;
        }
    }
    Ok(())
}

fn admit(files: &mut Files, ns: &str, i: usize, node: &Node, doc: &Flight) -> Result<()> {
    let b = format!("{ns}.b");
    let c = &doc.chain;
    let l = &node.edge;
    let path = format!("fx/{i}");
    let root = format!("@e[tag={ns}.current,limit=1]");
    let mut request = String::new();
    for rep in 0..l.repeat {
        writeln!(
            request,
            "scoreboard players set #delay {b} -{}\nscoreboard players set #salt {b} {}\nfunction {ns}:{path}/guard",
            l.delay + rep * l.gap,
            Tree::salt(i, rep, c.seed)
        )?;
    }
    function(files, ns, &format!("{path}/request"), &request);
    if l.facing == Facing::Normal {
        // Mock surfaces are exact. For full blocks pick an exposed axis face.
        let mut normal=format!("execute store result score #coord {b} run data get entity @s Pos[1] 64\nexecute unless entity @e[tag={ns}.current,tag={ns}.real] if score #coord {b} < {root} {ns}.floor rotated 0 -90 run return run function {ns}:{path}/request
execute unless entity @e[tag={ns}.current,tag={ns}.real] rotated 180 0 run return run function {ns}:{path}/request\n");
        for (pos, rot) in [
            ("~ ~ ~-1", "180 0"),
            ("~ ~ ~1", "0 0"),
            ("~-1 ~ ~", "90 0"),
            ("~1 ~ ~", "-90 0"),
            ("~ ~1 ~", "0 -90"),
            ("~ ~-1 ~", "0 90"),
        ] {
            writeln!(
                normal,
                "execute if block {pos} #{ns}:pass rotated {rot} run return run function {ns}:{path}/request"
            )?;
        }
        writeln!(
            normal,
            "execute rotated 0 -90 run function {ns}:{path}/request"
        )?;
        function(files, ns, &format!("{path}/normal"), &normal);
    }
    let mut body = format!("scoreboard players add {root} {ns}.order 1\n");
    if l.chance < 100 {
        writeln!(
            body,
            "scoreboard players operation #roll {b} = {root} {ns}.order
scoreboard players operation #roll {b} *= #step {b}
scoreboard players operation #roll {b} += #salt {b}
execute if entity @e[tag={ns}.current,tag={ns}.real] run scoreboard players operation #roll {b} += #ship {b}
scoreboard players operation #roll {b} %= #mod {b}
execute if score #roll {b} matches {}.. run return run scoreboard players add #skipped {b} 1",
            l.chance
        )?;
    }
    if node.depth > c.depth {
        writeln!(body, "scoreboard players add #blocked {b} 1")?;
    } else {
        let rotate = if l.facing == Facing::World {
            "rotated 0 0 "
        } else {
            ""
        };
        writeln!(body,"execute if score #batch {b} matches {}.. run return run scoreboard players add #blocked {b} 1
execute if score #pending {b} matches {}.. run return run scoreboard players add #blocked {b} 1
execute if score {root} {ns}.made matches {}.. run return run scoreboard players add #blocked {b} 1
execute {rotate}summon minecraft:marker run function {ns}:{path}/open",c.per_tick,c.pending,c.per_cast)?;
        function(
            files,
            ns,
            &format!("{path}/open"),
            &format!(
                "scoreboard players add {root} {ns}.made 1
scoreboard players add #batch {b} 1
scoreboard players add #pending {b} 1
scoreboard players add #children {b} 1
scoreboard players operation #chpeak {b} > #pending {b}
tag @s add {ns}.owned
tag @s add {ns}.child
tag @s add {ns}.fx
tag @s add {ns}.fx{i}
execute if entity @e[tag={ns}.current,tag={ns}.real] run tag @s add {ns}.real
scoreboard players operation @s {ns}.ref = #ship {b}
scoreboard players operation @s {ns}.t = #delay {b}
scoreboard players operation @s {ns}.src = #caster {b}
scoreboard players operation @s {ns}.dst = #dest {b}
scoreboard players operation @s {ns}.prev = #prev {b}
tp @s ~ ~ ~ ~{} ~{}
",
                num(l.yaw),
                num(l.pitch)
            ),
        );
    }
    function(files, ns, &format!("{path}/guard"), &body);
    Ok(())
}

fn animate(
    files: &mut Files,
    ns: &str,
    i: usize,
    node: &Node,
    tree: &Tree,
    shot: &Shot,
) -> Result<()> {
    let b = format!("{ns}.b");
    let path = format!("fx/{i}");
    let last = node.duration - 1;
    function(files,ns,&format!("{path}/tick"),&format!("execute if score @s {ns}.t matches ..-1 run return run scoreboard players add @s {ns}.t 1
scoreboard players operation #ship {b} = @s {ns}.ref
scoreboard players operation #caster {b} = @s {ns}.src
scoreboard players operation #dest {b} = @s {ns}.dst
scoreboard players operation #prev {b} = @s {ns}.prev
execute as @e[tag={ns}.unit] if score @s {ns}.id = #ship {b} run tag @s add {ns}.current
execute unless entity @e[tag={ns}.current] run return run function {ns}:fx/close
function {ns}:{path}/play
tag @e[tag={ns}.current] remove {ns}.current
"));
    for event in [Event::End, Event::Hit, Event::Block, Event::Lost] {
        let mut done = String::new();
        if event == Event::Lost {
            writeln!(done, "scoreboard players add #chlost {b} 1")?;
        }
        if matches!(event, Event::Hit | Event::Block) {
            writeln!(done, "scoreboard players add #impacts {b} 1")?;
        }
        for (j, child) in tree.edges(node.slot, Some(i), event) {
            let next = if child.edge.facing == Facing::Normal {
                "normal"
            } else {
                "request"
            };
            writeln!(done, "function {ns}:fx/{j}/{next}")?;
        }
        writeln!(done, "function {ns}:fx/close")?;
        function(files, ns, &format!("{path}/{}", event.key()), &done);
    }
    let mut tick = String::new();
    if node.edge.anchor != Anchor::Contact {
        let key = if node.edge.anchor == Anchor::Caster {
            "caster"
        } else {
            "dest"
        };
        let at_start = if node.seek.is_some() {
            format!("if score @s {ns}.t matches 0 ")
        } else {
            String::new()
        };
        writeln!(tick,"execute {at_start}positioned ~ ~-1 ~ as @e[distance=..64,scores={{{ns}.bind=1..}}] if score @s {ns}.bind = #{key} {b} run tag @s add {ns}.pin
execute {at_start}unless entity @e[tag={ns}.pin] run return run function {ns}:{path}/lost
execute positioned as @e[tag={ns}.pin,limit=1] run tp @s ~ ~1 ~
tag @e[tag={ns}.pin] remove {ns}.pin")?;
    }
    let mut draw = String::new();
    for (t, sites) in node.frames.iter().enumerate() {
        if sites.is_empty() {
            continue;
        }
        let count = sites.len();
        let ask: u32 = sites.iter().map(|p| p.dust.count.max(1)).sum();
        let mut lines=format!("execute unless score #free {b} matches {count}.. run return run scoreboard players add #dropped {b} {count}
scoreboard players remove #free {b} {count}
scoreboard players add #used {b} {count}
scoreboard players add #ask {b} {ask}\n");
        for site in sites {
            let mut s = site.clone();
            let [x, y, z] = s.position.map(num);
            s.position = [0.; 3];
            write!(
                lines,
                "execute positioned ^{x} ^{y} ^{z} run {}",
                particle(&s)
            )?;
        }
        let frame = format!("fx/paint/{}", &hash(lines.as_bytes())[..16]);
        function(files, ns, &frame, &lines);
        let when = if node.seek.is_some() {
            String::new()
        } else {
            format!("if score @s {ns}.t matches {t} ")
        };
        writeln!(draw, "execute {when}at @s run function {ns}:{frame}")?;
    }
    if let Some(mode) = node.seek {
        bolt(files, ns, &path, mode, node, shot, &mut tick)?;
    }
    tick.push_str(&draw);
    if node.seek.is_some() {
        writeln!(tick,"execute if score #wallhit {b} matches 1 at @s run return run function {ns}:{path}/block
execute if score #touch {b} matches 1 at @s run return run function {ns}:{path}/hit")?;
    }
    writeln!(
        tick,
        "execute if score @s {ns}.t matches {last}.. at @s run return run function {ns}:{path}/end
scoreboard players add @s {ns}.t 1"
    )?;
    function(files, ns, &format!("{path}/play"), &tick);
    Ok(())
}

fn bolt(
    files: &mut Files,
    ns: &str,
    path: &str,
    mode: Seek,
    node: &Node,
    shot: &Shot,
    tick: &mut String,
) -> Result<()> {
    let b = format!("{ns}.b");
    let speed = num(node.speed);
    let root = format!("@e[tag={ns}.current,limit=1]");
    writeln!(
        tick,
        "scoreboard players set #wallhit {b} 0
scoreboard players set #touch {b} 0"
    )?;
    if matches!(mode, Seek::Forward | Seek::Next) {
        let r = if mode == Seek::Next { "12" } else { "0.5" };
        function(files,ns,&format!("{path}/find"),&format!("scoreboard players set #pick {b} 0
execute if entity @s[tag={ns}.real] positioned ~ ~-1 ~ as @e[tag={ns}.hurt,tag=!{ns}.owned,distance=..{r},sort=nearest] if score #pick {b} matches 0 unless score @s {ns}.bind = #caster {b} unless score @s {ns}.bind = #dest {b} unless score @s {ns}.bind = #prev {b} run function {ns}:fx/nearest
execute unless entity @s[tag={ns}.real] positioned ~ ~-1 ~ as @e[tag={ns}.dummy,distance=..{r},sort=nearest] if score #pick {b} matches 0 if score @s {ns}.ref = #ship {b} unless score @s {ns}.bind = #dest {b} unless score @s {ns}.bind = #prev {b} run function {ns}:fx/nearest
scoreboard players operation @s {ns}.goal = #pick {b}
"));
    }
    if mode == Seek::Forward {
        writeln!(
            tick,
            "execute at @s run tp @s ^ ^ ^{speed}
execute at @s run function {ns}:{path}/find
execute if score @s {ns}.goal matches 1.. run scoreboard players set #touch {b} 1"
        )?;
    } else {
        match mode {
            Seek::Next => writeln!(
                tick,
                "execute if score @s {ns}.t matches 0 at @s run function {ns}:{path}/find"
            )?,
            Seek::Target => writeln!(
                tick,
                "scoreboard players operation @s {ns}.goal = #dest {b}"
            )?,
            Seek::Caster => writeln!(
                tick,
                "scoreboard players operation @s {ns}.goal = #caster {b}"
            )?,
            _ => unreachable!(),
        }
        writeln!(tick,"scoreboard players operation #aim {b} = @s {ns}.goal
execute at @s positioned ~ ~-1 ~ as @e[distance=..64,scores={{{ns}.bind=1..}}] if score @s {ns}.bind = #aim {b} run tag @s add {ns}.goal
execute unless entity @e[tag={ns}.goal] run return run function {ns}:{path}/lost
execute at @s positioned ~ ~-1 ~ facing entity @e[tag={ns}.goal,limit=1] feet positioned ~ ~1 ~ run tp @s ~ ~ ~ ~ ~
execute at @s positioned ~ ~-1 ~ if entity @e[tag={ns}.goal,distance=..{}] run scoreboard players set #touch {b} 1
execute if score #touch {b} matches 1 positioned as @e[tag={ns}.goal,limit=1] run tp @s ~ ~1 ~
execute if score #touch {b} matches 0 at @s run tp @s ^ ^ ^{speed}
tag @e[tag={ns}.goal] remove {ns}.goal",num(node.speed+1e-6))?;
    }
    if shot.blocks {
        writeln!(tick,"execute if entity @s[tag={ns}.real] at @s unless block ~ ~ ~ #{ns}:pass run scoreboard players set #wallhit {b} 1
execute unless entity @s[tag={ns}.real] store result score #coord {b} run data get entity @s Pos[1] 64
execute unless entity @s[tag={ns}.real] if score #coord {b} < {root} {ns}.floor run scoreboard players set #wallhit {b} 1")?;
        if shot.wall.is_some() {
            writeln!(tick,"execute unless entity @s[tag={ns}.real] store result score #coord {b} run data get entity @s Pos[2] 64
execute unless entity @s[tag={ns}.real] if score #coord {b} >= {root} {ns}.wall run scoreboard players set #wallhit {b} 1")?;
        }
    }
    writeln!(tick,"execute if score #wallhit {b} matches 0 if score #touch {b} matches 1 run scoreboard players operation #prev {b} = #dest {b}
execute if score #wallhit {b} matches 0 if score #touch {b} matches 1 run scoreboard players operation #dest {b} = @s {ns}.goal")?;
    Ok(())
}
