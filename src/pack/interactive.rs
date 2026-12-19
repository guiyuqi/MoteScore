//! Per-instance controls. The timeline position is latched before dispatch, so
//! a callback may request a transition without firing the next section twice.
use super::*;
use crate::scene::{Scene, runtime::Exit};

fn by_id(ns: &str, cmd: &str) -> String {
    format!("scoreboard players reset #target {ns}.id
$scoreboard players set #target {ns}.id $(id)
execute if score #target {ns}.id matches 1.. as @e[tag={ns}.instance] if score @s {ns}.id = #target {ns}.id at @s run {cmd}
scoreboard players reset #target {ns}.id
")
}
pub(super) fn install(
    files: &mut Files,
    scene: &Scene,
    ns: &str,
    prefix: &str,
    body: &str,
) -> Result<()> {
    let r = &scene.runtime;
    let duration = scene.duration_ticks;
    let path = |key: &str| format!("data/{ns}/function/{key}.mcfunction");
    let mut load = String::new();
    let mut init = String::new();
    let mut reset = String::new();
    for (name, value) in ["pos", "at", "demo", "hits", "last"]
        .into_iter()
        .map(|k| (k.to_owned(), 0))
        .chain(
            r.params
                .iter()
                .enumerate()
                .map(|(i, p)| (format!("p{i}"), p.default)),
        )
    {
        writeln!(load, "scoreboard objectives add {ns}.{name} dummy")?;
        writeln!(init, "scoreboard players set @s {ns}.{name} {value}")?;
        writeln!(reset, "scoreboard players reset @s {ns}.{name}")?;
    }
    writeln!(load, "scoreboard objectives add {ns}.calls dummy")?;
    for (i, h) in r.hooks.iter().enumerate() {
        writeln!(load, "scoreboard players add #{} {ns}.calls 0", h.id)?;
        let mut script = format!(
            "scoreboard players add @s {ns}.hits 1\nscoreboard players set @s {ns}.last {}\nscoreboard players add #{} {ns}.calls 1\n",
            i + 1,
            h.id
        );
        if !h.function.is_empty() {
            ensure!(
                !h.function.starts_with(prefix),
                "回调不能直接调用生成的播放器内部函数"
            );
            writeln!(script, "function {}", h.function)?;
        }
        function(files, ns, &format!("hooks/{}", h.id), &script);
    }
    files.get_mut(&path("load")).unwrap().push_str(&load);
    files.get_mut(&path("init")).unwrap().push_str(&init);
    files
        .get_mut(&path("cleanup"))
        .unwrap()
        .insert_str(0, &reset);
    let manual = files[&path("spawn")].clone();
    files.insert(path("manual"), manual);
    let mut script = String::new();
    for (i, d) in r.demos.iter().enumerate() {
        let number = i + 1;
        let spawn = format!(
            "execute if score #next {ns}.id matches 2147483647 run return fail
execute summon minecraft:marker run function {prefix}demo_init/{id}
return run scoreboard players get #next {ns}.id
",
            id = d.id
        );
        function(files, ns, &format!("demo/{}", d.id), &spawn);
        function(
            files,
            ns,
            &format!("demo_init/{}", d.id),
            &format!("function {prefix}init\nscoreboard players set @s {ns}.demo {number}\n"),
        );
        if r.autoplay.as_ref() == Some(&d.id) {
            function(files, ns, "spawn", &spawn);
        }
        let mut actions = String::new();
        for k in &d.changes {
            writeln!(
                actions,
                "execute if score @s {ns}.t matches {} run scoreboard players set @s {ns}.p{} {}",
                k.tick,
                r.param(&k.param).unwrap(),
                k.value
            )?;
        }
        writeln!(
            actions,
            "execute if score @s {ns}.t matches {} run scoreboard players set @s {ns}.pos {}",
            d.at,
            r.start(&d.section).unwrap()
        )?;
        function(files, ns, &format!("script/{}", d.id), &actions);
        writeln!(
            script,
            "execute if score @s {ns}.demo matches {number} run function {prefix}script/{}",
            d.id
        )?;
    }
    for (i, p) in r.params.iter().enumerate() {
        let param = format!("{ns}.p{i}");
        let setter = format!(
            "scoreboard players reset #value {param}
$scoreboard players set #value {param} $(value)
{}scoreboard players reset #value {param}
",
            by_id(
                ns,
                &format!(
                    "execute if score #value {param} matches {}..{} run scoreboard players operation @s {param} = #value {param}",
                    p.min, p.max
                )
            )
        );
        function(files, ns, &format!("param/{}", p.id), &setter);
    }
    if !r.params.is_empty() {
        function(
            files,
            ns,
            "set_param",
            &format!("$function {prefix}param/$(param) {{id:$(id),value:$(value)}}\n"),
        );
    }
    for name in ["pos", "hits", "last", "t"]
        .into_iter()
        .map(str::to_owned)
        .chain((0..r.params.len()).map(|i| format!("p{i}")))
    {
        let query = format!(
            "scoreboard players set #result {ns}.{name} -2147483648\n{}return run scoreboard players get #result {ns}.{name}\n",
            by_id(
                ns,
                &format!("scoreboard players operation #result {ns}.{name} = @s {ns}.{name}")
            )
        );
        let id = name
            .strip_prefix('p')
            .and_then(|s| s.parse::<usize>().ok())
            .map_or(name.clone(), |i| format!("param/{}", r.params[i].id));
        function(files, ns, &format!("get/{id}"), &query);
    }
    writeln!(
        script,
        "scoreboard players operation @s {ns}.at = @s {ns}.pos\nscoreboard players add @s {ns}.pos 1"
    )?;
    if !r.stages.is_empty() {
        function(
            files,
            ns,
            "play_section",
            &format!("$function {prefix}section/$(section) {{id:$(id)}}\n"),
        );
    }
    for (i, s) in r.stages.iter().enumerate() {
        let jump = format!(
            "scoreboard players set @s {ns}.demo 0\nscoreboard players set @s {ns}.pos {}\n",
            s.start
        );
        function(files, ns, &format!("jump/{}", s.id), &jump);
        let action = format!("function {prefix}jump/{}", s.id);
        function(files, ns, &format!("section/{}", s.id), &by_id(ns, &action));
        if matches!(s.id.as_str(), "release" | "interrupt") {
            // Named controls are one-way and idempotent. Explicit play_section
            // is the replay/seek API and intentionally permits a rewind.
            let limit = if s.id == "interrupt" {
                r.start("release").unwrap_or(s.start).min(s.start)
            } else {
                s.start
            };
            if limit > 0 {
                function(
                    files,
                    ns,
                    &s.id,
                    &by_id(
                        ns,
                        &format!(
                            "execute if score @s {ns}.pos matches ..{} run {action}",
                            limit - 1
                        ),
                    ),
                );
            }
        }
        if s.exit != Exit::Next {
            writeln!(
                script,
                "execute if score @s {ns}.at matches {} run scoreboard players set @s {ns}.pos {}",
                r.end(i, duration) - 1,
                r.leave(i, duration)
            )?;
        }
    }
    // A hook can call kill/detach. Never recreate cleared scores afterwards.
    script.push_str(body);
    writeln!(
        script,
        "execute unless entity @s[tag={ns}.instance] run return 0\nscoreboard players add @s {ns}.t 1\nexecute if score @s {ns}.pos matches {duration}.. run function {prefix}cleanup"
    )?;
    function(files, ns, "tick", &script);
    Ok(())
}
