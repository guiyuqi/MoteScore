//! The moon study is assembled one editable layer at a time. No document
//! templates are read: rigging, contact and focus all use the normal tools.
use super::*;
use serde::Serialize;
mod bamboo;
mod bindi;
mod blossom;
mod eaves;
mod ink;
mod lantern;
mod lotus;
mod water;
const GOLD: V = [1., 0.72, 0.31];
const WHITE: V = [0.96, 1., 1.];
const BLUE: V = [0.33, 0.77, 1.];
const TOUCH: u32 = 130;

fn keys<T: Serialize>(knots: &[(u32, T)]) -> Value {
    json!({"keyframes":knots.iter().map(|(tick,v)|json!({"tick":tick,"value":v,"easing":"smooth"})).collect::<Vec<_>>()})
}
fn dot(s: &mut Skeleton, joint: usize, at: V, color: V, grain: f64) -> usize {
    let i = s.points.len();
    s.points.push(Point {
        joint,
        at,
        grain,
        color,
        weight: 1.,
        weights: vec![],
        pin: true,
    });
    i
}
fn connect(s: &mut Skeleton, a: usize, b: usize, samples: usize, bend: V) {
    s.edges.push(Edge {
        ends: [a, b],
        samples,
        bend,
    });
}
fn rig(s: Skeleton, id: &str, title: &str, end: u32) -> Value {
    let mut layer = forms::layer(s, end, title);
    layer["id"] = json!(id);
    layer
}
fn ring(id: &str, title: &str, end: u32, count: usize, radius: f64, color: V, grain: f64) -> Value {
    let mut layer = layers::layer("ring", end);
    layer["id"] = json!(id);
    layer["label"] = json!(title);
    layer["schedule"]["interval_ticks"] = json!(1);
    layer["source"]["settings"] = json!({"count":{"const":count},"radius":{"const":radius}});
    layer["output"]["config"] = json!({"color":{"const":color},"scale":{"const":grain}});
    layer
}

