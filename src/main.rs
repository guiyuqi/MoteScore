mod mcp;
use anyhow::{Context, Result, bail};
use mcfx::{
    effect::Effect,
    pack,
    quality::{Policy, totals},
    scene::{Mix, Scene, Source},
};
use serde_json::json;
use std::{env, fs, path::Path};
#[derive(Default)]
struct Options<'a> {
    config: Option<&'a str>,
    namespace: Option<&'a str>,
    output: Option<&'a str>,
    check: bool,
    compact: bool,
    instances: Option<u32>,
    spacing: u32,
    auto: bool,
    distance: Option<f64>,
}
fn options<'a>(mut args: &[&'a str], command: &str) -> Result<Options<'a>> {
    let mut out = Options {
        distance: Some(0.),
        ..Options::default()
    };
    while !args.is_empty() {
        match args {
            ["--namespace", ns, tail @ ..] if command == "build" && out.namespace.is_none() => {
                anyhow::ensure!(!ns.starts_with("--"), "missing --namespace value");
                out.namespace = Some(ns);
                args = tail;
            }
            ["--out", dir, tail @ ..] if command == "build" && out.output.is_none() => {
                anyhow::ensure!(
                    !dir.is_empty() && !dir.starts_with("--"),
                    "missing --out directory"
                );
                out.output = Some(dir);
                args = tail;
            }
            ["--compact", tail @ ..] if command == "build" && !out.compact => {
                out.compact = true;
                args = tail;
            }
            ["--check", tail @ ..] if command == "build" && !out.check => {
                out.check = true;
                args = tail;
            }
            ["--budget", file, tail @ ..] if out.config.is_none() => {
                anyhow::ensure!(
                    !file.is_empty() && !file.starts_with("--"),
                    "missing --budget path"
                );
                out.config = Some(file);
                args = tail;
            }
            ["--instances", n, tail @ ..] if command == "analyze" => {
                out.instances = Some(n.parse()?);
                args = tail;
            }
            ["--spacing", n, tail @ ..] if command == "analyze" => {
                out.auto = *n == "auto";
                if !out.auto {
                    out.spacing = n.parse()?;
                }
                args = tail;
            }
            ["--distance", d, tail @ ..] if command != "build" => {
                if *d == "none" {
                    out.distance = None;
                } else {
                    let value = d.parse::<f64>()?;
                    anyhow::ensure!(value.is_finite() && value >= 0., "invalid distance");
                    out.distance = Some(value);
                }
                args = tail;
            }
            _ => bail!("unexpected option: {}", args[0]),
        }
    }
    if command == "build" {
        anyhow::ensure!(
            out.namespace.is_some() && out.output.is_some(),
            "build requires --namespace NAME and --out DIR"
        );
    }
    Ok(out)
}
fn policy(file: &str, o: &Options<'_>) -> Result<Policy> {
    if let Some(p) = o.config {
        Policy::read(Path::new(p))
    } else {
        Policy::beside(Path::new(file))
    }
}

fn track_command(skill: bool, file: &str, mut args: &[&str]) -> Result<()> {
    let mut project = None;
    let (mut ns, mut out, mut check, mut timeline) = (None, None, false, false);
    let mut profile = None;
    while !args.is_empty() {
        match args {
            ["--profile", p, rest @ ..] if skill => {
                profile = Some(Path::new(p));
                args = rest;
            }
            ["--project", p, rest @ ..] if skill => {
                project = Some(mcfx::project::Project::open(Path::new(p))?);
                args = rest;
            }
            ["--namespace", n, rest @ ..] => {
                ns = Some(*n);
                args = rest;
            }
            ["--out", name, rest @ ..] => {
                out = Some(Path::new(name));
                args = rest;
            }
            ["--check", rest @ ..] => {
                check = true;
                args = rest;
            }
            ["--timeline", rest @ ..] => {
                timeline = true;
                args = rest;
            }
            _ => bail!("未知轨道参数 {}", args[0]),
        }
    }
    let bytes = fs::read(file)?;
    let export = match (ns, out) {
        (Some(ns), Some(path)) => Some((ns, path)),
        (None, None) if !check => None,
        _ => bail!("导出需要 --namespace NAME --out DIR|FILE.zip"),
    };
    let result = if skill {
        let plan = mcfx::skill::Skill::parse(&bytes)?.resolve(project.as_ref())?;
        let audit = profile
            .map(|p| mcfx::observer::Profile::open(p)?.compare_skill(&plan))
            .transpose()?;
        let baked = export
            .map(|(ns, path)| write_artifact(plan.compile(ns)?, path, check))
            .transpose()?;
        let mut data = if timeline {
            let run = plan.simulate()?;
            run.timeline(baked)
        } else if let Some(stats) = baked {
            stats
        } else {
            plan.simulate()?.playback.stats
        };
        if let Some(audit) = audit {
            data["audit"] = serde_json::to_value(audit)?;
        }
        data
    } else {
        let doc = mcfx::flight::Flight::parse(&bytes)?;
        let mut stats = if let Some((ns, path)) = export {
            write_artifact(doc.compile(ns)?, path, check)?
        } else {
            doc.simulate()?.stats
        };
        if timeline {
            stats["ticks"] = json!(doc.simulate()?.rows);
        }
        stats
    };
    println!("{result}");
    Ok(())
}

