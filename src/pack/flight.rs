//! Flight runtime. One moving marker per projectile. A shared probe tests
//! each swept segment, and only actual contacts invoke gameplay functions.
pub(super) mod chain;
use super::*;
use crate::flight::chain::Tree;
use crate::flight::{Event, Flight, Motion, Plan, Shot, Target};

const COUNTERS: &[&str] = &[
    "starts",
    "done",
    "max",
    "peak",
    "maxreq",
    "total",
    "events",
    "q0",
    "q1",
    "q2",
    "q3",
    "q4",
    "hits",
    "walls",
    "lost",
    "expired",
    "probes",
    "candidates",
    "dropped",
    "work",
    "peakops",
    "scans",
    "objects",
    "blocktest",
];

impl Flight {
    pub fn compile(&self, ns: &str) -> Result<Artifact> {
        namespace(ns)?;
        let plans = self.plans()?;
        let tree = Tree::build(self)?;
        let linked = !tree.nodes.is_empty();
        let run = self.evaluate(&plans, &tree)?;
        let mut stats = run.stats;
        let (mut files, init, reset_if) = base(ns, &self.label, linked, false)?;
        let b = format!("{ns}.b");
        let period = self.period();
        let duration = period * self.rounds;
        let mut launch = format!("scoreboard players operation #owner {b} = @s {ns}.id\n");
        let mut dispatch = format!(
            "execute unless entity @e[tag={ns}.actor] run return 0
scoreboard players set #ops {b} 0
scoreboard players set #used {b} 0
scoreboard players set #ask {b} 0
scoreboard players set #active {b} 0
scoreboard players set #obj {b} 0
scoreboard players set #quota {b} 2147483647
scoreboard players set #free {b} {}
execute as @e[tag={ns}.instance,tag=!{ns}.pause,scores={{{ns}.wave=0}}] at @s run function {ns}:wave
execute as @e[tag={ns}.owned] run scoreboard players add #obj {b} 1
",
            self.budget
        );
        if linked {
            chain::begin(ns, &mut dispatch)?;
        }
        for (idx, (s, p)) in self.shots.iter().zip(&plans).enumerate() {
            let n = idx + 1;
            let [x, y, z] = s.offset.map(num);
            writeln!(
                launch,
                "execute positioned ~{x} ~{y} ~{z} summon minecraft:marker run function {ns}:mock/{n}"
            )?;
            writeln!(
                dispatch,
                "execute as @e[tag={ns}.u{n},tag=!{ns}.pause] at @s run function {ns}:step/{n}"
            )?;
            lane(&mut files, ns, n, s, p, (&init, &reset_if, false), &tree)?;
        }
        if linked {
            chain::compile(&mut files, ns, self, &tree, &mut dispatch)?;
        }
        function(&mut files, ns, "wave", &launch);
        function(
            &mut files,
            ns,
            "advance",
            &format!(
                "scoreboard players add @s {ns}.t 1
scoreboard players add @s {ns}.wave 1
execute if score @s {ns}.wave matches {period}.. run scoreboard players set @s {ns}.wave 0
execute if score @s {ns}.t matches {duration}.. run kill @s
"
            ),
        );
        writeln!(
            dispatch,
            "execute as @e[tag={ns}.instance,tag=!{ns}.pause] run function {ns}:advance
scoreboard players operation #peak {b} > #used {b}
scoreboard players operation #total {b} += #used {b}
scoreboard players operation #max {b} > #active {b}
scoreboard players operation #maxreq {b} > #ask {b}
scoreboard players operation #peakops {b} > #ops {b}
scoreboard players operation #work {b} += #ops {b}
scoreboard players operation #objects {b} > #obj {b}"
        )?;
        function(&mut files, ns, "dispatch", &dispatch);
        for (cmd, mut action) in [
            ("pause", format!("tag @s add {ns}.pause")),
            ("resume", format!("tag @s remove {ns}.pause")),
            ("kill", format!("function {ns}:retire")),
        ] {
            if linked && cmd != "kill" {
                let body = format!(
                    "{action}\nscoreboard players operation #ship {b} = @s {ns}.id\nexecute as @e[tag={ns}.fx] if score @s {ns}.ref = #ship {b} run {action}\n"
                );
                function(&mut files, ns, &format!("fx/{cmd}"), &body);
                action = format!("function {ns}:fx/{cmd}");
            }
            function(
                &mut files,
                ns,
                cmd,
                &format!(
                    "$scoreboard players set #which {b} $(id)
execute unless score #which {b} matches 1.. run return fail
execute as @e[tag={ns}.unit] if score @s {ns}.ref = #which {b} run {action}
execute as @e[tag={ns}.actor] if score @s {ns}.id = #which {b} run {action}
"
                ),
            );
        }
        let lines = meter(&mut files, ns)?;
        stats["battle"] = json!({"version":1,"mode":"dynamic","flight":true,"rounds":self.rounds,"commands":self.budget});
        if linked {
            stats["battle"]["chain"] = json!(true);
        }
        stats["runtime_function_lines"] = json!(lines);
        let outputs: BTreeMap<_, _> = files.iter().map(|(k, v)| (k, hash(v.as_bytes()))).collect();
        files.insert(MANIFEST.into(),pretty(json!({"generator":GENERATOR,"compiler_version":env!("CARGO_PKG_VERSION"),
           "backend":"scene","namespace":ns,"id":self.id,"minecraft_version":"1.21.8","pack_format":81,"duration_ticks":duration,
           "loop":false,"flight_sha256":hash(&serde_json::to_vec(self)?),"stats":stats,"outputs":outputs})));
        Ok(Artifact { files, stats })
    }
}