// Right-handed bank. The near wing dips independently of the far one at
// contact. The two straight outer feathers trail the joint by three ticks.
fn swallow(sparse: bool, practice: bool) -> Value {
    let mut s = forms::empty();
    s.points.clear();
    let head = dot(&mut s, 0, [0.55, 0.1, 0.], WHITE, 0.85);
    let tail = dot(&mut s, 0, [-0.58, 0.02, 0.], BLUE, 0.65);
    let bill = dot(&mut s, 0, [0.91, 0.08, 0.], GOLD, 0.49);
    connect(&mut s, head, bill, 0, [0.; 3]);
    connect(
        &mut s,
        head,
        tail,
        if sparse { 1 } else { 4 },
        [0., -0.29, 0.],
    );
    if !sparse {
        connect(&mut s, bill, tail, 4, [0., 0.34, 0.]);
    }
    for side in [1., -1.] {
        let streamer = dot(&mut s, 0, [-1.63, 0.1 * side, 0.44 * side], BLUE, 0.52);
        connect(
            &mut s,
            tail,
            streamer,
            if sparse { 0 } else { 3 },
            [0., 0.21 * side, 0.],
        );
        let shoulder = s.joints.len();
        s.joints.push(forms::joint([0., 0.06, 0.], Some(0), 1.));
        s.joints
            .push(forms::joint([0.27, 0.13, side * 1.13], Some(shoulder), 1.));
        for (tick, lift) in [
            (0, 16.),
            (46, 43.),
            (59, -8.),
            (76, 35.),
            (89, -17.),
            (105, 28.),
            (119, 2.),
            (130, -40.),
            (148, 39.),
            (162, -12.),
            (181, 28.),
            (192, -5.),
            (209, 24.),
        ] {
            if practice && tick + 3 >= 184 {
                break;
            }
            let lift = if side < 0. && tick == TOUCH {
                39.
            } else {
                lift
            };
            s.joints[shoulder].poses.push(Pose {
                tick,
                angle: [-side * lift, -8. * side, 0.],
            });
            s.joints[shoulder + 1].poses.push(Pose {
                tick: tick + 3,
                angle: [side * lift * 0.28, -14. * side, 0.],
            });
        }
        let wrist = dot(&mut s, shoulder, [0.27, 0.13, side * 1.13], WHITE, 0.76);
        let tip = dot(
            &mut s,
            shoulder + 1,
            [-0.18, 0.07, side * 2.65],
            WHITE,
            0.63,
        );
        connect(
            &mut s,
            head,
            wrist,
            if sparse { 0 } else { 3 },
            [0., 0.3, 0.],
        );
        connect(
            &mut s,
            wrist,
            tip,
            if sparse { 1 } else { 4 },
            [0.29, 0.13, 0.],
        );
        if !sparse {
            let under = dot(&mut s, shoulder, [-0.33, 0.06, side * 1.36], BLUE, 0.51);
            connect(&mut s, tip, under, 2, [-0.25, -0.1, 0.]);
            connect(&mut s, under, tail, 2, [-0.12, 0.1, 0.]);
        }
    }
    for (tick, angles) in [
        (0, [4., -18., 6.]),
        (60, [13., -15., 8.]),
        (88, [25., -21., -6.]),
        (120, [14., -23., -11.]),
        (130, [0., -26., 0.]),
        (150, [-21., -13., 15.]),
        (177, [-12., 13., 5.]),
        (199, [7., 23., 8.]),
    ] {
        if !practice || tick < 184 {
            s.joints[0].poses.push(Pose {
                tick,
                angle: angles,
            });
        }
    }
    let (id, title, end, start) = if practice {
        ("passage", "过月剪影", 184, 0)
    } else if sparse {
        ("swift", "银线燕", 240, 44)
    } else {
        ("swallow", "白羽燕", 240, 44)
    };
    let mut l = rig(s, id, title, end);
    l["schedule"]["start_tick"] = json!(start);
    if practice {
        l["transform"]["translation"] = keys(&[
            (0, [-5.45, 3.2, -0.7]),
            (92, [0., 4.25, 0.3]),
            (183, [5.45, 3.9, -0.6]),
        ]);
    } else {
        l["schedule"]["end_tick"] = json!(206);
        l["transform"]["translation"] = keys(&[
            (44, [-6.6, 3.1, -0.72]),
            (88, [-1.19, 4.38, 0.12]),
            (130, [1.97, 2.12, 0.15]),
            (164, [4.42, 4.05, -0.46]),
            (205, [7.35, 5.63, -1.11]),
        ]);
        l["transform"]["scale"] = keys(&[
            (44, [0.12; 3]),
            (85, [0.82; 3]),
            (129, [1.; 3]),
            (165, [0.68; 3]),
            (205, [0.06; 3]),
        ]);
        l["output"]["config"]["scale"] =
            keys(&[(44, 0.12), (72, 0.9), (107, 1.02), (157, 1.), (205, 0.1)]);
    }
    l
}
fn moon(sparse: bool, end: u32) -> Value {
    // Precess the sample lattice, so lingering dust fills in between ticks.
    let mut l = ring(
        "moon",
        "月弧",
        end,
        if sparse { 9 } else { 19 },
        2.17,
        GOLD,
        if sparse { 0.79 } else { 0.66 },
    );
    l["transform"] = json!({
        "translation": keys(&[(0,[-1.1,3.37,-1.7]),(49,[-1.1,4.76,-1.7])]),
        "rotation_deg":{"keyframes":[
            {"tick":0,"value":[83.,-12.,135.]},
            {"tick":end-1,"value":[83.,-12.,135.+if sparse{1720.}else{800.}]}
        ]}
    });
    l["reveal"] = keys(&[(0, 0.), (46, if sparse { 0.82 } else { 1. })]);
    l["output"]["config"]["color"] = keys(&[
        (0, GOLD),
        (60, [1., 0.87, 0.48]),
        (123, [1., 0.64, 0.28]),
        (end - 1, [1., 0.94, 0.71]),
    ]);
    l
}
fn ripple(at: V, second: bool, sparse: bool) -> Value {
    let start = TOUCH + if second { 13 } else { 0 };
    let mut l = ring(
        if second { "echo" } else { "splash" },
        if second { "回波" } else { "点水" },
        start + 49,
        if sparse { 5 } else { 10 },
        0.13,
        if second { BLUE } else { WHITE },
        0.49,
    );
    l["schedule"]["start_tick"] = json!(start);
    l["transform"] = json!({
        "translation":{"const":at},
        "rotation_deg":{"keyframes":[{"tick":start,"value":[0.,0.,0.]},{"tick":start+48,"value":[0.,if sparse{865}else{430},0.]}]}
    });
    l["source"]["settings"]["radius"] =
        keys(&[(start, 0.13), (start + 21, 1.15), (start + 48, 2.1)]);
    l["output"]["config"]["scale"] = keys(&[(start, 0.6), (start + 14, 0.49), (start + 48, 0.12)]);
    l
}
fn reflection(y: f64) -> Value {
    let mut s = forms::empty();
    s.points.clear();
    for (x, z, width) in [
        (-1.12, -2.35, 0.24),
        (-1.03, -1.67, 0.82),
        (-1.18, -0.81, 1.24),
        (-0.91, 0.33, 0.68),
        (-1.12, 1.09, 0.21),
    ] {
        for side in [-1., 1.] {
            dot(&mut s, 0, [x + width * side, 0., z], [1., 0.75, 0.43], 0.43);
        }
    }
    let mut l = rig(s, "reflection", "碎金倒影", 240);
    l["transform"]["translation"] = keys(
        &(0..12)
            .map(|i| (i * 20, [if i % 2 == 0 { 0.21 } else { -0.16 }, y, 0.]))
            .collect::<Vec<_>>(),
    );
    l["reveal"] = keys(&[(15, 0.), (65, 1.)]);
    l
}

