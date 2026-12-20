use super::*;
impl Writer<'_> {
    pub(super) fn logic(&mut self, p: &Plan) -> Result<()> {
        self.files.insert(format!("data/{}/tags/block/pass.json",self.ns),pretty(json!({"values":["minecraft:air","minecraft:cave_air","minecraft:void_air","minecraft:water","minecraft:short_grass"]})));
        let mut run = String::from(
            r#"scoreboard players set @s N.sent 0
scoreboard players set @s N.ask 0
scoreboard players set @s N.ord -1
scoreboard players set @s N.flag 0
scoreboard players add #active N.b 1
execute if score @s N.pause matches 1 run return 0
scoreboard players operation #ticket N.b = @s N.id
scoreboard players operation #owner N.b = @s N.src
scoreboard players operation #target N.b = @s N.dst
scoreboard players set #exists N.b 0
execute as @e[tag=N.actor] if score @s N.bind = #owner N.b run scoreboard players set #exists N.b 1
execute as @e[tag=N.actor] if score @s N.bind = #target N.b run tag @s add N.aim
scoreboard players operation @s N.frame = @s N.age
scoreboard players add @s N.frame 3
scoreboard players set @s N.high 0
tag @s add N.current
"#,
        );
        for (i, k) in p.doc.skills.iter().enumerate() {
            self.ability(i, k)?;
            writeln!(
                run,
                "execute if score @s N.skill matches {i} run function N:skill/{i}"
            )?;
        }
        run += r#"tag @s remove N.current
tag @e[tag=N.aim] remove N.aim
execute if score @s N.high matches 1 run scoreboard players operation @s N.rank = #top N.b
execute if score @s N.high matches 1 run scoreboard players add #top N.b 1
execute if score @s N.high matches 0 run scoreboard players operation @s N.rank = #base N.b
execute if score @s N.high matches 0 run scoreboard players add #base N.b 1
"#;
        if p.doc.policy != Mode::Fair {
            run = run.replace(
                "tag @s remove N.current",
                "tag @s remove N.current\nscoreboard players set @s N.high 0",
            );
        }
        self.emit("logic", &run);
        for (name, code) in [("lost", 5), ("wall", 4)] {
            self.emit(name,&format!("scoreboard players set @s N.frame {WALL}\nscoreboard players set @s N.flag 1\nfunction N:event/{code}\n"));
        }
        Ok(())
    }
    fn ability(&mut self, i: usize, k: &Ability) -> Result<()> {
        let r = num(k.radius);
        let last = k.windup + k.life - 1;
        let mut logic = format!(
            r#"scoreboard players set @s N.high {}
execute if score #exists N.b matches 0 run return run function N:lost
execute unless entity @e[tag=N.aim] run return run function N:lost
execute if score @s N.age matches {last}.. run scoreboard players set @s N.flag 1
execute unless score @s N.age matches {}.. run return 0
"#,
            u32::from(k.urgent),
            k.windup
        );
        let mut hit = String::from(
            r#"execute if score #replay N.b matches 0 store result score #who N.b run function N:identify
execute if score #replay N.b matches 1 run scoreboard players operation #who N.b = @s N.bind
execute if score #who N.b = #owner N.b run return 0
scoreboard players set #contact N.b 1
function N:event/1
"#,
        );
        if k.consume > 0 {
            let ch = k.consume;
            let mut burst = format!(
                r#"scoreboard players reset @s N.m{ch}
scoreboard players set @e[tag=N.current,limit=1] N.frame {BURST}
scoreboard players set @e[tag=N.current,limit=1] N.high 1
function N:event/3
"#
            );
            if k.kind != Kind::Nova {
                burst += "execute at @s run tp @e[tag=N.current,limit=1] ~ ~ ~\n";
            }
            self.emit(&format!("burst/{i}"), &burst);
            writeln!(
                hit,
                "execute if score @s N.m{ch} > #time N.b run function N:burst/{i}"
            )?;
        }
        if k.give > 0 {
            let ch = k.give;
            writeln!(
                hit,
                "scoreboard players operation @s N.m{ch} = #time N.b\nscoreboard players add @s N.m{ch} {}\nfunction N:event/2",
                k.ttl
            )?;
        }
        self.emit(&format!("hit/{i}"), &hit);
        if k.kind.moving() {
            let step = num(k.speed / 4.);
            self.emit(&format!("step/{i}"),&format!(r#"execute facing entity @e[tag=N.aim,limit=1] feet rotated ~ 0 positioned ^ ^ ^{step} run tp @s ~ ~ ~ ~ 0
execute if score #replay N.b matches 1 at @s if entity @e[tag=N.wall,distance=..0.55] run return run function N:wall
execute if score #replay N.b matches 0 at @s unless block ~ ~1 ~ #N:pass run return run function N:wall
execute at @s if entity @e[tag=N.aim,distance=..{r}] run function N:land/{i}
"#));
            self.emit(&format!("land/{i}"),&format!("scoreboard players set @s N.frame {HIT}\nscoreboard players set @s N.flag 1\nexecute as @e[tag=N.aim,limit=1] at @s run function N:hit/{i}\n"));
            // End-of-life is handled after the last substep, so a final contact wins.
            logic += "scoreboard players set @s N.flag 0\n";
            for _ in 0..4 {
                writeln!(
                    logic,
                    "execute if score @s N.flag matches 0 at @s run function N:step/{i}"
                )?;
            }
            writeln!(
                logic,
                "execute if score @s N.flag matches 0 if score @s N.age matches {last}.. run function N:event/11\nexecute if score @s N.age matches {last}.. run scoreboard players set @s N.flag 1"
            )?;
        } else {
            writeln!(
                logic,
                "execute unless score @s N.age matches {} run return 0\nscoreboard players set #contact N.b 0",
                k.windup
            )?;
            if k.kind == Kind::Nova {
                writeln!(
                    logic,
                    "execute if score #replay N.b matches 1 as @e[tag=N.dummy,distance=..{r}] at @s run function N:hit/{i}\nexecute if score #replay N.b matches 0 as @e[tag=N.target,distance=..{r}] at @s run function N:hit/{i}"
                )?;
            } else {
                writeln!(
                    logic,
                    "execute as @e[tag=N.aim,distance=..{r}] at @s run function N:hit/{i}"
                )?;
            }
            logic += "execute if score #contact N.b matches 0 run function N:event/11\n";
        }
        self.emit(&format!("skill/{i}"), &logic);
        Ok(())
    }
    pub(super) fn inputs(&mut self, p: &Plan) -> Result<()> {
        let mut rows = BTreeMap::<u32, String>::new();
        let dummy = |i: usize| {
            format!(
                "@e[type=minecraft:marker,tag=N.dummy,scores={{N.bind={}}},limit=1]",
                i + 1
            )
        };
        for a in &p.doc.actions {
            let out = rows.entry(a.tick).or_default();
            match a.input {
                Input::Move { who, pos } => {
                    let [x, z] = pos.map(num);
                    writeln!(out, "tp {} ~{x} ~ ~{z}", dummy(who))?;
                }
                Input::Leave { who } => writeln!(out, "kill {}", dummy(who))?,
                Input::Mark { who, channel, ttl } => {
                    *out += &set("ticket", 0);
                    *out += &set("who", who + 1);
                    let target = dummy(who);
                    writeln!(
                        out,
                        "scoreboard players operation {target} N.m{channel} = #time N.b\nscoreboard players add {target} N.m{channel} {ttl}\nfunction N:event/12"
                    )?;
                }
                Input::Cast {
                    id,
                    from,
                    to,
                    skill,
                } => {
                    *out += &set("ability", skill);
                    *out += &set("ticket", id);
                    *out += &set("owner", from + 1);
                    *out += &set("who", to + 1);
                    writeln!(
                        out,
                        "tag {} add N.aim\nexecute at {} run function N:allocate\ntag @e[tag=N.aim] remove N.aim",
                        dummy(to),
                        dummy(from)
                    )?;
                }
                Input::Pause { id } | Input::Resume { id } | Input::Cancel { id } => {
                    let key = match a.input {
                        Input::Pause { .. } => "pause",
                        Input::Resume { .. } => "resume",
                        _ => "cancel",
                    };
                    writeln!(
                        out,
                        "execute as @e[tag=N.cast,scores={{N.id={id}}}] at @s run function N:{key}_one"
                    )?;
                }
            }
        }
        let mut dispatch = String::new();
        for (t, s) in rows {
            self.emit(&format!("inputs/{t}"), &s);
            writeln!(
                dispatch,
                "execute if score #clock N.b matches {t} run function N:inputs/{t}"
            )?;
        }
        writeln!(
            dispatch,
            "execute if score #clock N.b matches {} as @e[tag=N.cast,scores={{N.pause=1}}] run function N:cancel_one",
            p.doc.length
        )?;
        self.emit("inputs", &dispatch);
        Ok(())
    }
}
