//! Small, editable brush strokes on the existing tutorial rigs. Do not import
//! or replace a pose, a source document or a precomputed frame.
use super::*;
const JADE: V = [0.025, 0.37, 0.48];
const GOLD: V = [1., 0.74, 0.21];
const ICE: V = [0.68, 0.97, 1.];
fn wing(s: &Skeleton, kind: usize) -> Vec<Track> {
    let fine = s.points.len() == 40;
    let tip = if fine { 13 } else { 11 };
    let wing = if fine { 10 } else { 8 };
    let mut a = Track {
        points: true,
        route: vec![tip],
        start: 82,
        end: Some(223),
        ..Default::default()
    };
    match kind {
        0 => {
            a.name = "羽缘流金".into();
            a.route = (wing..=tip).collect();
            a.start = 48;
            a.end = Some(230);
            a.mode = Follow::Paint;
            a.period = 42;
            a.width = 0.30;
            a.color = [1., 0.91, 0.44];
            a.fade = JADE;
            a.grain = 1.25;
        }
        1 => {
            a.name = "翼尖光迹".into();
            a.drive = Drive::Speed;
            a.threshold = if fine { 0.065 } else { 0.13 };
            a.vector = [-0.024, 0., 0.012];
            a.quota = if fine { 4 } else { 2 };
            a.life = if fine { 5 } else { 3 };
            a.color = if fine { GOLD } else { ICE };
            a.fade = if fine { [1., 0.26, 0.04] } else { JADE };
            a.grain = 0.78;
        }
        _ => {
            a.name = "振翅碎金".into();
            a.mode = Follow::Release;
            a.drive = Drive::Marker;
            a.markers = vec![93, 104, 123, 145, 169, 193, 211];
            a.quota = 4;
            a.grain = 0.57;
            a.life = 16;
            a.vector = [-0.035, 0.035, 0.];
            a.spread = 0.072;
            a.inherit = 0.26;
            a.gravity = 0.009;
        }
    }
    let right = a.mirrored(s).unwrap();
    vec![a, right]
}
fn dragon(s: &Skeleton, kind: usize) -> Vec<Track> {
    let mut a = Track {
        points: true,
        route: vec![29],
        ..Default::default()
    };
    match kind {
        0 => {
            a.name = "衔珠".into();
            a.mode = Follow::Locked;
            a.quota = 5;
            a.offset = [0.45, 0.025, 0.];
            a.spread = 0.118;
            a.vector = [0.; 3];
            a.color = [1., 0.98, 0.72];
            a.fade = [1., 0.43, 0.07];
            a.grain = 0.85;
            a.priority = 3;
            vec![a]
        }
        1 => {
            a.name = "龙须微光".into();
            a.route = vec![32];
            a.drive = Drive::Speed;
            a.threshold = 0.022;
            a.quota = 3;
            a.life = 6;
            a.vector = [-0.02, 0.01, -0.015];
            a.grain = 0.54;
            a.color = ICE;
            a.fade = JADE;
            let b = a.mirrored(s).unwrap();
            vec![a, b]
        }
        _ => {
            a.name = "脊背游光".into();
            a.route = (0..=12).collect();
            a.mode = Follow::Paint;
            a.period = 52;
            a.width = 0.19;
            a.color = [1., 0.84, 0.32];
            a.grain = 1.12;
            a.fade = [0.035, 0.42, 0.50];
            vec![a]
        }
    }
}
pub(super) fn show(ui: &mut Ui, s: &mut Skeleton, d: u32) -> Vec<Track> {
    let mut weather = None;
    let mut tracks = vec![];
    let Some(anim) = &s.animation else {
        return tracks;
    };
    if d >= 240
        && s.joints.len() == 21
        && matches!(s.points.len(), 26 | 40)
        && anim.parts[8].id == "l_wrist"
        && anim.parts[8].mirror == Some(15)
        && s.points[if s.points.len() == 26 { 11 } else { 13 }].joint == 8
        && s.points.iter().any(|p| p.joint == 15)
    {
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                if s.points.len() == 26 {
                    "单翼轻风"
                } else {
                    "双翼回风"
                },
            ) {
                tracks = shower(s);
                weather = Some(usize::from(s.points.len() == 26));
            }
            if button(
                ui,
                if s.points.len() == 26 {
                    "疏羽"
                } else {
                    "双翼羽雨"
                },
            ) {
                tracks = shower(s);
            }
            if button(
                ui,
                if s.points.len() == 26 {
                    "单羽飘落"
                } else {
                    "三羽飘落"
                },
            ) {
                tracks = fallen(s);
            }
            if button(ui, "双翼流金") {
                tracks = wing(s, 0)
            }
            if button(ui, "翼尖光迹") {
                tracks = wing(s, 1)
            }
            if button(ui, "振翅碎金") {
                tracks = wing(s, 2)
            }
            if button(ui, "尾翎余辉") {
                tracks = vec![Track {
                    name: "尾翎余辉".into(),
                    points: true,
                    route: vec![7],
                    start: 66,
                    end: Some(223),
                    quota: 4,
                    life: 11,
                    drive: Drive::Speed,
                    threshold: 0.025,
                    vector: [-0.045, 0.008, 0.],
                    color: ICE,
                    fade: JADE,
                    grain: 0.58,
                    ..Default::default()
                }]
            }
            if button(ui, "心口呼吸") {
                tracks = vec![Track {
                    name: "心口呼吸".into(),
                    mode: Follow::Paint,
                    points: true,
                    route: vec![0],
                    period: 48,
                    width: 0.65,
                    grain: 1.35,
                    color: ICE,
                    fade: JADE,
                    ..Default::default()
                }]
            }
        });
    } else if s.points.len() == 48
        && anim.parts[0].id == "young0"
        && s.points[32].joint == 8
        && anim.parts[8].mirror == Some(9)
        && s.points.iter().any(|p| p.joint == 9)
    {
        ui.horizontal_wrapped(|ui| {
            for (i, label) in ["引力环珠", "疏影环珠"].into_iter().enumerate() {
                if d >= 177 && button(ui, label) {
                    tracks = vec![beads(s)];
                    weather = Some(i + 2)
                }
            }
            if d >= 177 && button(ui, "三珠连发") {
                tracks = vec![beads(s)];
            }
            if d >= 164 && button(ui, "琉璃吐珠") {
                tracks = vec![spit(s)];
            }
            for (i, title) in ["口衔光珠", "龙须微光", "脊背游光"].into_iter().enumerate()
            {
                if button(ui, title) {
                    tracks = dragon(s, i)
                }
            }
        });
    }
    if let Some(i) = weather
        && !weather::assign(s, &mut tracks, i)
    {
        ui.colored_label(
            egui::Color32::GOLD,
            "最多 16 个力场和 24 条轨，请先移除闲置内容。",
        );
        tracks.clear();
    }
    tracks
}