fn lantern() -> Value {
    let mut s = forms::empty();
    let fire = &mut s.points[0];
    fire.grain = 1.8;
    fire.color = [1., 0.44, 0.07];
    for side in [-1., 1.] {
        let i = dot(&mut s, 0, [0.46 * side, 0.38, 0.], GOLD, 0.67);
        let j = dot(&mut s, 0, [0.46 * side, -0.38, 0.], GOLD, 0.67);
        connect(&mut s, i, j, 2, [0.22 * side, 0., 0.]);
        dot(&mut s, 0, [0., 0.44 * side, 0.], WHITE, 0.63);
    }
    dot(&mut s, 0, [0., -0.88, 0.], GOLD, 0.52);
    let mut l = rig(s, "lantern", "金灯", 184);
    l["transform"]["translation"] = keys(&[
        (0, [0., 2.55, 0.]),
        (76, [0., 3.36, 0.]),
        (183, [0., 2.55, 0.]),
    ]);
    l
}
fn dust() -> Value {
    let mut l = layers::layer("random_cloud", 184);
    l["id"] = json!("motes");
    l["label"] = json!("浮尘");
    l["schedule"]["interval_ticks"] = json!(1);
    l["source"]["settings"] = json!({"radius":{"const":2.83},"count":{"const":12}});
    l["transform"] = json!({"translation":{"const":[0.,3.15,0.]},"rotation_deg":{"keyframes":[{"tick":0,"value":[0.,0.,0.]},{"tick":183,"value":[70.,213.,0.]}]}});
    l["output"]["config"] = json!({"scale":{"const":0.68},"color":{"const":GOLD}});
    l
}
fn star(warm: bool) -> Value {
    let mut s = forms::empty();
    s.points[0].grain = 1.54;
    let color = if warm { GOLD } else { BLUE };
    s.points[0].color = color;
    for sign in [-1., 1.] {
        for axis in 0..3 {
            let mut v = [0.; 3];
            v[axis] = sign * if axis == 1 { 0.51 } else { 0.37 };
            let k = dot(&mut s, 0, v, color, 0.43);
            connect(&mut s, 0, k, usize::from(axis == 1), [0.; 3]);
        }
    }
    let (id, label, dir) = if warm {
        ("dusk", "昏星", 1.)
    } else {
        ("dawn", "晨星", -1.)
    };
    let mut l = rig(s, id, label, 184);
    l["transform"]["translation"] = keys(&[
        (0, [-4.3 * dir, 3.15 - 1.8 * dir, -1.3 * dir]),
        (92, [0., 3.15 + 0.18 * dir, 0.28 * dir]),
        (183, [4.3 * dir, 3.15 - 1.5 * dir, 0.9 * dir]),
    ]);
    l["transform"]["rotation_deg"] = keys(&[(0, [0.; 3]), (183, [0., 60. * dir, 225. * dir])]);
    l
}

