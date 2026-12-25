//! Compile the same causal order as the editor. Markers own their event
//! snapshots. Scoreboard scratch registers only live for one synchronous call.
use super::*;
mod fidelity;
mod zone;
use crate::flight::{Motion, chain::Tree};
use crate::skill::{Action, Plan, Signal};
use flight::chain;

pub(super) fn guide_key(i: usize, site: &crate::effect::Site<'_>) -> String {
    format!(
        "guide/{i}/{}",
        &hash(format!("{} {}", site.emitter, particle(site)).as_bytes())[..20]
    )
}
const FIELDS: [(&str, &str); 10] = [
    ("cast", "ref"),
    ("caster", "src"),
    ("target", "dst"),
    ("victim", "victim"),
    ("parent", "parent"),
    ("index", "idx"),
    ("seed", "seed"),
    ("speed", "speed"),
    ("normal", "normal"),
    ("mode", "mode"),
];

impl Plan {
    fn enqueue(&self, ns: &str, id: Option<&str>, signal: Signal) -> String {
        self.children(id, signal)
            .map(|j| format!("execute summon minecraft:marker run function {ns}:skill/open/{j}\n"))
            .collect()
    }
    pub fn compile(&self, ns: &str) -> Result<Artifact> {
        namespace(ns)?;
        ensure!(
            self.children(None, Signal::Start).next().is_some(),
            "请启用至少一个从施法开始的轨道"
        );
        let tree = Tree::build(&self.flight)?;
        let linked = !tree.nodes.is_empty();
        let (mut files, init, reset_if) = flight::base(ns, &self.doc.label, linked, true)?;
        let b = format!("{ns}.b");
        let tr = &self.doc.training;
        let period = self.period;
        let duration = tr.rounds * period;
        let mut dispatch = format!(
            "execute if score #lock {b} matches 1 run return 0
execute unless entity @e[tag={ns}.actor] run return 0
scoreboard players set #lock {b} 1
scoreboard players set #ops {b} 0
scoreboard players set #used {b} 0
scoreboard players set #ask {b} 0
scoreboard players set #active {b} 0
scoreboard players set #inair {b} 0
scoreboard players set #obj {b} 0
{}execute as @e[tag={ns}.instance,tag=!{ns}.pause,scores={{{ns}.wave=0}}] at @s run function {ns}:wave
execute as @e[tag={ns}.cast,tag=!{ns}.pause] at @s run function {ns}:skill/clock
",
            if self.doc.quality.is_some(){String::new()}else{format!("scoreboard players set #free {b} {}\nscoreboard players set #quota {b} 2147483647\n",self.doc.budget)}
        );
        self.casts(&mut files, ns, &init, &reset_if)?;
        controls(&mut files, ns)?;
        let tracing = self
            .doc
            .tracks
            .iter()
            .any(|k| matches!(k.action, Action::Zone(_)));
        if tracing || !tr.targets.is_empty() {
            zone::shared(self, &mut files, ns, &mut dispatch)?;
        }
        if linked {
            chain::begin(ns, &mut dispatch)?;
        }
        let lanes = if self.lanes.is_empty() {
            vec![]
        } else {
            self.flight.plans()?
        };
        for &i in &self.order {
            self.track(&mut files, ns, i, &init)?;
            writeln!(
                dispatch,
                "execute as @e[tag={ns}.note{i},tag=!{ns}.pause] at @s run function {ns}:skill/tick/{i}"
            )?;
            if let Some(&lane) = self.lanes.get(&i) {
                let n = lane + 1;
                flight::lane(
                    &mut files,
                    ns,
                    n,
                    &self.flight.shots[lane],
                    &lanes[lane],
                    (&init, &reset_if, true),
                    &tree,
                )?;
                self.contacts(&mut files, ns, i, n)?;
                writeln!(
                    dispatch,
                    "execute as @e[tag={ns}.u{n},tag=!{ns}.pause] at @s run function {ns}:step/{n}"
                )?;
            }
        }
        if linked {
            chain::compile(&mut files, ns, &self.flight, &tree, &mut dispatch)?;
        }
        let mut wrapper = None;
        if let Some(q) = self.doc.quality {
            wrapper = Some(fidelity::stages(self, &mut files, ns, q, &dispatch)?);
            dispatch =
                format!("kill @e[tag={ns}.expire]\ntag @e[tag={ns}.ready] remove {ns}.ready\n");
        }
        if !lanes.is_empty() {
            dispatch.push_str(&flight::ccd::history(ns));
        }
        if !tr.targets.is_empty() {
            writeln!(dispatch, "kill @e[type=minecraft:marker,tag={ns}.sample]")?;
        }
        writeln!(
            dispatch,
            "execute as @e[tag={ns}.owned] run scoreboard players add #obj {b} 1
execute as @e[tag={ns}.cast,tag=!{ns}.pause] run function {ns}:skill/advance
execute as @e[tag={ns}.instance,tag=!{ns}.pause] run function {ns}:advance
scoreboard players operation #peak {b} > #used {b}
scoreboard players operation #total {b} += #used {b}
scoreboard players operation #max {b} > #active {b}
scoreboard players operation #maxreq {b} > #ask {b}
scoreboard players operation #peakops {b} > #ops {b}
scoreboard players operation #work {b} += #ops {b}
scoreboard players operation #objects {b} > #obj {b}
scoreboard players set #lock {b} 0"
        )?;
        if let Some(body) = wrapper {
            function(&mut files, ns, "quality/end", &dispatch);
            function(&mut files, ns, "dispatch", &body);
        } else {
            function(&mut files, ns, "dispatch", &dispatch);
        }
        function(
            &mut files,
            ns,
            "advance",
            &format!(
                "scoreboard players add @s {ns}.t 1
scoreboard players add @s {ns}.wave 1
execute if score @s {ns}.wave matches {period}.. run scoreboard players set @s {ns}.wave 0
execute if score @s {ns}.t matches {duration}.. run kill @s\n"
            ),
        );
        let run = self.simulate()?;
        let mut stats = run.playback.stats.clone();
        if let Some(t) = run.quality.iter().position(|l| l.missing > 0) {
            if self
                .doc
                .quality
                .is_some_and(|q| q.mode == crate::skill::fidelity::Mode::Static)
            {
                anyhow::bail!("第 {t} 刻静态档位超出预算，请降低档位或使用动态调度");
            }
            anyhow::bail!(
                "第 {t} 刻关键轮廓预算不足，排练最低需 {} 条命令、{} 颗请求，请调整预算或保底",
                stats["quality"]["minimum_commands"],
                stats["quality"]["minimum_requests"]
            );
        }
        stats["battle"] = json!({"version":1,"mode":"dynamic","flight":true,"skill":true,"rounds":tr.rounds,"commands":self.doc.budget});
        if tracing {
            stats["battle"]["areas"] = json!(true);
            let mut codes = run.codes(tr.rounds);
            codes.truncate(4096);
            stats["battle"]["decisions"] = json!(codes);
        }
        if linked {
            stats["battle"]["chain"] = json!(true);
        }
        stats["runtime_function_lines"] = json!(flight::meter(&mut files, ns)?);
        let outputs: BTreeMap<_, _> = files.iter().map(|(k, v)| (k, hash(v.as_bytes()))).collect();
        files.insert(MANIFEST.into(),pretty(json!({"generator":GENERATOR,"compiler_version":env!("CARGO_PKG_VERSION"),
           "backend":"scene","namespace":ns,"id":self.doc.id,"minecraft_version":"1.21.8","pack_format":81,"duration_ticks":duration,
           "loop":false,"skill_sha256":self.revision,"stats":stats,"outputs":outputs})));
        Ok(Artifact { files, stats })
    }
    fn casts(&self, files: &mut Files, ns: &str, init: &str, reset_if: &str) -> Result<()> {
        let b = format!("{ns}.b");
        let tr = &self.doc.training;
        let mut wave = format!(
            "scoreboard players operation #group {b} = @s {ns}.id
scoreboard players set #mode {b} 0
scoreboard players set #target {b} 0\n"
        );
        for slot in 0..tr.instances {
            let yaw = num(tr.yaw(slot as usize));
            let x = num((slot as f64 - (tr.instances - 1) as f64 * 0.5) * tr.spacing);
            writeln!(
                wave,
                "scoreboard players set #seed {b} {}\nexecute positioned ~{x} ~ ~-6 rotated {yaw} 0 summon minecraft:marker run function {ns}:skill/cast",
                self.doc.seed + slot
            )?;
        }
        function(files, ns, "wave", &wave);
        function(
            files,
            ns,
            "skill/cast",
            &format!(
                "{init}tag @s add {ns}.cast
tp @s ~ ~ ~ ~ ~
scoreboard players operation @s {ns}.ref = #group {b}
scoreboard players operation @s {ns}.mode = #mode {b}
scoreboard players operation @s {ns}.seed = #seed {b}
scoreboard players operation @s {ns}.dst = #target {b}
execute if score #mode {b} matches 0 store result score #caller {b} run function {ns}:identify
scoreboard players operation @s {ns}.src = #caller {b}
scoreboard players set @s {ns}.power {}
scoreboard players set @s {ns}.until {}
scoreboard players add #starts {b} 1\n",
                self.doc.power, self.period
            ),
        );
        for (mode, name) in [(1, "live"), (2, "external")] {
            function(files,ns,name,&format!("execute unless entity @s run return fail
execute if score #lock {b} matches 1 run return fail
{reset_if}execute store result score #caller {b} run function {ns}:identify
scoreboard players set #target {b} 0
tag @s add {ns}.self
execute unless score @s {ns}.pick matches 0.. at @s as @e[tag={ns}.target,tag=!{ns}.self,tag=!{ns}.owned,sort=nearest,limit=1,distance=..64] store result score #target {b} run function {ns}:identify
execute if score @s {ns}.pick matches 1.. run scoreboard players operation #target {b} = @s {ns}.pick
scoreboard players reset @s {ns}.pick
tag @s remove {ns}.self
scoreboard players set #mode {b} {mode}
scoreboard players set #group {b} 0
scoreboard players set #seed {b} {}
execute at @s summon minecraft:marker run function {ns}:skill/cast
return run scoreboard players get #next {b}\n",self.doc.seed));
        }
        function(
            files,
            ns,
            "skill/source",
            &format!(
                "scoreboard players operation #cast {b} = @s {ns}.id
scoreboard players operation #mode {b} = @s {ns}.mode
scoreboard players operation #caster {b} = @s {ns}.src
scoreboard players operation #target {b} = @s {ns}.dst
scoreboard players operation #seed {b} = @s {ns}.seed
scoreboard players operation #power {b} = @s {ns}.power\n"
            ),
        );
        let mut clock = format!("scoreboard players add #active {b} 1\n");
        if let Some(t) = tr.interrupt {
            writeln!(
                clock,
                "execute if score @s {ns}.mode matches 0 if score @s {ns}.t matches {t} run return run function {ns}:skill/kill"
            )?;
        }
        writeln!(
            clock,
            "execute unless score @s {ns}.t matches 0 run return 0
function {ns}:skill/source
scoreboard players set #victim {b} 0
scoreboard players set #parent {b} 0
scoreboard players set #index {b} 0
scoreboard players set #speed {b} 0
scoreboard players set #normal {b} 0
{}",
            self.enqueue(ns, None, Signal::Start)
        )?;
        function(files, ns, "skill/clock", &clock);
        function(
            files,
            ns,
            "skill/advance",
            &format!(
                "scoreboard players add @s {ns}.t 1
execute if score @s {ns}.t >= @s {ns}.until run function {ns}:skill/finish\n"
            ),
        );
        Ok(())
    }
}

fn controls(files: &mut Files, ns: &str) -> Result<()> {
    let b = format!("{ns}.b");
    function(
        files,
        ns,
        "skill/finish",
        &format!(
            "scoreboard players operation #cast {b} = @s {ns}.id
execute as @e[tag={ns}.note] if score @s {ns}.ref = #cast {b} run kill @s
execute as @e[tag={ns}.unit] if score @s {ns}.ref = #cast {b} run function {ns}:skill/cancel
scoreboard players add #done {b} 1
kill @s\n"
        ),
    );
    function(
        files,
        ns,
        "skill/cancel",
        &format!(
            "execute unless entity @s[tag={ns}.hold] run scoreboard players add #canceled {b} 1
function {ns}:retire\n"
        ),
    );
    function(
        files,
        ns,
        "skill/kill",
        &format!("scoreboard players add #cut {b} 1\nfunction {ns}:skill/finish\n"),
    );
    for (cmd, verb) in [("pause", "add"), ("resume", "remove"), ("kill", "")] {
        let act = if cmd == "kill" {
            "kill @s".into()
        } else {
            let tag = format!("tag @s {verb} {ns}.pause");
            function(
                files,
                ns,
                &format!("skill/unit/{cmd}"),
                &format!(
                    "{tag}
scoreboard players operation #ship {b} = @s {ns}.id
execute as @e[tag={ns}.fx] if score @s {ns}.ref = #ship {b} run {tag}\n"
                ),
            );
            function(
                files,
                ns,
                &format!("skill/{cmd}"),
                &format!(
                    "{tag}
scoreboard players operation #cast {b} = @s {ns}.id
execute as @e[tag={ns}.note] if score @s {ns}.ref = #cast {b} run {tag}
execute as @e[tag={ns}.unit] if score @s {ns}.ref = #cast {b} run function {ns}:skill/unit/{cmd}\n"
                ),
            );
            tag
        };
        function(
            files,
            ns,
            cmd,
            &format!(
                "$scoreboard players set #which {b} $(id)
execute if score #lock {b} matches 1 run return fail
execute unless score #which {b} matches 1.. run return fail
execute as @e[tag={ns}.cast] if score @s {ns}.ref = #which {b} run function {ns}:skill/{cmd}
execute as @e[tag={ns}.cast] if score @s {ns}.id = #which {b} run function {ns}:skill/{cmd}
execute as @e[tag={ns}.instance] if score @s {ns}.id = #which {b} run {act}\n"
            ),
        );
    }
    function(files,ns,"power",&format!("$scoreboard players set #which {b} $(id)
$scoreboard players set #value {b} $(value)
execute if score #lock {b} matches 1 run return fail
execute unless score #value {b} matches 0..1000 run return fail
execute as @e[tag={ns}.cast] if score @s {ns}.id = #which {b} run scoreboard players operation @s {ns}.power = #value {b}\n"));
    Ok(())
}
impl Plan {
    fn track(&self, files: &mut Files, ns: &str, i: usize, init: &str) -> Result<()> {
        let b = format!("{ns}.b");
        let k = &self.doc.tracks[i];
        let last = self.duration[i] - 1;
        let mut open = format!(
            "{init}tag @s add {ns}.note
tag @s add {ns}.note{i}
tp @s ~ ~ ~ ~ ~
scoreboard players set @s {ns}.t -{}\n",
            k.delay
        );
        let mut tick=format!("execute if score @s {ns}.t matches ..-1 run return run scoreboard players add @s {ns}.t 1
execute if entity @s[tag={ns}.armed] run return 0\n");
        for (key, obj) in FIELDS {
            writeln!(
                open,
                "scoreboard players operation @s {ns}.{obj} = #{key} {b}"
            )?;
            writeln!(
                tick,
                "scoreboard players operation #{key} {b} = @s {ns}.{obj}"
            )?;
        }
        function(files, ns, &format!("skill/open/{i}"), &open);
        writeln!(tick,"scoreboard players set #power {b} -1
execute as @e[tag={ns}.cast] if score @s {ns}.id = #cast {b} run scoreboard players operation #power {b} = @s {ns}.power
execute if score @s {ns}.t matches 0 unless score #power {b} matches {}.. run return run kill @s",k.min_power)?;
        let mut begin = String::new();
        let mut finish = "kill @s\n".to_owned();
        let mut paint = String::new();
        match &k.action{
            Action::Power{value}=>writeln!(begin,"scoreboard players set #power {b} {value}
execute as @e[tag={ns}.cast] if score @s {ns}.id = #cast {b} run scoreboard players set @s {ns}.power {value}")?,
            Action::Zone(z)=>{
                ensure!(!z.callback.starts_with(&format!("{ns}:")),"区域回调不能指向技能自身");
                writeln!(begin,"execute unless score #mode {b} matches 2 run scoreboard players add #zones {b} 1")?;
                paint=zone::track(self,files,ns,i,z)?;
                finish=format!("scoreboard players operation #zone {b} = @s {ns}.id\nexecute as @e[tag={ns}.memory] if score @s {ns}.ref = #zone {b} run kill @s\nkill @s\n");
            }
            Action::Area{radius,callback}=>{
                // The zone is an event even when there are no matching targets.
                writeln!(begin,"execute unless score #mode {b} matches 2 run scoreboard players add #zones {b} 1")?;
                if !callback.is_empty(){
                    ensure!(!callback.starts_with(&format!("{ns}:")),"区域回调不能指向技能自身");
                    writeln!(begin,"execute if score #mode {b} matches 1 positioned ~ ~-1 ~ as @e[tag={ns}.hurt,tag=!{ns}.owned,distance=..{}] unless score @s {ns}.bind = #caster {b} positioned ~ ~1 ~ run function {ns}:skill/area/{i}
scoreboard players operation #victim {b} = @s {ns}.victim",num(*radius))?;
                    function(files,ns,&format!("skill/area/{i}"),&format!("execute store result score #victim {b} run function {ns}:identify\nfunction {callback}\n"));
                }
            }
            Action::Callback{function:hook}=>{
                writeln!(begin,"execute unless score #mode {b} matches 2 run scoreboard players add #hooks {b} 1")?;
                if !hook.is_empty(){
                    ensure!(!hook.starts_with(&format!("{ns}:")),"回调不能指向技能自身");
                    writeln!(begin,"execute if score #mode {b} matches 1 run function {hook}")?;
                }
            }
            Action::Visual{..}|Action::Warning(_) if self.doc.quality.is_some()=>{
                paint=fidelity::queue(self,ns,i);
                finish=format!("tag @s add {ns}.expire\n");
            }
            Action::Visual{..}|Action::Warning(_)=>{
                if k.style_count()>1{
                    writeln!(paint,"scoreboard players operation #look {b} = #seed {b}\nscoreboard players remove #look {b} {}\nscoreboard players set #cycle {b} {}\nscoreboard players operation #look {b} %= #cycle {b}",self.doc.seed,k.style_count())?;
                }
                for slot in 0..k.style_count().max(1) {
                let mut gate=if k.style_count()>1{format!(" if score #look {b} matches {slot}")}else{String::new()};
                if let Some(n)=k.paint_slot{write!(gate," if score #seed {b} matches {}",self.doc.seed+n-1)?;}
                for (t,base) in self.visuals[&i].iter().enumerate(){
                    let styled=k.styled(slot,base);
                    let points=styled.as_ref();
                    if points.is_empty(){continue;}
                    let count=points.len();
                    let req:u32=points.iter().map(|p|p.dust.count.max(1)).sum();
                    let mut body=format!("execute unless score #free {b} matches {count}.. run return run scoreboard players add #dropped {b} {count}
scoreboard players remove #free {b} {count}
scoreboard players add #used {b} {count}
scoreboard players add #ask {b} {req}\n");
                    for site in points{let mut cmd=particle(site);if matches!(k.action,Action::Warning(_)){cmd=cmd.replace(" ~"," ^");}body.push_str(&cmd);}
                    let name=format!("skill/paint/{}",&hash(body.as_bytes())[..20]);
                    function(files,ns,&name,&body);
                    writeln!(paint,"execute if score @s {ns}.t matches {t}{gate} run function {ns}:{name}")?;
                }
                }
            }
            Action::Projectile{..}=>{
                let lane=self.lanes[&i];
                let n=lane+1;
                let h=num(self.flight.shots[lane].height);
                finish=format!("execute if score #mode {b} matches 2 run return run tag @s add {ns}.armed
scoreboard players operation #owner {b} = #cast {b}
scoreboard players operation #caller {b} = #caster {b}
scoreboard players operation #aim {b} = #target {b}
execute if score #mode {b} matches 0 summon minecraft:marker run function {ns}:mock/{n}
execute if score #mode {b} matches 1 positioned ~ ~{h} ~ summon minecraft:marker run function {ns}:start/{n}
kill @s\n");
            }
        }
        writeln!(
            begin,
            "scoreboard players operation #parent {b} = @s {ns}.id\n{}",
            self.enqueue(ns, Some(&k.id), Signal::Start)
        )?;
        function(files, ns, &format!("skill/start/{i}"), &begin);
        writeln!(
            tick,
            "execute if score @s {ns}.t matches 0 run function {ns}:skill/start/{i}"
        )?;
        tick.push_str(&paint);
        if !self.lanes.contains_key(&i) {
            writeln!(tick,"execute if score @s {ns}.t matches ..{} unless score @s {ns}.t matches {last} run return run scoreboard players add @s {ns}.t 1
scoreboard players operation #parent {b} = @s {ns}.id\n{}",last,self.enqueue(ns,Some(&k.id),Signal::End))?;
        }
        tick.push_str(&finish);
        function(files, ns, &format!("skill/tick/{i}"), &tick);
        Ok(())
    }
}

impl Plan {
    fn contacts(&self, files: &mut Files, ns: &str, i: usize, n: usize) -> Result<()> {
        let b = format!("{ns}.b");
        let k = &self.doc.tracks[i];
        let shot = &self.flight.shots[n - 1];
        let root = format!("@e[tag={ns}.current,limit=1]");
        for event in [Signal::Hit, Signal::Block, Signal::Lost, Signal::End] {
            let key = event.key();
            let emit = self.enqueue(ns, Some(&k.id), event);
            let mut body=format!("execute as @e[tag={ns}.cast] if score @s {ns}.id = #owner {b} run function {ns}:skill/source
scoreboard players operation #parent {b} = #ship {b}
scoreboard players operation #index {b} = {root} {ns}.count
scoreboard players operation #target {b} = {root} {ns}.dst
scoreboard players set #normal {b} 0
scoreboard players set #victim {b} 0\n");
            if event == Signal::Hit {
                writeln!(
                    body,
                    "execute store result score #victim {b} run function {ns}:identify"
                )?;
            }
            if event == Signal::Block {
                writeln!(body,"execute unless entity @s[tag={ns}.real] run scoreboard players set #normal {b} -3
execute unless entity @s[tag={ns}.real] store result score #coord {b} run data get entity @s Pos[1] 64
execute unless entity @s[tag={ns}.real] if score #coord {b} < @s {ns}.floor run scoreboard players set #normal {b} 2")?;
                for (face, xyz) in [
                    (2, "~ ~0.2 ~"),
                    (-2, "~ ~-0.2 ~"),
                    (1, "~0.2 ~ ~"),
                    (-1, "~-0.2 ~ ~"),
                    (3, "~ ~ ~0.2"),
                    (-3, "~ ~ ~-0.2"),
                ] {
                    writeln!(
                        body,
                        "execute if entity @s[tag={ns}.real] if score #normal {b} matches 0 if block {xyz} #{ns}:pass run scoreboard players set #normal {b} {face}"
                    )?;
                }
            }
            let path = format!("skill/notify/{i}/{key}");
            function(files, ns, &path, &emit);
            let mut ranges: Vec<(u32, u32, i32, String)> = vec![];
            for t in 0..shot.ticks {
                let v = shot.delta(t);
                let speed = (libm::sqrt(v.iter().map(|x| x * x).sum()) * 1000.).round() as i32;
                let [x, y, z] = v.map(num);
                let facing = if shot.motion == Motion::Homing || speed == 0 {
                    String::new()
                } else {
                    format!("facing ^{x} ^{y} ^{z} ")
                };
                if let Some(prev) = ranges.last_mut()
                    && prev.2 == speed
                    && prev.3 == facing
                {
                    prev.1 = t;
                } else {
                    ranges.push((t, t, speed, facing));
                }
            }
            for (a, z, speed, facing) in ranges {
                writeln!(body,"execute if score #age {b} matches {a}..{z} run scoreboard players set #speed {b} {speed}
execute if score #age {b} matches {a}..{z} {facing}run function {ns}:{path}")?;
            }
            function(files, ns, &format!("skill/event/{n}/{key}"), &body);
            // Only an armed, unpaused external cue may consume a signal. Keep
            // the caller's position and rotation when switching executors.
            let matched = format!(
                "as @e[tag={ns}.note{i},tag={ns}.armed,tag=!{ns}.pause] if score @s {ns}.ref = #which {b}"
            );
            let victim = if event == Signal::Hit {
                format!(
                    "execute unless entity @s run return fail\nexecute store result score #input {b} run function {ns}:identify"
                )
            } else {
                format!("scoreboard players set #input {b} 0")
            };
            function(
                files,
                ns,
                &format!("signal/{}/{key}", k.id),
                &format!(
                    "$scoreboard players set #which {b} $(id)
execute if score #lock {b} matches 1 run return fail
scoreboard players set #matches {b} 0
execute {matched} run scoreboard players add #matches {b} 1
execute unless score #matches {b} matches 1 run return fail
{victim}
execute {matched} run function {ns}:skill/accept/{i}/{key}
return 1\n"
                ),
            );
            function(files,ns,&format!("skill/accept/{i}/{key}"),&format!("execute as @e[tag={ns}.cast] if score @s {ns}.id = #which {b} run function {ns}:skill/extend
scoreboard players operation #parent {b} = @s {ns}.id
scoreboard players operation #victim {b} = #input {b}
scoreboard players set #index {b} {}
scoreboard players set #normal {b} 0
scoreboard players set #speed {b} 0
scoreboard players add #signals {b} 1
function {ns}:{path}
kill @s\n",u32::from(event==Signal::Hit)));
        }
        function(
            files,
            ns,
            "skill/extend",
            &format!(
                "function {ns}:skill/source
scoreboard players operation @s {ns}.until = @s {ns}.t
scoreboard players add @s {ns}.until {}\n",
                self.period
            ),
        );
        Ok(())
    }
}