// The teaching strokes construct ordinary, editable point layers. Order the
// pivot, tip and silhouette first so reducing the quota still reads clearly.
pub(super) fn jewel(pearl: bool, sparse: bool) -> Pattern {
    let mut dots: Vec<(V, V, f64)> =
        vec![([0.; 3], [1., 0.97, 0.74], if pearl { 1.35 } else { 0.78 })];
    if pearl {
        for i in [0, 3, 1, 4, 2, 5] {
            let (sn, cs) = (i as f64 * std::f64::consts::TAU / 6.).sin_cos();
            dots.push((
                [0.13 * sn, 0.23 * cs, 0.23 * sn],
                if i % 2 == 0 { ICE } else { GOLD },
                0.72,
            ));
        }
    } else {
        dots.extend([
            ([-1.16, 0.14, 0.], ICE, 0.48),
            ([-0.64, 0.045, 0.], GOLD, 0.64),
            ([-0.61, 0.27, 0.], GOLD, 0.57),
            ([-0.69, -0.13, 0.], GOLD, 0.55),
        ]);
        if !sparse {
            dots.extend([
                ([-0.32, 0.02, 0.], ICE, 0.64),
                ([-0.82, 0.23, 0.], ICE, 0.48),
                ([-0.86, -0.04, 0.], GOLD, 0.52),
                ([-0.33, 0.16, 0.], GOLD, 0.42),
                ([-0.38, -0.12, 0.], ICE, 0.44),
            ]);
        }
    }
    let layers:Vec<Value>=dots.iter().enumerate().map(|(i,(p,c,g))|{
    let keys:Vec<_>=(0..=4).map(|n|{
        let dx=if pearl{90.*n as f64}else{[0.,28.,0.,-28.,0.][n]};
        json!({"tick":n*4,"easing":if pearl{"linear"}else{"smooth"},"value":[dx,0.,0.]})
    }).collect();
    json!({"id":format!("mark_{i}"),"label":format!("{} {}",if pearl{"珠光"}else{"羽纹"},i+1),"enabled":true,
    "source":{"type":"points","points":[{"position":p}]},
    "transform":{"rotation_deg":{"keyframes":keys}},
    "schedule":{"start_tick":0,"end_tick":17,"interval_ticks":1,"type":"repeating"},
    "output":{"particle":"minecraft:dust","config":{"color":{"const":c},"scale":{"const":g}},"point_color":"ignore","count":{"const":1},"delta":{"const":[0.,0.,0.]},"speed":{"const":0.},"visibility":"normal"}})
 }).collect();
    let (id, title) = if pearl {
        ("sunseed", "琉璃珠")
    } else if sparse {
        ("quill", "轻翎")
    } else {
        ("goldwing", "金羽")
    };
    Pattern {
        linked: false,
        source: json!({"id":id,"label":title,"minecraft_version":"1.21.8","schema_version":1,"format":"mc-particle-effect","seed":0,"timeline":{"duration_ticks":17,"loop":true},"emitters":layers}),
    }
}
fn fallen(s: &Skeleton) -> Vec<Track> {
    let sparse = s.points.len() == 26;
    let inst = Instance {
        pattern: Some(jewel(false, sparse)),
        depart: Some(108),
        charge: 13,
        fade_ticks: 13,
        trail: if sparse { 0 } else { 2 },
        burst: if sparse { 2 } else { 5 },
        angles: [-12., 38., -20.],
        size: 1.14,
        tumble: [5., 1., -2.8],
        sway: 0.47,
        wind: [0.0017, 0., -0.001],
        bindings: vec![
            Response {
                values: [0.62, 1.05, 1.32],
                ..Default::default()
            },
            Response {
                input: Input::Turn,
                output: Output::Rate,
                range: [0., 55.],
                values: [0.55, 1.1, 1.8],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let a = Track {
        name: if sparse { "一翎" } else { "金羽 · 起" }.into(),
        mode: Follow::Locked,
        points: true,
        route: vec![if sparse { 11 } else { 13 }],
        start: 82,
        instance: Some(Box::new(inst)),
        offset: [0., 0., 0.02],
        vector: [0.026, 0.008, 0.],
        inherit: 0.16,
        life: 55,
        period: 34,
        gravity: 0.0034,
        quota: if sparse { 5 } else { 10 },
        priority: 3,
        color: [1.; 3],
        fade: [1., 0.51, 0.18],
        grain: 0.94,
        spread: 0.06,
        ..Default::default()
    };
    if sparse {
        return vec![a];
    }
    let mut b = a.mirrored(s).unwrap();
    b.name = "金羽 · 承".into();
    b.start = 114;
    b.life = 53;
    b.gravity = 0.0038;
    b.inherit = 0.10;
    let u = b.instance.as_mut().unwrap();
    u.depart = Some(136);
    u.tumble[2] = 3.;
    u.size = 0.94;
    u.phase = 5;
    let mut c = a.clone();
    c.name = "金羽 · 转".into();
    c.start = 151;
    c.life = 56;
    c.inherit = 0.12;
    let u = c.instance.as_mut().unwrap();
    u.depart = Some(168);
    u.phase = 8;
    u.tumble[1] = -1.8;
    u.size = 0.88;
    vec![a, b, c]
}
fn spit(s: &Skeleton) -> Track {
    let mut a = dragon(s, 0).remove(0);
    a.name = "琉璃吐珠".into();
    a.quota = 7;
    a.vector = [0.082, 0.07, 0.018];
    a.life = 49;
    a.inherit = 0.18;
    a.gravity = 0.0055;
    a.spread = 0.088;
    a.color = [1.; 3];
    a.fade = [1., 0.5, 0.09];
    a.grain = 0.85;
    a.instance = Some(Box::new(Instance {
        pattern: Some(jewel(true, false)),
        depart: Some(114),
        charge: 23,
        fade_ticks: 13,
        trail: 8,
        burst: 8,
        wind: [-0.001, 0., -0.0018],
        tumble: [2.5, 1., -1.],
        bindings: vec![
            Response {
                range: [0., 0.2],
                values: [0.68, 0.93, 1.14],
                ..Default::default()
            },
            Response {
                input: Input::Spin,
                output: Output::Size,
                range: [0., 10.],
                values: [0.84, 1., 1.15],
                ..Default::default()
            },
        ],
        ..Default::default()
    }));
    a
}

fn shower(s: &Skeleton) -> Vec<Track> {
    let sparse = s.points.len() == 26;
    let mut list = fallen(s);
    list.truncate(2);
    for (i, a) in list.iter_mut().enumerate() {
        a.name = if sparse {
            "疏羽"
        } else if i == 0 {
            "羽雨 · 左翼"
        } else {
            "羽雨 · 右翼"
        }
        .into();
        a.start = if i == 0 { 73 } else { 87 };
        a.end = Some(186);
        a.interval = if sparse { 38 } else { 28 };
        a.life = 50;
        a.quota = if sparse { 5 } else { 8 };
        a.gravity = 0.0031;
        a.inherit = 0.17;
        let x = a.instance.as_mut().unwrap();
        x.depart = None;
        x.charge = 7;
        x.trail = if sparse { 0 } else { 1 };
        x.burst = if sparse { 0 } else { 2 };
        x.stream = Some(Stream {
            timing: Timing::Pulse,
            region: Region::Cone,
            seed: 179 + i as u64,
            radius: 0.13,
            cone: 58.,
            speed: [0.009, 0.034],
            scale: [0.81, 1.16],
            shorter: 6,
            spin: 2.7,
            tint: 0.22,
            max_live: 3,
            ..Default::default()
        });
    }
    list
}
fn beads(s: &Skeleton) -> Track {
    let mut a = spit(s);
    a.name = "三珠连发".into();
    a.start = 78;
    a.end = Some(152);
    a.life = 46;
    a.vector = [0.102, 0.088, 0.01];
    a.gravity = 0.005;
    a.markers = vec![97, 114, 131];
    let x = a.instance.as_mut().unwrap();
    x.charge = 8;
    x.depart = None;
    x.trail = 3;
    x.burst = 4;
    x.stream = Some(Stream {
        timing: Timing::Marker,
        seed: 101,
        region: Region::Cone,
        radius: 0.03,
        cone: 34.,
        max_live: 3,
        speed: [0.012, 0.036],
        scale: [0.85, 1.12],
        spin: 1.8,
        tint: 0.12,
        ..Default::default()
    });
    a
}