fn dummy(
    files: &mut Files,
    ns: &str,
    n: usize,
    i: usize,
    target: &Target,
    mock: &mut String,
    step: &mut String,
) -> Result<()> {
    let [x, y, z] = [target.from[0], target.from[1] - 1., target.from[2]].map(num);
    let b = format!("{ns}.b");
    writeln!(
        mock,
        "execute positioned ~{x} ~{y} ~{z} summon minecraft:marker run function {ns}:dummy/{n}/{i}"
    )?;
    function(
        files,
        ns,
        &format!("dummy/{n}/{i}"),
        &format!(
            "tag @s add {ns}.child
tag @s add {ns}.owned
tag @s add {ns}.dummy
tag @s add {ns}.d{n}_{i}
scoreboard players operation @s {ns}.ref = #creating {b}
function {ns}:identify
{}",
            if i == 0 {
                format!("scoreboard players operation #aim {b} = @s {ns}.bind\n")
            } else {
                String::new()
            }
        ),
    );
    if target.from != target.to {
        let [dx, dy, dz] =
            [0, 1, 2].map(|j| num((target.to[j] - target.from[j]) / target.travel as f64));
        writeln!(
            step,
            "execute unless entity @s[tag={ns}.real] if score @s {ns}.t matches 1..{} as @e[tag={ns}.d{n}_{i}] if score @s {ns}.ref = #ship {b} at @s run tp @s ~{dx} ~{dy} ~{dz}",
            target.travel
        )?;
    }
    Ok(())
}

