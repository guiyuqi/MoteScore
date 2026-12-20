//! 合击 · Three scheduling policies, identical timelines and source snapshots.
use super::*;
use crate::{
    anchor::Region,
    flight::Target,
    skill::{Action, Zone},
    style::Look,
};
pub const NAMES: [&str; 5] = ["连斩", "交锋", "追击", "围攻", "破军"];
pub const STEMS: [&str; 5] = ["acombo", "aduel", "ahunt", "araid", "astorm"];
fn blade(n: usize) -> Skill {
    let mut d = Skill::veil(n, 0);
    if n == 3 {
        d.training.instances = 1;
        d.training.targets.truncate(1);
        d.training.targets[0].from = [0., 0., 2.75];
        d.training.targets[0].to = [0., 0., 2.75];
        let hit = d.tracks.pop().unwrap();
        d.tracks.truncate(1);
        d.tracks[0].paint_slot = None;
        d.tracks.push(hit);
    }
    d.tracks[0].looks = vec![Look::Copy(Box::new(skill::shade::theme([0, 2, 1, 3][n])))];
    d.quality = Some(Quality {
        adaptive: true,
        ..Default::default()
    });
    d.id = format!("a{}", skill::veil::STEMS[n]);
    d.label = skill::veil::NAMES[n].into();
    d
}
fn linked() -> [Skill; 2] {
    let mut arrow = Skill::frost(0);
    let mut ice = arrow.clone();
    arrow.id = "aflight".into();
    arrow.label = "寒霜箭".into();
    arrow.tracks.truncate(3);
    arrow
        .assets
        .retain(|k, _| matches!(k.as_str(), "bolt" | "charge"));
    ice.id = "aseal".into();
    ice.label = "霜印".into();
    ice.tracks.retain(|k| {
        matches!(
            k.id.as_str(),
            "impact" | "warning" | "zone" | "bloom" | "mist"
        )
    });
    ice.assets
        .retain(|k, _| matches!(k.as_str(), "shard" | "warn" | "burst" | "mist"));
    for k in &mut ice.tracks {
        if k.after.as_deref() == Some("arrow") {
            k.after = None;
            k.on = Signal::Start;
        }
        if k.id == "zone" {
            k.action = Action::Zone(Zone {
                region: Region::Circle { radius: 1.65 },
                offset_y: -1.,
                ..Zone::default()
            });
        }
    }
    let feet = [0., -1., 0.];
    ice.training.targets = vec![Target {
        from: feet,
        to: feet,
        travel: 1,
    }];
    [arrow, ice]
}
impl Accord {
    pub fn demo(i: usize, policy: Policy) -> Self {
        let mut d = Self {
            format: "mc-particle-accord".into(),
            schema_version: 1,
            minecraft_version: "1.21.8".into(),
            id: format!(
                "{}{}",
                STEMS[i],
                match policy {
                    Policy::Independent => "r",
                    Policy::Ordered => "o",
                    Policy::Fair => "f",
                }
            ),
            label: format!("合击 · {}", NAMES[i]),
            policy,
            hold: 2,
            auto: true,
            commands: [30, 35, 48, 64, 154][i],
            requests: [43, 46, 60, 86, 186][i],
            skills: BTreeMap::new(),
            cues: vec![],
        };
        let mut place = |mut doc: Skill, start: u32, x: f64, z: f64, yaw: i32| {
            let j = d.cues.len();
            doc.training.rounds = if i >= 3 { 6 } else { 1 };
            let mut cue = Cue::new(&format!("c{}", j + 1), &doc.id, start, x);
            cue.offset[2] = z;
            cue.yaw = yaw;
            d.skills.insert(doc.id.clone(), doc);
            d.cues.push(cue);
        };
        match i {
            0 => {
                for j in 0..3 {
                    place(blade(j), [0, 5, 9][j], 0., 0., 0);
                }
                d.cues[1].locked = false;
                d.cues[2].locked = false;
            }
            1 => {
                place(blade(1), 0, -2.75, 2.75, -90);
                place(blade(2), 0, 2.75, 2.75, 90);
            }
            2 => {
                let [arrow, ice] = linked();
                place(arrow, 0, 0., 0., 0);
                place(ice, 0, 0., 0., 0);
                place(blade(1), 8, -2.75, 6.6, -90);
                d.cues[1].after = Some(Link {
                    cue: "c1".into(),
                    track: "arrow".into(),
                    signal: Signal::Hit,
                });
                d.cues[1].boost = Some([0, 10]);
            }
            3 => {
                for (j, (x, z, yaw)) in [
                    (0., 0., 0),
                    (-2.75, 2.75, -90),
                    (0., 5.5, 180),
                    (2.75, 2.75, 90),
                ]
                .into_iter()
                .enumerate()
                {
                    place(blade([1, 2, 3, 1][j]), 0, x, z, yaw);
                }
            }
            _ => {
                for (j, n) in [3, 1, 0, 2, 2, 0, 1, 3].into_iter().enumerate() {
                    place(blade(n), 0, (j as f64 - 3.5) * 3.35, 0., 0);
                }
                let mut boss = Skill::breach(0);
                boss.id = "aboss".into();
                boss.label = "首领 · 横扫预警".into();
                place(boss, 0, 0., -2., 0);
                d.cues[8].priority = 1;
                d.cues[8].boost = Some([8, 17]);
            }
        }
        d
    }
}
