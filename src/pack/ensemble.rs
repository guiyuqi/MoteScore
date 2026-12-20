//! A single tick entry point is essential. Independent pack tick functions
//! would let the first skill spend the other skills' contour allowance.
use super::*;
use crate::skill::{
    Plan,
    fidelity::{Mode, passes},
};

/// Lend the lesser of the member's remaining allowance and the common
/// balance. Return unspent credit immediately, for both currencies.
pub(super) fn phase(
    files: &mut Files,
    hub: &str,
    sub: &str,
    name: &str,
    root: &mut String,
) -> Result<()> {
    let b = format!("{sub}.b");
    let mut before = String::new();
    let mut after = String::new();
    for (key, local) in [("free", "left"), ("quota", "room")] {
        writeln!(
            before,
            "scoreboard players operation #{key} {b} = #{local} {b}
scoreboard players operation #{key} {b} < #{key} {hub}.b
scoreboard players operation #{local} {b} -= #{key} {b}
scoreboard players operation #{key} {hub}.b -= #{key} {b}"
        )?;
        writeln!(
            after,
            "scoreboard players operation #{local} {b} += #{key} {b}
scoreboard players operation #{key} {hub}.b += #{key} {b}"
        )?;
    }
    let path = format!("{sub}/{name}");
    function(
        files,
        hub,
        &path,
        &format!("{before}function {sub}:quality/{name}\n{after}"),
    );
    let gate = if name == "start" {
        format!("entity @e[tag={sub}.actor]")
    } else {
        format!("score #lock {b} matches 1")
    };
    writeln!(root, "execute if {gate} run function {hub}:{path}")?;
    Ok(())
}