fn pearls(id: &str) -> Value {
    json!({"smart":false,"clearance":0.61,"softness":0.33,"recovery":6,"history":12,"strength":0.87,"budget":97,"cues":[
        {"emitter":id,"role":"secondary","start":88,"end":187,"fade":10,"grain":0.8,"gain":0.72},
        {"emitter":id,"track":1,"role":"glow","start":88,"end":187,"fade":10,"grain":0.63,"gain":0.58},
        {"emitter":id,"track":2,"role":"glow","start":88,"end":187,"fade":10,"grain":0.63,"gain":0.58},
        {"emitter":id,"track":3,"role":"decoration","start":88,"end":187,"fade":10,"grain":0.78,"gain":0.7},
        {"emitter":id,"point":0,"role":"contour","start":0,"end":97,"fade":5},
        {"emitter":id,"track":0,"role":"subject","start":88,"end":187,"fade":8,"grain":1.08,"gain":1.16},
        {"emitter":id,"point":0,"role":"contour","start":177,"end":260,"fade":5}
    ]})
}

fn handoff(id: &str) -> Value {
    let mut cues = json!([
        {"emitter":"moon","role":"subject","start":0,"end":55,"fade":4},
        {"emitter":"moon","role":"decoration","start":55,"end":186,"gain":0.77,"grain":0.88,"fade":10},
        {"emitter":id,"role":"subject","start":44,"end":139,"fade":8},
        {"emitter":id,"role":"secondary","start":139,"end":206,"fade":9,"gain":0.87},
        {"emitter":"splash","role":"subject","start":130,"end":179,"fade":3},
        {"emitter":"moon","role":"subject","start":186,"end":240,"fade":7}
    ]);
    if id == "swallow" {
        cues.as_array_mut().unwrap().extend([
            json!({"emitter":"reflection","role":"ambient","start":0,"end":240}),
            json!({"emitter":"echo","role":"contour","start":143,"end":192,"fade":4}),
        ]);
    }
    json!({"cues":cues,"smart":false,"budget":if id=="swallow"{91}else{26},"clearance":0.31,"softness":0.27,"strength":0.73})
}
fn practice_focus(id: &str) -> Value {
    match id {
        "lantern" => json!({"smart":false,"clearance":0.85,"budget":20,"cues":[
            {"emitter":"lantern","role":"subject","start":0,"end":184},
            {"emitter":"motes","role":"ambient","start":0,"end":184}
        ]}),
        "dusk" => json!({"smart":false,"clearance":0.6,"cues":[
            {"emitter":"dusk","role":"subject","start":0,"end":96,"fade":5},
            {"emitter":"dawn","role":"secondary","start":0,"end":96,"fade":5,"gain":0.74},
            {"emitter":"dusk","role":"secondary","start":96,"end":184,"fade":5,"gain":0.74},
            {"emitter":"dawn","role":"subject","start":96,"end":184,"fade":5}
        ]}),
        _ => json!({"smart":false,"cues":[
            {"emitter":"passage","role":"contour","start":0,"end":184},
            {"emitter":"moon","role":"decoration","start":0,"end":184,"allow":true,"gain":0.78}
        ]}),
    }
}