fn write_artifact(pack: pack::Artifact, path: &Path, check: bool) -> Result<serde_json::Value> {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        pack.write_zip(path, check)?;
    } else {
        pack.write(path, check)?;
    }
    Ok(pack.stats)
}
fn battle_command(file: &str, mut args: &[&str]) -> Result<()> {
    use mcfx::battle::Battle;
    let mut b = Battle::parse(&fs::read(file)?)?;
    let mut dir = Path::new(file).parent().unwrap();
    let (mut ns, mut out, mut check, mut timeline) = (None, None, false, false);
    while !args.is_empty() {
        match args {
            ["--mode", mode, rest @ ..] => {
                b.mode = serde_json::from_value(json!(mode))?;
                args = rest;
            }
            ["--library", path, rest @ ..] => {
                dir = Path::new(path);
                args = rest;
            }
            ["--namespace", name, rest @ ..] => {
                ns = Some(*name);
                args = rest;
            }
            ["--out", path, rest @ ..] => {
                out = Some(Path::new(path));
                args = rest;
            }
            ["--check", rest @ ..] => {
                check = true;
                args = rest;
            }
            ["--timeline", rest @ ..] => {
                timeline = true;
                args = rest;
            }
            _ => bail!("未知战斗参数 {}", args[0]),
        }
    }
    let roster = b.load(dir)?;
    let mut result = match (ns, out) {
        (Some(ns), Some(out)) => {
            let artifact = b.compile(&roster, ns)?;
            if out
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
            {
                artifact.write_zip(out, check)?;
            } else {
                artifact.write(out, check)?;
            }
            artifact.stats
        }
        (None, None) if !check => b.simulate(&roster, None)?.summary,
        _ => bail!("导出需要 --namespace NAME --out DIR|FILE.zip"),
    };
    if timeline {
        result["ticks"] = json!(b.simulate(&roster, None)?.rows);
    }
    println!("{result}");
    Ok(())
}