pub fn ensemble(hub: &str, plans: &[Plan], commands: u32, requests: u32) -> Result<Artifact> {
    namespace(hub)?;
    ensure!(
        hub.len() <= 8 && (2..=8).contains(&plans.len()),
        "共享包需 2–8 个技能，命名空间最多 8 字符"
    );
    ensure!(
        (1..=16384).contains(&commands) && (1..=2097152).contains(&requests),
        "共享命令或粒子请求上限越界"
    );
    let mut ids = std::collections::BTreeSet::new();
    let mut files = Files::new();
    let mut members = Vec::new();
    let mut load = format!(
        "scoreboard objectives add {hub}.b dummy\nscoreboard players set #lock {hub}.b 0\n"
    );
    let mut spawn = String::new();
    let mut root = format!("execute if score #lock {hub}.b matches 1 run return 0\nexecute ");
    let mut start = String::new();
    let mut rounds: [String; 5] = Default::default();
    let mut end = String::new();
    let (mut min, mut ask) = (0, 0);
    let mut duration = 0;
    for (i, plan) in plans.iter().enumerate() {
        let doc = &plan.doc;
        ensure!(ids.insert(&doc.id), "共享包内技能 ID 重复 {}", doc.id);
        let q = doc
            .quality
            .filter(|q| q.mode == Mode::Dynamic)
            .with_context(|| format!("{} 需要启用动态调度", doc.id))?;
        let sub = format!("{hub}{}", i + 1);
        let artifact = plan.compile(&sub)?;
        let stats = artifact.stats;
        let a = stats["quality"]["minimum_commands"].as_u64().unwrap();
        let b = stats["quality"]["minimum_requests"].as_u64().unwrap();
        min += a;
        ask += b;
        duration = duration.max(plan.period * doc.training.rounds);
        members.push(json!({"id":doc.id,"namespace":sub,"revision":plan.revision,"commands":doc.budget,"requests":q.requests,"minimum_commands":a,"minimum_requests":b}));
        let prefix = format!("data/{sub}/");
        let own = format!("{prefix}function/dispatch.mcfunction");
        files.extend(
            artifact
                .files
                .into_iter()
                .filter(|(k, _)| k.starts_with(&prefix) && k != &own),
        );
        writeln!(load, "function {sub}:load")?;
        writeln!(spawn, "function {sub}:spawn")?;
        write!(root, "unless entity @e[tag={sub}.actor] ")?;
        writeln!(
            start,
            "scoreboard players set #left {sub}.b {}\nscoreboard players set #room {sub}.b {}",
            doc.budget, q.requests
        )?;
        phase(&mut files, hub, &sub, "start", &mut start)?;
        for (n, pass) in rounds.iter_mut().enumerate().take(passes(q)) {
            phase(&mut files, hub, &sub, &format!("pass/{n}"), pass)?;
        }
        writeln!(
            end,
            "execute if score #lock {sub}.b matches 1 run function {sub}:quality/end"
        )?;
    }
    ensure!(
        min <= u64::from(commands) && ask <= u64::from(requests),
        "共享预算不足，按各技能排练保底峰值相加至少需要 {min} 条命令、{ask} 颗请求"
    );
    writeln!(
        root,
        "run return 0
scoreboard players set #lock {hub}.b 1
scoreboard players set #free {hub}.b {commands}
scoreboard players set #quota {hub}.b {requests}
{start}{}{end}scoreboard players set #used {hub}.b {commands}
scoreboard players operation #used {hub}.b -= #free {hub}.b
scoreboard players set #ask {hub}.b {requests}
scoreboard players operation #ask {hub}.b -= #quota {hub}.b
scoreboard players operation #peak {hub}.b > #used {hub}.b
scoreboard players operation #maxreq {hub}.b > #ask {hub}.b
scoreboard players set #lock {hub}.b 0",
        rounds.concat()
    )?;
    for (tag, name, body) in [("load", "load", load), ("tick", "dispatch", root)] {
        files.insert(
            format!("data/minecraft/tags/function/{tag}.json"),
            pretty(json!({"values":[format!("{hub}:{name}")]})),
        );
        function(&mut files, hub, name, &body);
    }
    function(&mut files, hub, "spawn", &spawn);
    files.insert(
        "pack.mcmeta".into(),
        pretty(json!({"pack":{"pack_format":81,"description":"MCFX / Shared skill budget"}})),
    );
    let stats = json!({"ensemble":members,"commands":commands,"requests":requests,"minimum_commands":min,"minimum_requests":ask});
    let outputs: BTreeMap<_, _> = files.iter().map(|(k, v)| (k, hash(v.as_bytes()))).collect();
    files.insert(MANIFEST.into(),pretty(json!({"generator":GENERATOR,"compiler_version":env!("CARGO_PKG_VERSION"),"backend":"ensemble","namespace":hub,"id":hub,"minecraft_version":"1.21.8","pack_format":81,"duration_ticks":duration,"loop":false,"stats":stats,"outputs":outputs})));
    Ok(Artifact { files, stats })
}

#[test]
fn one_tick_root_reserves_all_floors_before_any_detail() -> Result<()> {
    use crate::skill::Skill;
    let plans = [
        Skill::veil(1, 2).resolve(None)?,
        Skill::veil(2, 2).resolve(None)?,
    ];
    let a = ensemble("vs", &plans, 23, 30)?;
    let root = &a.files["data/vs/function/dispatch.mcfunction"];
    assert!(root.find("vs:vs2/pass/0").unwrap() < root.find("vs:vs1/pass/1").unwrap());
    assert!(
        !a.files
            .contains_key("data/vs1/function/dispatch.mcfunction")
    );
    assert_eq!(
        a.files["data/minecraft/tags/function/tick.json"],
        pretty(json!({"values":["vs:dispatch"]}))
    );
    let single = plans[0].compile("one")?;
    let dispatch = &single.files["data/one/function/dispatch.mcfunction"];
    assert!(
        dispatch.find("function one:quality/start").unwrap() < dispatch.find("add #scans").unwrap()
    );
    Ok(())
}