impl Studio {
    // Re-evaluate the actual tip after editing. These are ordinary layers,
    // so a later gesture can also move a ripple independently of the wing.
    fn water_point(&self, id: &str) -> Option<V> {
        let bird: Skeleton =
            serde_json::from_value(self.doc["emitters"][0]["source"]["settings"].clone()).ok()?;
        let map = self.effect.layer_map(id, TOUCH)?;
        bird.frame(TOUCH)
            .dots
            .iter()
            .take(bird.points.len())
            .map(|p| map.point(*p))
            .min_by(|a, b| a[1].total_cmp(&b[1]))
    }
    fn mirror_step(&mut self, added: Vec<Value>, focus: Option<Value>, tick: u32) {
        let layers = self.doc["emitters"].as_array_mut().unwrap();
        if layers.len() == 1 && layers[0]["id"] == "empty_canvas" {
            layers.clear();
        }
        layers.extend(added);
        if let Some(focus) = focus {
            self.doc["focus"] = focus;
        }
        let Ok(Some(before)) = self.validate_edit() else {
            return;
        };
        self.remember(before);
        // A supporting layer (the pool) may precede the editable skeleton.
        let active = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .position(|l| l["source"]["kind"] == "skeleton")
            .unwrap_or(0);
        self.focus_node(Node::Layer(active));
        self.rig_open();
        self.rig.rest = false;
        self.rig.page = 2;
        self.jump(tick);
        self.camera = self.mirror_camera();
        self.message = "视图 → 视觉焦点   ·   F6 检查构图   ·   Ctrl+Z 撤销这一步".into();
    }
    pub(super) fn mirror_guide(&mut self, ui: &mut Ui) -> bool {
        if self.parent.is_some() || self.rig.page == 11 {
            return false;
        }
        if self.ink_guide(ui)
            || self.lantern_guide(ui)
            || self.bindi_guide(ui)
            || self.blossom_guide(ui)
            || self.lotus_guide(ui)
            || self.bamboo_guide(ui)
            || self.eaves_guide(ui)
            || self.water_guide(ui)
        {
            return true;
        }
        let len = self.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(0);
        let layers = self.doc["emitters"].as_array().unwrap();
        let first = &layers[0];
        let id = first["id"].as_str().unwrap_or("");
        if id == "empty_canvas"
            && layers.len() == 1
            && len == 184
            && first["density"]["const"] == 0.
        {
            ui.heading("水镜 · 分步创作");
            ui.small("先选飞鸟，接着加月弧、点水和焦点段。");
            let mut start = None;
            ui.horizontal_wrapped(|ui| {
                for (i, name) in ["白羽燕", "银线燕", "灯下浮尘", "双星交错", "飞鸟穿月"]
                    .iter()
                    .enumerate()
                {
                    if button(ui, name) {
                        start = Some(i);
                    }
                }
            });
            ui.separator();
            if let Some(i) = start {
                let (layer, tick) = match i {
                    0 | 1 => {
                        self.doc["timeline"]["duration_ticks"] = json!(240);
                        (swallow(i == 1, false), 88)
                    }
                    2 => (lantern(), 76),
                    3 => (star(true), 92),
                    _ => (swallow(true, true), 92),
                };
                self.mirror_step(vec![layer], None, tick);
                return true;
            }
            return false;
        }
        let dragon = len == 260
            && first.pointer("/source/settings/plume/tracks/0/name") == Some(&json!("环珠"))
            && first.pointer("/source/settings/plume/tracks/3/name") == Some(&json!("脊背游光"));
        let full = id == "swallow";
        let bird = len == 240 && (full || id == "swift");
        let exercise = len == 184 && matches!(id, "lantern" | "dusk" | "passage");
        if !(dragon || bird || exercise) {
            return false;
        }
        let tick = match id {
            "swallow" | "swift" => 88,
            "lantern" => 76,
            "dusk" | "passage" => 92,
            _ => 141,
        };
        if self.doc.get("focus").is_some() {
            if self.doc["focus"]["smart"] == false && button(ui, "启用动态留白") {
                self.doc["focus"]["smart"] = json!(true);
                self.finish_edit();
                self.jump(tick);
                return true;
            }
            if self.doc["focus"]["smart"] == true {
                ui.small("视图 → 视觉焦点   ·   F6 检查构图");
            }
            return false;
        }
        let has = |target: &str| layers.iter().any(|l| l["id"] == target);
        let (label, time) = if dragon {
            ("龙首交给光珠", 141)
        } else if exercise && layers.len() == 1 {
            (
                match id {
                    "lantern" => "添浮尘",
                    "dusk" => "添晨星",
                    _ => "添满月",
                },
                tick,
            )
        } else if bird && !has("moon") {
            (if full { "升起满月" } else { "升起月弧" }, 88)
        } else if bird && !has("splash") {
            ("翼尖点水", 150)
        } else {
            (
                match id {
                    "lantern" => "保护灯芯",
                    "dusk" => "交接双星",
                    "passage" => "保留剪影",
                    _ => "月 → 燕 → 水 → 月",
                },
                tick,
            )
        };
        if !button(ui, label) {
            return false;
        }
        let mut extra = vec![];
        let mut focus = None;
        match label {
            "升起满月" | "升起月弧" => extra.push(moon(!full, 240)),
            "添浮尘" => extra.push(dust()),
            "添晨星" => extra.push(star(false)),
            "添满月" => extra.push(moon(false, 184)),
            "翼尖点水" => {
                let Some(at) = self.water_point(id) else {
                    self.message = "请先恢复第 130 刻的飞鸟骨架".into();
                    return false;
                };
                extra.push(ripple(at, false, !full));
                if full {
                    extra.push(ripple(at, true, false));
                    extra.push(reflection(at[1]));
                }
            }
            _ => {
                focus = Some(if dragon {
                    pearls(id)
                } else if exercise {
                    practice_focus(id)
                } else {
                    handoff(id)
                })
            }
        }
        self.mirror_step(extra, focus, time);
        true
    }
}