fn scene_command(file: &str, mut args: &[&str]) -> Result<()> {
    let mut doc = Scene::parse(&fs::read(file)?)?;
    let mut dir = Path::new(file).parent().unwrap();
    let mut ns = None;
    let mut out = None;
    let mut check = false;
    let mut auto = false;
    let mut smart = false;
    let mut segments = false;
    let mut demo = None;
    let mut distance = Some(0.);
    while !args.is_empty() {
        match args {
            ["--demo", name, rest @ ..] if demo.is_none() => {
                demo = Some(*name);
                doc.runtime.autoplay = if *name == "manual" {
                    None
                } else {
                    Some(name.to_string())
                };
                args = rest;
            }
            ["--library", d, rest @ ..] if !d.starts_with("--") => {
                dir = Path::new(d);
                args = rest;
            }
            ["--namespace", v, rest @ ..] if ns.is_none() && !v.starts_with("--") => {
                ns = Some(*v);
                args = rest;
            }
            ["--out", v, rest @ ..] if out.is_none() && !v.starts_with("--") => {
                out = Some(*v);
                args = rest;
            }
            ["--check", rest @ ..] => {
                check = true;
                args = rest;
            }
            ["--segments", rest @ ..] => {
                segments = true;
                args = rest;
            }
            ["--smart", rest @ ..] => {
                smart = true;
                args = rest;
            }
            ["--auto", rest @ ..] => {
                auto = true;
                args = rest;
            }
            ["--distance", v, rest @ ..] => {
                distance = if *v == "none" {
                    None
                } else {
                    let x = v.parse::<f64>()?;
                    anyhow::ensure!(x.is_finite() && x >= 0., "invalid distance");
                    Some(x)
                };
                args = rest;
            }
            _ => bail!("unknown scene option {}", args[0]),
        }
    }
    let lib = doc.load(|id| Source::read(dir, id))?;
    anyhow::ensure!(!(smart && auto), "choose --smart or --auto");
    anyhow::ensure!(!segments || smart, "--segments requires --smart");
    let plan = if segments {
        Some(mcfx::planning::Plan::segmented(&doc, &lib)?)
    } else if smart {
        Some(mcfx::planning::Plan::compute(&doc, &lib)?)
    } else {
        None
    };
    let mut mix = Mix::new(&doc, &lib, distance)?;
    let before = mix.summary();
    if auto {
        mix.stagger(&doc);
        doc.apply_starts(&mix.starts)?;
    }
    let report = if let Some(plan) = plan {
        let r = plan.report(&doc, &lib)?;
        doc = plan.result;
        mix = Mix::new(&doc, &lib, distance)?;
        Some(r)
    } else {
        None
    };
    match (ns, out) {
        (Some(ns), Some(out)) => {
            let pack = doc.compile(&lib, ns)?;
            let path = Path::new(out);
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
            {
                pack.write_zip(path, check)?;
            } else {
                pack.write(path, check)?;
            }
        }
        (None, None) if !check => {}
        _ => bail!("scene export requires --namespace NAME --out DIR|FILE.zip"),
    }
    let mut output = json!({"id":doc.id,"before":before,"after":mix.summary(),"distance":distance,"starts":mix.starts,"dependencies":doc.dependencies(&lib)});
    if !doc.runtime.empty() {
        output["runtime"] = doc.runtime.report(&doc, &mix)?;
    }
    if let Some(r) = report {
        output["plan"] = r;
    }
    println!("{output}");
    Ok(())
}
fn publish_command(project: &str, mut args: &[&str]) -> Result<()> {
    let p = mcfx::project::Project::open(Path::new(project))?;
    let (mut ids, mut heap, mut out, mut revision) = (Vec::new(), None, None, None);
    let (mut check, mut compare) = (false, false);
    while !args.is_empty() {
        match args {
            ["--scene", id, rest @ ..] => {
                ids.push(id.to_string());
                args = rest;
            }
            ["--out", path, rest @ ..]
                if out.is_none() && !path.starts_with("--") && !path.is_empty() =>
            {
                out = Some(Path::new(path));
                args = rest;
            }
            ["--heap-mib", n, rest @ ..] if heap.is_none() => {
                heap = Some(n.parse::<u32>()?);
                args = rest;
            }
            ["--revision", v, rest @ ..] if revision.is_none() => {
                revision = Some(*v);
                args = rest;
            }
            ["--check", rest @ ..] if !check => {
                check = true;
                args = rest;
            }
            ["--compare", rest @ ..] if !compare => {
                compare = true;
                args = rest;
            }
            _ => bail!("invalid or duplicate publish option {}", args[0]),
        }
    }
    anyhow::ensure!(!check || out.is_some(), "--check requires --out");
    let mut plan = p.publication(&ids, heap.unwrap_or(mcfx::publish::DEFAULT_HEAP), compare)?;
    if let Some(v) = revision {
        plan.ensure_revision(v)?;
    }
    if let Some(path) = out {
        plan.write(path, check)?;
        plan.report["output"] = json!(path);
        plan.report["checked"] = json!(true);
    }
    println!("{}", plan.report);
    Ok(())
}
fn trial_command(file: &str, mut args: &[&str]) -> Result<()> {
    use mcfx::trial::{Output, Trial};
    let bytes = fs::read(file)?;
    let d = if file.ends_with(".replay.json") {
        Trial::replay(&bytes)?
    } else {
        Trial::parse(&bytes)?
    };
    let mut visual = false;
    let mut record = None;
    let (mut timeline, mut check, mut mode) = (false, false, Output::Practice);
    let (mut project, mut ns, mut out, mut profile) = (None, None, None, None);
    while !args.is_empty() {
        match args {
            ["--project", v, rest @ ..] => {
                project = Some(mcfx::project::Project::open(Path::new(v))?);
                args = rest;
            }
            ["--namespace", v, rest @ ..] => {
                ns = Some(*v);
                args = rest;
            }
            ["--out", v, rest @ ..] => {
                out = Some(Path::new(v));
                args = rest;
            }
            ["--profile", v, rest @ ..] => {
                profile = Some(Path::new(v));
                args = rest;
            }
            ["--visual-check", rest @ ..] => {
                visual = true;
                args = rest;
            }
            ["--record", v, rest @ ..] => {
                record = Some(Path::new(v));
                args = rest;
            }
            ["--mode", v, rest @ ..] => {
                mode = Output::parse(v)?;
                args = rest;
            }
            ["--timeline", rest @ ..] => {
                timeline = true;
                args = rest;
            }
            ["--check", rest @ ..] => {
                check = true;
                args = rest;
            }
            _ => bail!("未知技能组参数 {}", args[0]),
        }
    }
    let plan = d.resolve(project.as_ref())?;
    let regression = visual.then(|| plan.visual_check()).transpose()?;
    let mut stats = match (ns, out) {
        (Some(n), Some(path)) => write_artifact(plan.compile(n, mode)?, path, check)?,
        (None, None) if !check => plan.score.simulate().playback.stats,
        _ => bail!("导出需要 --namespace NAME --out FILE.zip|DIR"),
    };
    if timeline {
        stats["timeline"] = plan.timeline();
    }
    if let Some(report) = regression {
        stats["visual_check"] = report;
    }
    if let Some(path) = profile {
        stats["audit"] = json!(mcfx::observer::Profile::open(path)?.compare_trial(&plan, mode)?);
    }
    if let Some(path) = record {
        use std::io::Write;
        anyhow::ensure!(
            path.to_string_lossy().ends_with(".replay.json"),
            "请使用 .replay.json 扩展名"
        );
        let data = plan.recording()?;
        Trial::replay(&data)?;
        if check {
            anyhow::ensure!(fs::read(path)? == data, "录像不相符");
        } else {
            fs::File::create_new(path)?.write_all(&data)?;
        }
    }
    println!("{stats}");
    Ok(())
}
fn accord_command(file: &str, mut args: &[&str]) -> Result<()> {
    use mcfx::accord::Accord;
    let mut d = Accord::parse(&fs::read(file)?)?;
    let (mut timeline, mut check, mut stagger) = (false, false, None);
    let (mut project, mut ns, mut out, mut profile) = (None, None, None, None);
    while !args.is_empty() {
        match args {
            ["--project", v, rest @ ..] => {
                project = Some(mcfx::project::Project::open(Path::new(v))?);
                args = rest;
            }
            ["--namespace", v, rest @ ..] => {
                ns = Some(*v);
                args = rest;
            }
            ["--out", v, rest @ ..] => {
                out = Some(Path::new(v));
                args = rest;
            }
            ["--profile", v, rest @ ..] => {
                profile = Some(Path::new(v));
                args = rest;
            }
            ["--stagger", v, rest @ ..] => {
                stagger = Some(v.parse::<u32>()?);
                args = rest;
            }
            ["--timeline", rest @ ..] => {
                timeline = true;
                args = rest;
            }
            ["--check", rest @ ..] => {
                check = true;
                args = rest;
            }
            _ => bail!("未知联合编排参数 {}", args[0]),
        }
    }
    if let Some(n) = stagger {
        d.stagger(n, project.as_ref())?;
    }
    let plan = d.resolve(project.as_ref())?;
    let run = plan.simulate();
    let mut stats = match (ns, out) {
        (Some(n), Some(path)) => write_artifact(plan.compile(n)?, path, check)?,
        (None, None) if !check => run.playback.stats.clone(),
        _ => bail!("导出需要 --namespace NAME --out FILE.zip|DIR"),
    };
    if timeline {
        stats["ticks"] = json!(run.playback.rows);
        stats["allocation"] = json!(run.ticks);
    }
    if let Some(path) = profile {
        stats["audit"] = json!(mcfx::observer::Profile::open(path)?.compare_accord(&plan)?);
    }
    println!("{stats}");
    Ok(())
}
fn melee_command(file: &str, mut args: &[&str]) -> Result<()> {
    use mcfx::melee::Melee;
    anyhow::ensure!(fs::metadata(file)?.len() <= 32 << 20, "战斗文件超过 32 MiB");
    let doc = Melee::read(&fs::read(file)?)?;
    let (mut timeline, mut check) = (false, false);
    let (mut namespace, mut out, mut record, mut profile) = (None, None, None, None);
    while !args.is_empty() {
        match args {
            ["--namespace", v, rest @ ..] => {
                namespace = Some(*v);
                args = rest;
            }
            ["--out", v, rest @ ..] => {
                out = Some(Path::new(v));
                args = rest;
            }
            ["--record", v, rest @ ..] => {
                record = Some(Path::new(v));
                args = rest;
            }
            ["--profile", v, rest @ ..] => {
                profile = Some(Path::new(v));
                args = rest;
            }
            ["--timeline", rest @ ..] => {
                timeline = true;
                args = rest;
            }
            ["--check", rest @ ..] => {
                check = true;
                args = rest;
            }
            _ => bail!("未知战斗参数 {}", args[0]),
        }
    }
    let plan = doc.resolve()?;
    let run = plan.simulate()?;
    let mut stats = match (namespace, out) {
        (Some(n), Some(dest)) => write_artifact(plan.compile(n)?, dest, check)?,
        (None, None) if !check => run.playback.stats.clone(),
        _ => bail!("导出需要 --namespace NAME --out FILE.zip|DIR"),
    };
    if timeline {
        stats["ticks"] = json!(run.ticks);
    }
    if let Some(path) = profile {
        stats["audit"] = json!(mcfx::observer::Profile::open(path)?.compare_melee(&plan)?);
    }
    if let Some(path) = record {
        use std::io::Write;
        let bytes = serde_json::to_vec(&plan.tape(&run))?;
        Melee::read(&bytes)?;
        if check {
            anyhow::ensure!(fs::read(path)? == bytes, "录像不相符");
        } else {
            fs::File::create_new(path)?.write_all(&bytes)?;
        }
    }
    println!("{stats}");
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let usage = "mcfx wake DOC COMPONENT\nmcfx trail DOC COMPONENT REQUEST_JSON [--optimize]\nmcfx observe PACK.zip [B.zip] --workspace LINUX_ROOT --out PROFILE.zip\nmcfx publish --project DIR --scene ID [--scene ID ...] [--compare] [--heap-mib N] [--revision HASH] [--out FILE.zip|DIR [--check]]\nmcfx mcp --project DIR [--write]\nmcfx trial INPUT [--project DIR] [--mode game|practice|solo|score] [--record TAPE.replay.json] [--visual-check] [--timeline] [--profile PROFILE.zip] [--namespace NAME --out FILE.zip|DIR [--check]]\nmcfx melee INPUT [--timeline] [--record TAPE.replay.json] [--profile PROFILE.zip] [--namespace NAME --out FILE.zip|DIR [--check]]\nmcfx accord INPUT [--project DIR] [--timeline] [--profile PROFILE.zip] [--namespace NAME --out FILE.zip|DIR [--check]]\nmcfx ensemble NAME COMMANDS REQUESTS DIR|FILE.zip [--project DIR] SKILL1 SKILL2 ...\nmcfx skill INPUT [--project DIR] [--timeline] [--profile PROFILE.zip] [--namespace NAME --out DIR|FILE.zip [--check]]\nmcfx flight INPUT [--timeline] [--namespace NAME --out DIR|FILE.zip [--check]]\nmcfx battle INPUT [--mode full|static|dynamic] [--timeline] [--library DIR] [--namespace NAME --out DIR|FILE.zip [--check]]\nmcfx scene INPUT [--demo NAME|manual] [--library DIR] [--auto|--smart [--segments]] [--distance N|none] [--namespace NAME --out DIR|FILE.zip [--check]]\nmcfx project --project DIR [--check|--list|--only ID|--all]\nmcfx frame INPUT TICK [--budget PATH] [--distance N|none]\nmcfx audience INPUT 12,20,24,25 [--budget PATH]\nmcfx lifetime INPUT\nmcfx cadence INPUT\nmcfx analyze INPUT [--budget PATH] [--distance N|none] [--instances N] [--spacing T|auto]\nmcfx build INPUT --namespace NAME --out DIR [--budget PATH] [--compact] [--check]";
    match &args[..] {
        [] | ["--help"] | ["-h"] => println!("{usage}"),
        ["wake", file, id] => {
            let d = serde_json::from_slice(&std::fs::read(file)?)?;
            let r = mcfx::effect::component::wake::report(&d, id)?;
            println!("{r}");
        }
        ["trail", file, id, query, opts @ ..] if opts.is_empty() || opts == ["--optimize"] => {
            use mcfx::effect::component::trail;
            let d = serde_json::from_slice(&std::fs::read(file)?)?;
            let q = serde_json::from_str(query)?;
            let v = if opts.is_empty() {
                trail::inspect(&d, id, &q)?
            } else {
                trail::optimize(&d, id, &q)?.0
            };
            println!("{v}");
        }
        ["mcp", "--project", dir, opts @ ..] if opts.is_empty() || opts == ["--write"] => {
            mcp::run(Path::new(dir), !opts.is_empty())?
        }
        ["publish", "--project", dir, opts @ ..] => publish_command(dir, opts)?,
        [
            "observe",
            packs @ ..,
            "--workspace",
            workspace,
            "--out",
            out,
        ] if (1..=2).contains(&packs.len()) => {
            let request = mcfx::observer::Request {
                workspace: workspace.to_string(),
                views: vec!["wide".into()],
                runs: 0,
                aim: 5.5,
                shots: vec![],
            };
            let inputs = packs
                .iter()
                .map(std::path::PathBuf::from)
                .collect::<Vec<_>>();
            let report = request.capture(&inputs, Path::new(out))?;
            println!(
                "{}",
                json!({"profile":out,"peaks":report.report.rows.iter().map(|r|r.exact.peak).collect::<Vec<_>>()})
            );
        }
        ["trial", file, opts @ ..] => trial_command(file, opts)?,
        ["melee", file, opts @ ..] => melee_command(file, opts)?,
        ["accord", file, opts @ ..] => accord_command(file, opts)?,
        ["ensemble", ns, cap, req, out, inputs @ ..] => {
            let (project, inputs) = match inputs {
                ["--project", dir, rest @ ..] => {
                    (Some(mcfx::project::Project::open(Path::new(dir))?), rest)
                }
                _ => (None, inputs),
            };
            anyhow::ensure!((2..=8).contains(&inputs.len()), "共享包需 2–8 个技能");
            let plans = inputs
                .iter()
                .map(|path| mcfx::skill::Skill::parse(&fs::read(path)?)?.resolve(project.as_ref()))
                .collect::<Result<Vec<_>>>()?;
            let pack = pack::ensemble(ns, &plans, cap.parse()?, req.parse()?)?;
            println!("{:#}", write_artifact(pack, Path::new(out), false)?);
        }
        ["skill", file, opts @ ..] => track_command(true, file, opts)?,
        ["flight", file, opts @ ..] => track_command(false, file, opts)?,
        ["battle", file, opts @ ..] => battle_command(file, opts)?,
        ["scene", file, opts @ ..] => scene_command(file, opts)?,
        ["project", "--project", dir, "--only", id] => {
            let p = mcfx::project::Project::open(Path::new(dir))?;
            println!("{}", p.build_example(Some(id))?);
        }
        ["project", "--project", dir, "--all"] => {
            let p = mcfx::project::Project::open(Path::new(dir))?;
            println!(
                "{}",
                if p.on_demand() {
                    p.build_example(None)?
                } else {
                    p.build(false)?
                }
            );
        }
        ["project", "--project", dir, opts @ ..]
            if opts.is_empty() || opts == ["--check"] || opts == ["--list"] =>
        {
            let p = mcfx::project::Project::open(Path::new(dir))?;
            if opts == ["--list"] {
                println!(
                    "{} / {}   mcfx={:?} items={:?} poses={:?} fx={:?} scenes={:?} battles={:?} flights={:?} skills={:?} trials={:?} styles={:?} behaviors={:?}",
                    p.label,
                    p.namespace,
                    p.effects,
                    p.items,
                    p.poses,
                    p.legacy,
                    p.scenes,
                    p.battles,
                    p.flights,
                    p.skills,
                    p.trials,
                    p.styles,
                    p.behaviors
                );
            } else {
                let stats = p.build(!opts.is_empty())?;
                println!("{}: {stats}", p.label);
            }
        }
        ["audience", file, view, opts @ ..] => {
            let distances = view
                .split(',')
                .map(str::parse::<f64>)
                .collect::<Result<Vec<_>, _>>()?;
            let p = match opts {
                [] => Policy::beside(Path::new(file))?,
                ["--budget", config] => Policy::read(Path::new(config))?,
                _ => bail!("mcfx audience INPUT 12,20,24,25 [--budget PATH]"),
            };
            println!(
                "{}",
                mcfx::audience::analyze(&fs::read(file)?, &p, &distances)?
            );
        }
        ["lifetime", file] => {
            let e = Effect::parse(&fs::read(file).with_context(|| file.to_string())?)?;
            println!(
                "{}",
                serde_json::to_string(&e.lifetime_range().context("粒子寿命分析超出预算")?)?
            );
        }
        ["cadence", file] => {
            let e = Effect::parse(&fs::read(file).with_context(|| file.to_string())?)?;
            println!(
                "{}",
                serde_json::to_string(e.cadence_report().context("请先在目标图层启用发射节奏")?)?
            );
        }
        ["analyze", file, opts @ ..] => {
            let opts = options(opts, "analyze")?;
            let p = policy(file, &opts)?;
            let band = p.band(opts.distance);
            let mut e = Effect::parse(&fs::read(file)?)?;
            let n = opts.instances.unwrap_or(1);
            e.set_output(&p, band)?;
            let spacing = if opts.auto {
                e.recommend_spacing(n)?
            } else {
                opts.spacing
            };
            let before = totals(&e.predict_source(n, spacing)?);
            let after = totals(&e.predict(n, spacing)?);
            println!(
                "{}",
                json!({"policy":p,"instances":n,"spacing":spacing,"distance":opts.distance,"band":band,
                "before":before,"after":after,"single":totals(&e.predict(1,0)?)})
            );
        }
        ["frame", file, tick, opts @ ..] => {
            let opts = options(opts, "frame")?;
            let p = policy(file, &opts)?;
            let doc = fs::read(file).with_context(|| file.to_string())?;
            let mut effect = Effect::parse(&doc)?;
            effect.set_output(&p, p.band(opts.distance))?;
            let sites = effect.frame(tick.parse()?)?;
            println!("{}", serde_json::to_string_pretty(&sites)?);
        }
        ["build", file, opts @ ..] => {
            let opts = options(opts, "build")?;
            let ns = opts.namespace.context("missing --namespace")?;
            let out = opts.output.context("missing --out")?;
            let p = policy(file, &opts)?;
            let doc = fs::read(file).with_context(|| file.to_string())?;
            let artifact = if opts.compact {
                pack::compile_compact(&doc, ns, &p)?
            } else {
                pack::compile_with(&doc, ns, &p)?
            };
            artifact.write(Path::new(out), opts.check)?;
            println!(
                "{} {}  {}",
                if opts.check { "Checked" } else { "Built" },
                out,
                artifact.stats
            );
        }
        _ => bail!("{usage}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_build_flags_can_appear_in_any_order() {
        for args in [
            [
                "--budget",
                "q.json",
                "--namespace",
                "fx",
                "--out",
                "pack",
                "--check",
            ],
            [
                "--namespace",
                "fx",
                "--out",
                "pack",
                "--budget",
                "q.json",
                "--check",
            ],
            [
                "--check",
                "--out",
                "pack",
                "--budget",
                "q.json",
                "--namespace",
                "fx",
            ],
        ] {
            let o = options(&args, "build").unwrap();
            assert_eq!(o.config, Some("q.json"));
            assert_eq!(o.namespace, Some("fx"));
            assert_eq!(o.output, Some("pack"));
            assert!(o.check);
        }
    }

    #[test]
    fn invalid_build_flags_cannot_change_the_output_path_or_swallow_check() {
        for args in [
            &["--namespace", "fx"][..],
            &["--out", "pack"],
            &["--namespace", "fx", "--out", "--check"],
            &["--namespace", "fx", "--out", "pack", "--out", "other"],
            &["--namespace", "fx", "--out", "pack", "--budget", "--check"],
        ] {
            assert!(options(args, "build").is_err());
        }
        assert!(options(&["--out", "pack"], "analyze").is_err());
    }
}