pub(super) fn lane(
    files: &mut Files,
    ns: &str,
    n: usize,
    s: &Shot,
    plan: &Plan,
    (init, reset_if, skill): (&str, &str, bool),
    tree: &Tree,
) -> Result<()> {
    let linked = !tree.nodes.is_empty();
    let b = format!("{ns}.b");
    let height = num(s.height);
    let tracking = s.motion == Motion::Homing;
    let (starts, active, done, bind) = if skill {
        (
            "shots",
            "inair",
            "arrived",
            format!("scoreboard players operation @s {ns}.ref = #owner {b}"),
        )
    } else {
        (
            "starts",
            "active",
            "done",
            format!("scoreboard players set @s {ns}.ref 0"),
        )
    };
    let mut base = format!(
        "{init}tag @s add {ns}.unit
tag @s add {ns}.u{n}
scoreboard players set @s {ns}.count 0
scoreboard players add #{starts} {b} 1
"
    );
    if linked {
        writeln!(
            base,
            "scoreboard players set @s {ns}.made 0\nscoreboard players set @s {ns}.order 0"
        )?;
    }
    let mut mock = format!(
        "{base}scoreboard players operation @s {ns}.ref = #owner {b}
scoreboard players operation #creating {b} = @s {ns}.id
scoreboard players set #aim {b} 0
execute store result score @s {ns}.floor run data get entity @s Pos[1] 64
"
    );
    if let Some(w) = s.wall {
        writeln!(
            mock,
            "execute store result score @s {ns}.wall run data get entity @s Pos[2] 64\nscoreboard players add @s {ns}.wall {}",
            Shot::wall_units(w)
        )?;
    }
    let owner = if skill { "cast" } else { "instance" };
    let mut step=format!("scoreboard players operation #ship {b} = @s {ns}.id
scoreboard players operation #owner {b} = @s {ns}.ref
scoreboard players set #exists {b} 0
execute unless entity @s[tag={ns}.real] as @e[tag={ns}.{owner}] if score @s {ns}.id = #owner {b} run scoreboard players set #exists {b} 1
execute unless entity @s[tag={ns}.real] if score #exists {b} matches 0 run return run function {ns}:retire
scoreboard players add #{active} {b} 1
scoreboard players operation #age {b} = @s {ns}.t
scoreboard players operation #caster {b} = @s {ns}.src
scoreboard players set #stop {b} 0
tag @s add {ns}.current
");
    writeln!(
        step,
        "execute if score @s {ns}.t matches 0 run function {ns}:event/{n}/launch"
    )?;
    let mut movement = String::new();
    for (i, target) in s.targets.iter().enumerate() {
        dummy(files, ns, n, i, target, &mut mock, &mut movement)?;
    }
    step.push_str(&movement);
    if linked {
        writeln!(
            mock,
            "execute summon minecraft:marker run function {ns}:fx/caster"
        )?;
        chain::retention(files, ns, n, &movement)?;
    }
    let (yaw, pitch) = if tracking {
        (num(s.yaw), num(s.pitch))
    } else {
        ("0".into(), "0".into())
    };
    writeln!(
        mock,
        "scoreboard players operation @s {ns}.dst = #aim {b}
{}
tp @s ~ ~{height} ~ {yaw} {pitch}",
        if linked {
            format!("scoreboard players operation @s {ns}.src = #newsrc {b}")
        } else {
            format!("scoreboard players set @s {ns}.src 0")
        }
    )?;
    function(files, ns, &format!("mock/{n}"), &mock);
    let mut live = format!(
        "execute unless entity @s run return fail
{reset_if}execute store result score #caller {b} run function {ns}:identify
scoreboard players set #aim {b} 0
"
    );
    if tracking {
        let sel = format!("@e[tag={ns}.target,tag=!{ns}.self,sort=nearest,limit=1,distance=..64]");
        writeln!(live,"scoreboard players set #wanted {b} -1
execute if score @s {ns}.pick matches 0.. run scoreboard players operation #wanted {b} = @s {ns}.pick
scoreboard players reset @s {ns}.pick
tag @s add {ns}.self
execute if score #wanted {b} matches -1 at @s as {sel} store result score #aim {b} run function {ns}:identify
execute if score #wanted {b} matches 1.. at @s as @e[tag=!{ns}.self,scores={{{ns}.bind=1..}},distance=..64] if score @s {ns}.bind = #wanted {b} run scoreboard players operation #aim {b} = #wanted {b}
tag @s remove {ns}.self
execute unless score #aim {b} matches 1.. run return fail")?;
        homing(files, ns, n, s, &mut step)?;
    }
    writeln!(
        live,
        "execute at @s positioned ~ ~{height} ~ summon minecraft:marker run function {ns}:start/{n}
return run scoreboard players get #next {b}"
    )?;
    if !skill {
        function(files, ns, &format!("live/{n}"), &live);
    }
    let tilt = if matches!(s.motion, Motion::Line | Motion::Homing | Motion::Ray) {
        format!("~{pitch}")
    } else {
        "0".into()
    };
    function(
        files,
        ns,
        &format!("start/{n}"),
        &format!(
            "{base}tag @s add {ns}.real
{bind}
scoreboard players operation @s {ns}.src = #caller {b}
scoreboard players operation @s {ns}.dst = #aim {b}
tp @s ~ ~ ~ ~{yaw} {tilt}
"
        ),
    );
    feedback(files, ns, n, s, plan, tree, skill)?;
    collision(files, ns, n, s)?;
    // Reuse identical movement scripts, including constant-speed stretches.
    let mut route = Vec::<(usize, usize, String)>::new();
    for (t, m) in plan.moves.iter().enumerate() {
        let mut body = String::new();
        for probe in &m.steps {
            let [x, y, z] = probe.d.map(num);
            writeln!(
                body,
                "execute at @s positioned ^{x} ^{y} ^{z} run function {ns}:probe/{n}
execute if score #stop {b} matches 1 run return 0"
            )?;
            if probe.trail {
                writeln!(body, "execute at @s run function {ns}:event/{n}/trail")?;
            }
        }
        if t + 1 == plan.moves.len() {
            writeln!(
                body,
                "execute at @s run function {ns}:event/{n}/end\nscoreboard players set #stop {b} 1"
            )?;
        } else {
            for v in &m.tail {
                let [x, y, z] = v.map(num);
                writeln!(
                    body,
                    "execute at @s positioned ^{x} ^{y} ^{z} run function {ns}:event/{n}/trail"
                )?;
            }
            writeln!(body, "execute at @s run function {ns}:event/{n}/body")?;
        }
        let name = format!("move/{n}/{}", &hash(body.as_bytes())[..16]);
        function(files, ns, &name, &body);
        if let Some(last) = route.last_mut()
            && last.2 == name
        {
            last.1 = t;
        } else {
            route.push((t, t, name));
        }
    }
    for (a, e, name) in route {
        writeln!(
            step,
            "execute if score #stop {b} matches 0 if score @s {ns}.t matches {a}..{e} run function {ns}:{name}"
        )?;
    }
    writeln!(
        step,
        "tag @s remove {ns}.current
scoreboard players add @s {ns}.t 1
execute if score #stop {b} matches 1 run scoreboard players add #{done} {b} 1
execute if score #stop {b} matches 1 run function {ns}:{}",
        if linked {
            format!("fx/hold/{n}")
        } else {
            "retire".into()
        }
    )?;
    function(files, ns, &format!("step/{n}"), &step);
    Ok(())
}

fn homing(files: &mut Files, ns: &str, n: usize, s: &Shot, step: &mut String) -> Result<()> {
    let b = format!("{ns}.b");
    let max = (s.turn * 100.).round() as i32;
    writeln!(step,"scoreboard players operation #aim {b} = @s {ns}.dst
execute positioned ~ ~-1 ~ as @e[distance=..64,scores={{{ns}.bind=1..}}] if score @s {ns}.bind = #aim {b} run tag @s add {ns}.tracked
execute unless entity @e[tag={ns}.tracked] run function {ns}:event/{n}/lost
execute unless entity @e[tag={ns}.tracked] run scoreboard players set #stop {b} 1
execute if score #stop {b} matches 0 run function {ns}:turn/{n}
tag @e[tag={ns}.tracked] remove {ns}.tracked")?;
    let mut turn=format!("execute store result score #old0 {b} run data get entity @s Rotation[0] 100
execute store result score #old1 {b} run data get entity @s Rotation[1] 100
execute positioned ~ ~-1 ~ facing entity @e[tag={ns}.tracked,limit=1] feet positioned ~ ~1 ~ run tp @s ~ ~ ~ ~ ~
");
    for j in 0..2 {
        writeln!(
            turn,
            "execute store result score #angle {b} run data get entity @s Rotation[{j}] 100
scoreboard players operation #angle {b} -= #old{j} {b}"
        )?;
        if j == 0 {
            writeln!(turn,"execute if score #angle {b} matches 18000.. run scoreboard players remove #angle {b} 36000
execute if score #angle {b} matches ..-18001 run scoreboard players add #angle {b} 36000")?;
        }
        writeln!(turn,"execute if score #angle {b} matches {max}.. run scoreboard players set #angle {b} {max}
execute if score #angle {b} matches ..-{max} run scoreboard players set #angle {b} -{max}
scoreboard players operation #angle {b} += #old{j} {b}
execute store result entity @s Rotation[{j}] float 0.01 run scoreboard players get #angle {b}")?;
    }
    function(files, ns, &format!("turn/{n}"), &turn);
    Ok(())
}

fn feedback(
    files: &mut Files,
    ns: &str,
    n: usize,
    s: &Shot,
    plan: &Plan,
    tree: &Tree,
    skill: bool,
) -> Result<()> {
    let b = format!("{ns}.b");
    for (&event, sites) in &plan.paint {
        let mut body = String::new();
        let id = event.key();
        let kind = match event {
            Event::Block => Some("walls"),
            Event::Hit => Some("hits"),
            Event::Lost => Some("lost"),
            Event::End => Some("expired"),
            _ => None,
        };
        if let Some(k) = kind {
            writeln!(
                body,
                "scoreboard players add #{k} {b} 1\nscoreboard players add #events {b} 1"
            )?;
        }
        let count = sites.len();
        let req: u32 = sites.iter().map(|p| p.dust.count.max(1)).sum();
        // Hooks run before the optional cosmetic stamp, even when exhausted.
        if let Some(hook) = s.callbacks.get(&event) {
            ensure!(
                !hook.starts_with(&format!("{ns}:")),
                "回调不能递归调用本数据包"
            );
            writeln!(
                body,
                "execute if entity @e[tag={ns}.current,tag={ns}.real,limit=1] run function {hook}"
            )?;
        }
        if skill && kind.is_some() {
            writeln!(body, "function {ns}:skill/event/{n}/{id}")?;
        }
        chain::fire(files, ns, s, n, event, tree, &mut body)?;
        body.push_str(&spend(&b, count, req));
        for p in sites {
            body.push_str(&particle(p));
        }
        function(files, ns, &format!("event/{n}/{id}"), &body);
    }
    Ok(())
}

fn collision(files: &mut Files, ns: &str, n: usize, s: &Shot) -> Result<()> {
    let b = format!("{ns}.b");
    let r = num(s.radius);
    let mut probe = format!(
        "tp @s ~ ~ ~
scoreboard players add #probes {b} 1
"
    );
    if s.blocks {
        writeln!(probe,"scoreboard players add #blocktest {b} 1
execute if entity @s[tag={ns}.real] unless block ~ ~ ~ #{ns}:pass run return run function {ns}:wall/{n}
execute unless entity @s[tag={ns}.real] store result score #coord {b} run data get entity @s Pos[1] 64
execute unless entity @s[tag={ns}.real] if score #coord {b} < @s {ns}.floor run return run function {ns}:wall/{n}")?;
        if s.wall.is_some() {
            writeln!(probe,"execute unless entity @s[tag={ns}.real] store result score #coord {b} run data get entity @s Pos[2] 64
execute unless entity @s[tag={ns}.real] if score #coord {b} >= @s {ns}.wall run return run function {ns}:wall/{n}")?;
        }
    }
    writeln!(probe,"execute if entity @s[tag={ns}.real] positioned ~ ~-1 ~ as @e[tag={ns}.hurt,tag=!{ns}.owned,distance=..{r},sort=nearest] unless score @s {ns}.bind = #caster {b} positioned ~ ~1 ~ run function {ns}:contact/{n}
execute unless entity @s[tag={ns}.real] positioned ~ ~-1 ~ as @e[tag={ns}.dummy,distance=..{r},sort=nearest] if score @s {ns}.ref = #ship {b} positioned ~ ~1 ~ run function {ns}:contact/{n}")?;
    function(files, ns, &format!("probe/{n}"), &probe);
    function(
        files,
        ns,
        &format!("wall/{n}"),
        &format!("scoreboard players set #stop {b} 1\nfunction {ns}:event/{n}/block\n"),
    );
    let mut contact = format!(
        "execute if score #stop {b} matches 1 run return 0
scoreboard players add #candidates {b} 1
"
    );
    if s.max_hits > 1 {
        let wait = if s.cooldown == 0 { 161 } else { s.cooldown };
        writeln!(contact,"execute store result score #victim {b} run function {ns}:identify
scoreboard players set #skip {b} 0
execute as @e[tag={ns}.record] if score @s {ns}.ref = #ship {b} if score @s {ns}.dst = #victim {b} if score @s {ns}.wait > #age {b} run scoreboard players set #skip {b} 1
execute if score #skip {b} matches 1 run return 0
execute summon minecraft:marker run function {ns}:remember/{n}")?;
        function(
            files,
            ns,
            &format!("remember/{n}"),
            &format!(
                "tag @s add {ns}.record
tag @s add {ns}.child
tag @s add {ns}.owned
scoreboard players operation @s {ns}.ref = #ship {b}
scoreboard players operation @s {ns}.dst = #victim {b}
scoreboard players operation @s {ns}.wait = #age {b}
scoreboard players add @s {ns}.wait {wait}
"
            ),
        );
    }
    writeln!(contact,"scoreboard players add @e[tag={ns}.current,limit=1] {ns}.count 1
execute if entity @e[tag={ns}.current,scores={{{ns}.count={}..}}] run scoreboard players set #stop {b} 1
function {ns}:event/{n}/hit",s.max_hits)?;
    function(files, ns, &format!("contact/{n}"), &contact);
    Ok(())
}

pub(super) fn base(
    ns: &str,
    label: &str,
    linked: bool,
    skill: bool,
) -> Result<(Files, String, String)> {
    let mut files = Files::new();
    files.insert(
        "pack.mcmeta".into(),
        pretty(json!({"pack":{"pack_format":81,"description":format!("MCFX / {}",label)}})),
    );
    for (tag, name) in [("tick", "dispatch"), ("load", "load")] {
        files.insert(
            format!("data/minecraft/tags/function/{tag}.json"),
            pretty(json!({"values":[format!("{ns}:{name}")]})),
        );
    }
    files.insert(format!("data/{ns}/tags/block/pass.json"),pretty(json!({"values":["minecraft:air","minecraft:cave_air","minecraft:void_air","minecraft:water"]})));
    let b = format!("{ns}.b");
    let mut load = String::new();
    for obj in [
        "b", "t", "id", "ref", "bind", "src", "dst", "pick", "count", "age", "floor", "wall",
        "wait", "wave",
    ] {
        writeln!(load, "scoreboard objectives add {ns}.{obj} dummy")?;
    }
    writeln!(
        load,
        "scoreboard players add #serial {b} 0\nscoreboard players add #next {b} 0"
    )?;
    if linked {
        chain::load(ns, &mut load)?;
    }
    if skill {
        for obj in [
            "power", "seed", "parent", "victim", "idx", "speed", "normal", "mode", "until",
        ] {
            writeln!(load, "scoreboard objectives add {ns}.{obj} dummy")?;
        }
        writeln!(load, "scoreboard players set #lock {b} 0")?;
    }
    function(&mut files, ns, "load", &load);
    let mut reset = String::new();
    for k in COUNTERS {
        writeln!(reset, "scoreboard players set #{k} {b} 0")?;
    }
    if linked {
        chain::reset(ns, &mut reset)?;
    }
    if skill {
        for k in [
            "shots", "arrived", "cut", "zones", "hooks", "signals", "canceled", "ztests", "zhit",
            "zout", "zheight", "zrepeat", "zcall", "ztrim",
        ] {
            writeln!(reset, "scoreboard players set #{k} {b} 0")?;
        }
    }
    function(&mut files, ns, "reset", &reset);
    function(
        &mut files,
        ns,
        "identify",
        &format!(
            "execute unless entity @s run return fail
execute if score @s {ns}.bind matches 1.. run return run scoreboard players get @s {ns}.bind
execute if score #serial {b} matches 2147483647 run return fail
scoreboard players add #serial {b} 1
scoreboard players operation @s {ns}.bind = #serial {b}
return run scoreboard players get @s {ns}.bind
"
        ),
    );
    let init = format!(
        "scoreboard players add #next {b} 1
scoreboard players operation @s {ns}.id = #next {b}
scoreboard players set @s {ns}.t 0
tag @s add {ns}.actor
tag @s add {ns}.owned
"
    );
    function(
        &mut files,
        ns,
        "init",
        &format!(
            "{init}tag @s add {ns}.instance
scoreboard players set @s {ns}.wave 0
"
        ),
    );
    let reset_if = format!(
        "execute if score #next {b} matches 2147483600.. run return fail
execute unless entity @e[tag={ns}.actor] run function {ns}:reset
"
    );
    function(
        &mut files,
        ns,
        "spawn",
        &format!(
            "{reset_if}execute summon minecraft:marker run function {ns}:init
return run scoreboard players get #next {b}
"
        ),
    );
    function(
        &mut files,
        ns,
        "retire",
        &format!(
            "scoreboard players operation #remove {b} = @s {ns}.id
execute as @e[tag={ns}.child] if score @s {ns}.ref = #remove {b} run kill @s
kill @s
"
        ),
    );
    Ok((files, init, reset_if))
}
pub(super) fn meter(files: &mut Files, ns: &str) -> Result<usize> {
    let b = format!("{ns}.b");
    // Count function lines entered. Early returns make this conservative
    // per invocation. Selector sites are not counts of matched entities.
    let mut lines = 0;
    for (path, body) in files {
        if !path.ends_with(".mcfunction") {
            continue;
        }
        let name = path
            .split_once("/function/")
            .unwrap()
            .1
            .trim_end_matches(".mcfunction");
        if matches!(
            name,
            "load" | "reset" | "spawn" | "init" | "pause" | "resume" | "kill" | "identify"
        ) || name.starts_with("live/")
        {
            continue;
        }
        let selectors = body.matches("@e[").count();
        let size = body
            .lines()
            .filter(|v| !v.is_empty() && !v.starts_with('#'))
            .count()
            + 1
            + usize::from(selectors > 0);
        lines += size;
        let mut metering = format!("scoreboard players add #ops {b} {size}\n");
        if selectors > 0 {
            writeln!(metering, "scoreboard players add #scans {b} {selectors}")?;
        }
        // The quality wrapper returns early on idle ticks, and start resets
        // #ops. Charge the wrapper only after that reset, before the passes.
        let at = if name == "dispatch" && body.contains(":quality/start\n") {
            body.find(&format!("function {ns}:quality/pass/"))
                .context("missing quality pass")?
        } else if matches!(name, "dispatch" | "quality/start")
            && body.contains("scoreboard players set #used")
        {
            body.find("scoreboard players set #used").unwrap()
        } else {
            body.find('\n').unwrap() + 1
        };
        body.insert_str(at, &metering);
    }
    Ok(lines)
}

pub(super) fn spend(b: &str, count: usize, req: u32) -> String {
    format!("execute unless score #free {b} matches {count}.. run return run scoreboard players add #dropped {b} {count}
execute unless score #quota {b} matches {req}.. run return run scoreboard players add #dropped {b} {count}
scoreboard players remove #free {b} {count}
scoreboard players remove #quota {b} {req}
scoreboard players add #used {b} {count}
scoreboard players add #ask {b} {req}\n")
}
