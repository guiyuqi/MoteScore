//! Single active set per pack. The lab controller only injects inputs.
//! Gameplay, candidate tests and rendering below are also used by live casts.
use super::*;
use crate::melee::{Ability, BURST, HIT, Input, Kind, Plan, Policy as Mode, SLOTS, WALL};

struct Writer<'a> {
    ns: &'a str,
    files: Files,
}
const COUNTERS: &str = "events starts done rejected hits combos marks walls lost cut max peak maxreq total work peakops missing records";
fn set(k: &str, n: impl std::fmt::Display) -> String {
    format!("scoreboard players set #{k} N.b {n}\n")
}
impl Writer<'_> {
    fn emit(&mut self, path: &str, body: &str) {
        let body = body
            .replace("N.", &format!("{}.", self.ns))
            .replace("N:", &format!("{}:", self.ns));
        function(&mut self.files, self.ns, path, &body);
    }
    fn telemetry(&mut self) {
        for (key, counter, formula) in [
            (
                "e",
                "events",
                r#"scoreboard players operation #x N.b = #ticket N.b
scoreboard players operation #x N.b *= #k2048 N.b
scoreboard players operation #y N.b = #who N.b
scoreboard players operation #y N.b *= #k32 N.b
scoreboard players operation #x N.b += #y N.b
scoreboard players operation #x N.b += #kind N.b"#,
            ),
            (
                "s",
                "records",
                r#"scoreboard players operation #x N.b = @s N.slot
scoreboard players operation #x N.b *= #k65536 N.b
scoreboard players operation #y N.b = @s N.sent
scoreboard players operation #y N.b *= #k256 N.b
scoreboard players operation #x N.b += #y N.b
scoreboard players operation #x N.b += @s N.ask"#,
            ),
        ] {
            self.emit(
                &format!("trace/{key}"),
                &format!(
                    r#"{formula}
scoreboard players operation #y N.b = #clock N.b
scoreboard players operation #y N.b *= #k1000000 N.b
scoreboard players operation #x N.b += #y N.b
scoreboard players operation #page N.b = #{counter} N.b
scoreboard players operation #page N.b /= #k96 N.b
execute store result storage N:trace item.p int 1 run scoreboard players get #page N.b
execute store result storage N:trace item.v int 1 run scoreboard players get #x N.b
function N:trace/append_{key} with storage N:trace item
"#
                ),
            );
            self.emit(&format!("trace/append_{key}"),&format!("$execute unless data storage N:trace pages.{key}$(p) run data modify storage N:trace pages.{key}$(p) set value []\n$data modify storage N:trace pages.{key}$(p) append from storage N:trace item.v\n"));
        }
        for (kind, key) in [
            "starts", "hits", "marks", "combos", "walls", "lost", "done", "cut", "pauses",
            "resumes", "rejected", "miss", "external",
        ]
        .iter()
        .enumerate()
        {
            let mut s = set("kind", kind);
            if !matches!(kind, 0..=3 | 12) {
                s += &set("who", 0);
            }
            s += &format!(
                "execute if score #trace N.b matches 1 run function N:trace/e\nscoreboard players add #{key} N.b 1\nscoreboard players add #events N.b 1\n"
            );
            if matches!(kind, 1..=4 | 7) {
                let tag = format!("on_{key}");
                s += &format!("execute if score #replay N.b matches 0 run function #N:{tag}\n");
                self.files.insert(
                    format!("data/{}/tags/function/{tag}.json", self.ns),
                    pretty(json!({"values":[]})),
                );
            }
            self.emit(&format!("event/{kind}"), &s);
        }
    }
    fn lifecycle(&mut self, p: &Plan) -> Result<()> {
        let mut load = String::new();
        let mut reset = String::new();
        for v in "b t id slot bind pick age src dst skill sent ask rank ord frame high flag pause m1 m2 m3 m4".split_whitespace(){writeln!(load,"scoreboard objectives add N.{v} dummy")?;}
        for n in [32, 96, 256, 2048, 65536, 1000000] {
            load += &set(&format!("k{n}"), n);
        }
        for key in COUNTERS.split_whitespace() {
            reset += &set(key, 0);
        }
        load += &set("lock", 0);
        load += &set("hold", p.doc.hold);
        // IDs 1..16 are reserved for the disposable rehearsal actors.
        load += "execute unless score #next N.b matches 1000.. run scoreboard players set #next N.b 1000\nscoreboard players add #time N.b 0\n";
        self.emit("load", &load);
        self.emit("reset", &reset);
        self.emit("identify",r#"execute if entity @s[tag=N.actor] if score @s N.bind matches 1001.. run return run scoreboard players get @s N.bind
scoreboard players add #next N.b 1
tag @s add N.actor
scoreboard players operation @s N.bind = #next N.b
return run scoreboard players get @s N.bind
"#);
        self.emit(
            "finish",
            r#"scoreboard players operation #ticket N.b = @s N.id
function N:event/6
kill @s
"#,
        );
        self.emit(
            "cancel_one",
            r#"scoreboard players operation #ticket N.b = @s N.id
scoreboard players operation #owner N.b = @s N.src
function N:event/7
function N:finish
"#,
        );
        for (name, event) in [("pause", 8), ("resume", 9), ("cancel", 7)] {
            let cmd = if event == 7 {
                "cancel_one".into()
            } else {
                let key = format!("{name}_one");
                self.emit(&key,&format!("scoreboard players set @s N.pause {}\nscoreboard players operation #ticket N.b = @s N.id\nfunction N:event/{event}\n",u32::from(event==8)));
                key
            };
            self.emit(name,&format!("execute if score #lock N.b matches 1 run return fail\nexecute if entity @e[tag=N.instance] run return fail\nscoreboard players set #trace N.b 0\n$execute as @e[tag=N.cast,scores={{N.id=$(id)}},limit=1] at @s run function N:{cmd}\n"));
        }
        for ch in 1..=4 {
            self.emit(
                &format!("mark/{ch}"),
                &format!(
                    r#"execute if score #lock N.b matches 1 run return fail
execute if entity @e[tag=N.instance] run return fail
function N:identify
$scoreboard players set #ttl N.b $(ttl)
execute unless score #ttl N.b matches 1..600 run return fail
scoreboard players operation @s N.m{ch} = #time N.b
scoreboard players operation @s N.m{ch} += #ttl N.b
"#
                ),
            );
        }
        self.emit(
            "spawn",
            r#"execute if score #lock N.b matches 1 run return fail
execute if entity @e[tag=N.cast] run return fail
execute if entity @e[tag=N.instance] run return fail
kill @e[type=minecraft:marker,tag=N.dummy]
kill @e[type=minecraft:marker,tag=N.wall]
function N:reset
data modify storage N:trace pages set value {}
scoreboard players add #next N.b 1
execute summon minecraft:marker run function N:init
return run scoreboard players get #next N.b
"#,
        );
        let mut init="tag @s add N.instance\nscoreboard players set @s N.t 0\nscoreboard players operation @s N.id = #next N.b\n".to_string();
        for (i, a) in p.doc.actors.iter().enumerate() {
            let [x, z] = a.pos.map(num);
            writeln!(
                init,
                "execute positioned ~{x} ~ ~{z} summon minecraft:marker run function N:actor/{i}"
            )?;
            self.emit(
                &format!("actor/{i}"),
                &format!(
                    "tag @s add N.actor\ntag @s add N.dummy\nscoreboard players set @s N.bind {}\n",
                    i + 1
                ),
            );
        }
        for pos in &p.doc.obstacles {
            let [x, z] = pos.map(num);
            writeln!(
                init,
                "execute positioned ~{x} ~ ~{z} summon minecraft:marker run tag @s add N.wall"
            )?;
        }
        self.emit("init", &init);
        self.emit(
            "new",
            r#"tag @s add N.cast
tp @s ~ ~ ~ ~ 0
scoreboard players operation @s N.id = #ticket N.b
scoreboard players operation @s N.skill = #ability N.b
scoreboard players operation @s N.src = #owner N.b
scoreboard players operation @s N.dst = #who N.b
scoreboard players operation @s N.slot = #slot N.b
scoreboard players set @s N.age 0
scoreboard players set @s N.pause 0
function N:event/0
"#,
        );
        let mut allocate = set("slot", -1);
        for i in 0..SLOTS {
            writeln!(
                allocate,
                "execute if score #slot N.b matches -1 unless entity @e[tag=N.cast,scores={{N.slot={i}}}] run scoreboard players set #slot N.b {i}"
            )?;
        }
        allocate += r#"execute if score #slot N.b matches -1 run return run function N:event/10
execute facing entity @e[tag=N.aim,limit=1] feet rotated ~ 0 summon minecraft:marker run function N:new
"#;
        self.emit("allocate", &allocate);
        self.emit("live",r#"execute unless entity @s run return fail
execute if entity @e[tag=N.instance] run return fail
execute if score #lock N.b matches 1 run return fail
scoreboard players set #replay N.b 0
scoreboard players set #trace N.b 0
execute store result score #owner N.b run function N:identify
tag @s add N.self
execute if score @s N.pick matches 1001.. run scoreboard players operation #want N.b = @s N.pick
execute if score @s N.pick matches 1001.. at @s as @e[tag=N.target,tag=!N.self,distance=..64] if score @s N.bind = #want N.b run tag @s add N.aim
execute unless score @s N.pick matches 1001.. at @s run tag @e[tag=N.target,tag=!N.self,distance=..64,sort=nearest,limit=1] add N.aim
tag @s remove N.self
scoreboard players reset @s N.pick
execute unless entity @e[tag=N.aim] run return fail
execute as @e[tag=N.aim,limit=1] store result score #who N.b run function N:identify
scoreboard players add #next N.b 1
scoreboard players operation #ticket N.b = #next N.b
execute at @s run function N:allocate
tag @e[tag=N.aim] remove N.aim
execute if score #slot N.b matches -1 run return fail
return run scoreboard players get #ticket N.b
"#);
        for (i, skill) in p.doc.skills.iter().enumerate() {
            self.emit(&format!("cast/{}",skill.id),&format!("execute if score #lock N.b matches 1 run return fail\n{}return run function N:live\n",set("ability",i)));
        }
        Ok(())
    }

    fn paint(&mut self, p: &Plan) -> Result<String> {
        let mut passes = String::new();
        let mut order = String::from("scoreboard players operation @s N.ord = @s N.rank\n");
        let mut prepare = String::from(
            "scoreboard players operation #count N.b = #base N.b\nscoreboard players operation #count N.b += #top N.b\n",
        );
        if p.doc.policy == Mode::Fair {
            for (band, key) in [(1, "top"), (0, "base")] {
                writeln!(
                    prepare,
                    r#"scoreboard players operation #off{band} N.b = #clock N.b
scoreboard players operation #off{band} N.b /= #hold N.b
scoreboard players add #off{band} N.b {}
execute if score #{key} N.b matches 1.. run scoreboard players operation #off{band} N.b %= #{key} N.b"#,
                    p.doc.seed
                )?;
                writeln!(
                    order,
                    "execute if score @s N.high matches {band} run scoreboard players operation @s N.ord -= #off{band} N.b\nexecute if score @s N.high matches {band} run scoreboard players operation @s N.ord %= #{key} N.b"
                )?;
            }
            order += "execute if score @s N.high matches 0 run scoreboard players operation @s N.ord += #top N.b\n";
        }
        self.emit("order", &order);
        prepare += "execute as @e[tag=N.cast,scores={N.pause=0}] run function N:order\n";
        for level in 0..3 {
            let mut select = String::new();
            self.emit(
                &format!("drop/{level}"),
                if level == 0 {
                    "scoreboard players set @s N.ord -1\nscoreboard players add #missing N.b 1\n"
                } else {
                    "scoreboard players set @s N.ord -1\n"
                },
            );
            for (i, frames) in p.frames.iter().enumerate() {
                let mut choose = String::new();
                for (age, frame) in frames.iter().enumerate() {
                    let set = &frame[level];
                    if set.is_empty() {
                        continue;
                    }
                    let n = set.len();
                    let ask = set.iter().map(|s| s.dust.count.max(1)).sum::<u32>();
                    let mut body = format!(
                        r#"execute unless score #free N.b matches {n}.. run return run function N:drop/{level}
execute unless score #room N.b matches {ask}.. run return run function N:drop/{level}
scoreboard players remove #free N.b {n}
scoreboard players remove #room N.b {ask}
scoreboard players add @s N.sent {n}
scoreboard players add @s N.ask {ask}
"#
                    );
                    for site in set {
                        body += &particle(site).replace('~', "^");
                    }
                    let id = format!("paint/{}", &hash(body.as_bytes())[..20]);
                    self.emit(&id, &body);
                    writeln!(
                        choose,
                        "execute if score @s N.frame matches {age} run return run function N:{id}"
                    )?;
                }
                if !choose.is_empty() {
                    self.emit(&format!("frame/{level}/{i}"), &choose);
                    writeln!(
                        select,
                        "execute if score @s N.skill matches {i} run return run function N:frame/{level}/{i}"
                    )?;
                }
            }
            if !select.is_empty() {
                self.emit(&format!("pass/{level}"), &select);
                for slot in 0..SLOTS {
                    writeln!(
                        passes,
                        "execute if score #count N.b matches {}.. as @e[tag=N.cast,scores={{N.ord={slot}}},limit=1] at @s run function N:pass/{level}",
                        slot + 1
                    )?;
                }
            }
        }
        Ok(prepare + &passes)
    }
}
mod logic;
impl Plan {
    pub fn compile(&self, ns: &str) -> Result<Artifact> {
        namespace(ns)?;
        let r = self.simulate()?;
        let d = &self.doc;
        let end = r.ticks.len();
        let mut stats = r.playback.stats;
        let mut w = Writer {
            ns,
            files: Files::new(),
        };
        w.telemetry();
        w.lifecycle(self)?;
        w.logic(self)?;
        w.inputs(self)?;
        let paint = w.paint(self)?;
        let mut steps = String::new();
        for j in 0..SLOTS {
            writeln!(
                steps,
                "execute as @e[tag=N.cast,scores={{N.slot={j}}},limit=1] at @s run function N:logic"
            )?;
        }
        let (free, room) = if d.policy == Mode::Independent {
            (4096, 16384)
        } else {
            (d.commands, d.requests)
        };
        w.emit(
            "dispatch",
            r#"execute if score #lock N.b matches 1 run return 0
scoreboard players add #time N.b 1
execute unless entity @e[tag=N.cast] unless entity @e[tag=N.instance] run return 0
scoreboard players set #lock N.b 1
scoreboard players set #ops N.b 0
function N:tick
scoreboard players set #lock N.b 0
"#,
        );
        w.emit(
            "tick",
            &format!(
                r#"scoreboard players set #clock N.b 0
scoreboard players operation #clock N.b = #time N.b
scoreboard players set #replay N.b 0
scoreboard players set #trace N.b 0
execute as @e[tag=N.instance,limit=1] run scoreboard players operation #clock N.b = @s N.t
execute if entity @e[tag=N.instance] run scoreboard players set #replay N.b 1
execute if entity @e[tag=N.instance,tag=mcfx_review] run scoreboard players set #trace N.b 1
execute as @e[tag=N.instance,limit=1] at @s run function N:inputs
scoreboard players set #free N.b {free}
scoreboard players set #room N.b {room}
scoreboard players set #active N.b 0
scoreboard players set #top N.b 0
scoreboard players set #base N.b 0
scoreboard players set #used N.b 0
scoreboard players set #ask N.b 0
{steps}{paint}execute as @e[tag=N.cast] at @s run function N:advance
scoreboard players operation #max N.b > #active N.b
scoreboard players operation #total N.b += #used N.b
scoreboard players operation #peak N.b > #used N.b
scoreboard players operation #maxreq N.b > #ask N.b
scoreboard players operation #work N.b += #ops N.b
scoreboard players operation #peakops N.b > #ops N.b
scoreboard players add @e[tag=N.instance] N.t 1
execute as @e[tag=N.instance,scores={{N.t={end}..}}] run function N:cleanup
"#
            ),
        );
        w.emit(
            "advance",
            r#"scoreboard players operation #used N.b += @s N.sent
scoreboard players operation #ask N.b += @s N.ask
execute if score #trace N.b matches 1 run function N:trace/s
scoreboard players add #records N.b 1
execute if score @s N.flag matches 1 run return run function N:finish
execute if score @s N.pause matches 0 run scoreboard players add @s N.age 1
"#,
        );
        w.emit(
            "cleanup",
            r#"kill @e[type=minecraft:marker,tag=N.dummy]
kill @e[type=minecraft:marker,tag=N.wall]
kill @s
"#,
        );
        let mut lines = 0usize;
        for (path, body) in &mut w.files {
            if !path.ends_with(".mcfunction") {
                continue;
            }
            let n = body.lines().count();
            lines += n;
            if !path.contains("/trace/")
                && !path.ends_with("/load.mcfunction")
                && !path.ends_with("/dispatch.mcfunction")
            {
                body.insert_str(0, &format!("scoreboard players add #ops {ns}.b {n}\n"));
            }
        }
        for (tag, name) in [("tick", "dispatch"), ("load", "load")] {
            w.files.insert(
                format!("data/minecraft/tags/function/{tag}.json"),
                pretty(json!({"values":[format!("{ns}:{name}")]})),
            );
        }
        w.files.insert(
            "pack.mcmeta".into(),
            pretty(json!({"pack":{"pack_format":81,"description":d.label}})),
        );
        stats["runtime_function_lines"] = json!(lines);
        stats["battle"] = json!({"version":1,"melee":true,"mode":match d.policy{Mode::Independent=>"full",Mode::Ordered=>"static",Mode::Fair=>"dynamic"}});
        stats["instances"] = json!(stats["instances"].as_u64().unwrap().max(1));
        let outputs: BTreeMap<_, _> = w
            .files
            .iter()
            .map(|(k, v)| (k, hash(v.as_bytes())))
            .collect();
        w.files.insert(MANIFEST.into(),pretty(json!({"generator":GENERATOR,"compiler_version":env!("CARGO_PKG_VERSION"),"backend":"scene","namespace":ns,"id":d.id,"minecraft_version":"1.21.8","pack_format":81,"duration_ticks":end,"loop":false,"stats":stats,"outputs":outputs})));
        Ok(Artifact {
            files: w.files,
            stats,
        })
    }
}
