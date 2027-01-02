//! Black-box creation exercise. Only GUI events are used after opening the
//! welcome screen. The sole fixture override is a fresh output directory.
mod autumn80;
mod bell86;
mod bloom89;
#[path = "contact/tests.rs"]
mod contact60;
mod edge73;
mod ferry82;
mod flock90;
#[path = "focus/tests.rs"]
mod focus59;
mod free_ride;
mod frost79;
mod hall87;
mod kite75;
mod lamp81;
mod leap74;
mod pearl84;
mod puff88;
mod rain85;
mod reed77;
mod skiff83;
mod skim93;
mod snow78;
mod swallow91;
mod willow76;
mod wing92;
#[path = "pen/tests.rs"]
mod writing70;
use super::*;
use anyhow::Context as _;
use eframe::egui::{Context, Event, Pos2, Rect, vec2};

struct Session {
    app: Studio,
    ctx: Context,
    time: f64,
    log: Vec<String>,
}
fn down(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}
impl Session {
    fn draw(&mut self, events: Vec<Event>) {
        self.modified(events, Default::default());
    }
    fn modified(&mut self, events: Vec<Event>, modifiers: egui::Modifiers) {
        self.time += 0.035;
        let size = self
            .ctx
            .data(|d| d.get_temp(egui::Id::new("creation.viewport")))
            .unwrap_or_else(|| vec2(1540., 970.));
        let _ = self.ctx.run(
            egui::RawInput {
                time: Some(self.time),
                modifiers,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| self.app.draw(ctx),
        );
    }
    fn open_older_example(&mut self, label: &str) {
        // The welcome pane scrolls independently. Use the wheel over the list
        // before clicking its last rows, which may start below the window.
        self.draw(vec![]);
        self.draw(vec![]);
        let rect = |label| {
            self.ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", label))))
                .unwrap()
        };
        let anchor = rect("空白造型").center();
        let target = rect(label);
        if target.bottom() > self.ctx.content_rect().bottom() - 24. {
            self.draw(vec![Event::PointerMoved(anchor)]);
            self.draw(vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., anchor.y - target.center().y),
                modifiers: Default::default(),
            }]);
            for _ in 0..12 {
                self.draw(vec![]);
            }
        }
        self.click(label);
    }
    fn click(&mut self, label: &str) {
        let id = egui::Id::new(("assembly", label));
        let menus = ["更多作品", "更多练习", "选择作品", "选择练习"];
        self.ctx.data_mut(|d| {
            for key in std::iter::once(label).chain(menus) {
                d.remove::<Rect>(egui::Id::new(("assembly", key)));
            }
        });
        self.draw(vec![]);
        self.draw(vec![]);
        // Exercise older presets through the same overflow menu used on a laptop.
        if !menus.contains(&label)
            && self.ctx.data(|d| d.get_temp::<Rect>(id).is_none())
            && let Some(menu) = menus.into_iter().find(|&m| {
                self.ctx
                    .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", m))).is_some())
            })
        {
            self.click(menu);
            self.draw(vec![]);
            self.draw(vec![]);
        }
        let p = self
            .ctx
            .data(|d| d.get_temp::<Rect>(id))
            .unwrap_or_else(|| panic!("找不到 {label} / {:?} / {}", self.log, self.app.message))
            .center();
        self.draw(vec![Event::PointerMoved(p)]);
        self.draw(vec![down(p, true)]);
        self.draw(vec![down(p, false)]);
        self.log.push(label.into());
        assert!(
            !self.app.message.starts_with("无法修改"),
            "{} / {:?}",
            self.app.message,
            self.log
        );
    }
    fn type_text(&mut self, label: &str, name: &str) {
        self.click(label);
        self.draw(vec![Event::Text(name.into())]);
        self.log.push(name.into());
    }
    // Like a user tracing visible landmarks. Read the projected positions but
    // send only pointer events to Studio, including the actual button release.
    fn trace(&mut self, title: &str, uvs: &[[f64; 2]]) {
        self.draw(vec![]);
        let before = self.app.snapshot.clone();
        let id = self.app.doc["emitters"][self.app.selected]["id"]
            .as_str()
            .unwrap();
        let s = self.app.effect.surface(id).unwrap();
        let map = self.app.effect.layer_map(id, self.app.tick).unwrap();
        let rect = self.app.editor.rect.unwrap();
        let net = s.controls(self.app.tick);
        let points: Vec<_> = uvs
            .iter()
            .map(|&uv| {
                let pos = map.point(mcfx::effect::morph::patch(&net, uv));
                self.app.camera.project(rect, pos.map(|x| x as f32)).0
            })
            .collect();
        assert!(points.iter().all(|q| rect.contains(*q)));
        self.draw(vec![Event::PointerMoved(points[0])]);
        self.draw(vec![down(points[0], true)]);
        for &q in &points[1..] {
            self.draw(vec![Event::PointerMoved(q)]);
        }
        self.draw(vec![down(*points.last().unwrap(), false)]);
        assert!(
            before != self.app.snapshot,
            "{title} 未生效 {:?} / {}",
            self.log,
            self.app.message
        );
        self.log.push(title.into());
    }
    // The fixtures use the visible fold lines as landmarks. Only send pointer
    // events to draw each stroke, including all seam crossings.
    fn fold_stroke(&mut self, label: &str, coords: &[[f64; 2]]) {
        self.draw(vec![]);
        let rect = self.app.editor.rect.unwrap();
        let before = self.app.snapshot.clone();
        let points =
            coords
                .iter()
                .map(|&[x, y]| {
                    let i = (x.floor() as usize).min(7);
                    let id = self.app.doc["emitters"][i]["id"].as_str().unwrap();
                    let s = self.app.effect.surface(id).unwrap();
                    let t = self.app.tick;
                    let world = self.app.effect.layer_map(id, t).unwrap().point(
                        mcfx::effect::morph::patch(&s.controls(t), [x - i as f64, y]),
                    );
                    self.app.camera.project(rect, world.map(|v| v as f32)).0
                })
                .collect::<Vec<_>>();
        assert!(
            points.iter().all(|p| rect.contains(*p)),
            "{label} 画布外 {rect:?} {points:?}"
        );
        self.draw(vec![Event::PointerMoved(points[0]), down(points[0], true)]);
        for &p in &points[1..] {
            self.draw(vec![Event::PointerMoved(p)]);
        }
        self.draw(vec![down(*points.last().unwrap(), false)]);
        assert!(
            before != self.app.snapshot,
            "{label} {} {:?}",
            self.app.message,
            self.log
        );
        self.log.push(label.to_string());
    }
    fn stroke(&mut self, index: usize) {
        self.draw(vec![]);
        let before = self.app.snapshot.clone();
        let rect = self.app.editor.rect.unwrap();
        let id = self.app.doc["emitters"][self.app.selected]["id"]
            .as_str()
            .unwrap();
        let s = self.app.effect.surface(id).unwrap();
        let world = self
            .app
            .effect
            .layer_map(id, self.app.tick)
            .unwrap()
            .point(s.controls(self.app.tick)[index]);
        let p = self.app.camera.project(rect, world.map(|x| x as f32)).0;
        assert!(rect.contains(p));
        self.draw(vec![Event::PointerMoved(p), down(p, true)]);
        let q = p + vec2(9., -6.);
        self.draw(vec![Event::PointerMoved(q)]);
        self.draw(vec![down(q, false)]);
        assert!(before != self.app.snapshot, "笔触未修改源面");
        self.log
            .push(format!("视口控制点 {} 向右上拖动 9 × 6 px", index + 1));
    }
}
fn exercise(id: &str, title: &str, recipe: &[&str]) -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    let dir = test_directory(id)?;
    app.root = dir.clone();
    app.workflow(None)?;
    let mut run = Session {
        app,
        ctx,
        time: 0.,
        log: vec![],
    };
    run.click("空白造型");
    run.draw(vec![]);
    ensure!(run.app.effect.frame(0)?.is_empty(), "画布不为空");
    run.type_text("作品 ID", id);
    run.type_text("作品名称", title);
    run.click("命名");
    ensure!(
        run.app.doc["id"] == id && run.app.doc["label"] == title,
        "命名失败 {}",
        run.app.message
    );
    for &step in recipe {
        match step {
            "扇缘" | "扇纹" => {
                let arc = (0..=64)
                    .map(|k| {
                        let x = 0.035 + 7.93 * k as f64 / 64.;
                        [
                            x,
                            if step == "扇缘" {
                                0.986
                            } else {
                                0.78 + 0.093 * (x * std::f64::consts::PI).cos()
                            },
                        ]
                    })
                    .collect::<Vec<_>>();
                run.fold_stroke(step, &arc);
                assert_eq!(
                    run.app.doc["routes"].as_array().unwrap().last().unwrap()["parts"]
                        .as_array()
                        .unwrap()
                        .len(),
                    8
                );
            }
            "左支" | "右支" => {
                let pts = (0..=30)
                    .map(|k| {
                        let t = k as f64 / 30.;
                        let x = 0.05 + 2.85 * t;
                        [
                            if step == "左支" { 4. - x } else { 4. + x },
                            0.985 - 0.6 * t + 0.085 * (t * std::f64::consts::TAU).sin(),
                        ]
                    })
                    .collect::<Vec<_>>();
                run.fold_stroke(step, &pts);
            }
            "绘制权重" => run.stroke(7),
            "根尖渐变" => run.trace(step, &[[0.5, 0.04], [0.5, 0.94]]),
            "掩翅根" => run.trace(step, &[[0.16, 0.08], [0.84, 0.08]]),
            "主脉" => run.trace(
                step,
                &[
                    [0.52, 0.03],
                    [0.58, 0.20],
                    [0.65, 0.37],
                    [0.69, 0.52],
                    [0.73, 0.66],
                    [0.72, 0.80],
                    [0.62, 0.97],
                ],
            ),
            "金环" => run.trace(
                step,
                &(0..=20)
                    .map(|i| {
                        let (a, b) = (i as f64 * std::f64::consts::TAU / 20.).sin_cos();
                        [0.37 + 0.185 * b, 0.674 + 0.092 * a]
                    })
                    .collect::<Vec<_>>(),
            ),
            "尾羽" => run.trace(
                step,
                &[
                    [0.42, 0.05],
                    [0.43, 0.24],
                    [0.51, 0.5],
                    [0.5, 0.68],
                    [0.41, 0.88],
                    [0.28, 0.96],
                ],
            ),
            "翅缘" => run.trace(
                step,
                &[[0.03, 0.53], [0.03, 0.62], [0.03, 0.7], [0.04, 0.8]],
            ),
            _ => run.click(step),
        }
    }
    run.click("保存副本");
    let src = dir.join(format!("projects/{id}-001.mcfx.json"));
    let bytes = fs::read(&src)
        .with_context(|| format!("GUI 未保存 {} {}", src.display(), run.app.message))?;
    ensure!(!run.app.dirty() && run.app.doc == serde_json::from_slice::<Value>(&bytes)?);
    run.click(if recipe.contains(&"书写笔") {
        "独立导出"
    } else {
        "导出数据包"
    });
    for _ in 0..3000 {
        if run.app.exporting.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
        run.draw(vec![]);
    }
    ensure!(
        run.app.message.starts_with("已导出"),
        "{} {:?}",
        run.app.message,
        run.log
    );
    ensure!(dir.join(format!("packs/fx{id}/pack.mcmeta")).exists());
    ensure!(bytes == fs::read(dir.join(format!("projects/{id}-002.mcfx.json")))?);
    let log = run.log.join(" → ");
    eprintln!("{id}: {log}");
    if let Some(dest) = std::env::var_os("MCFX_GUI_CAPTURE") {
        let target = PathBuf::from(dest);
        fs::create_dir_all(&target)?;
        fs::copy(src, target.join(format!("{id}.mcfx.json")))?;
        fs::write(target.join(format!("{id}.txt")), log)?;
        if matches!(id, "luan" | "suling" | "whelp") {
            run.app.archive_rig(&target, id, title)?;
        }
    } else if id == "swift_d" {
        // The follow-up is a controlled edit of the existing smart version,
        // so it needs no duplicate example in the starter project.
        let mut expected: Value = serde_json::from_slice(flow::builtin_bytes("swift_c")?)?;
        expected["id"] = json!(id);
        expected["label"] = json!(title);
        for layer in expected["emitters"].as_array_mut().unwrap() {
            if matches!(layer["id"].as_str(), Some("tail_high" | "tail_low")) {
                layer["cadence"]["minimum"] = json!(4);
            }
        }
        ensure!(
            bytes == serde_json::to_vec_pretty(&expected)?,
            "四点保底改动了其他参数"
        );
        if let Some(folder) = std::env::var_os("MCFX_SWIFT_STUDY") {
            let actual = fs::read(PathBuf::from(folder).join("guard/swift_d.mcfx.json"))?;
            ensure!(bytes == actual.strip_suffix(b"\n").unwrap_or(&actual));
        }
    } else {
        let existing = fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../examples/{id}.mcfx.json")),
        )?;
        ensure!(bytes == existing, "{id} 图形界面重做结果与留档不符");
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn gui_only_from_blank() -> Result<()> {
    let mut wings = vec![
        "上翅",
        "左右镜像",
        "固定根部",
        "展翼",
        "振翅",
        "飘散",
        "笔刷",
        "启用笔刷",
        "权重",
        "绘制权重",
        "组合",
        "尾翅",
        "左右镜像",
        "固定根部",
        "展翼",
        "迟拍",
        "飘散",
        "纺锤",
        "汇聚",
        "飘散",
        "弧须",
        "左右镜像",
        "汇聚",
        "飘散",
        "眼斑",
        "左右镜像",
        "展翼",
        "振翅",
        "飘散",
        "翅脉",
        "左右镜像",
        "展翼",
        "振翅",
        "飘散",
        "弧线飞行",
    ];
    exercise("wing", "蝶梦 · 振羽", &wings)?;
    wings.push("轮廓减量");
    exercise("airwing", "蝶梦 · 轻羽", &wings)?;
    exercise(
        "flora",
        "花信 · 重绽",
        &[
            "长瓣",
            "倾斜花面",
            "七等分",
            "固定根部",
            "含苞",
            "飘散",
            "短瓣",
            "倾斜花面",
            "五等分",
            "固定根部",
            "含苞",
            "飘散",
            "花蕊",
            "倾斜花面",
            "汇聚",
            "飘散",
        ],
    )?;
    Ok(())
}

#[test]
fn projected_paint_cancel_undo_and_mesh_editing() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut r = Session {
        app,
        ctx,
        time: 0.,
        log: vec![],
    };
    for label in ["空白造型", "方片", "笔刷", "启用笔刷", "鼓起"] {
        r.click(label);
    }
    let init = r.app.snapshot.clone();
    let undo = r.app.undo.len();
    r.stroke(6);
    assert_eq!(r.app.undo.len(), undo + 1);
    let sculpted = r.app.snapshot.clone();
    r.app.history(true);
    assert!(init == r.app.snapshot);
    r.app.history(false);
    assert!(sculpted == r.app.snapshot);
    let center = r.app.editor.rect.unwrap().center();
    r.draw(vec![Event::PointerMoved(center), down(center, true)]);
    r.draw(vec![Event::PointerMoved(center + vec2(20., 0.))]);
    assert!(sculpted != r.app.snapshot);
    r.draw(vec![Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }]);
    r.draw(vec![down(center, false)]);
    assert!(sculpted == r.app.snapshot);
    r.click("副本与共边");
    assert!(sculpted == r.app.snapshot);
    r.click("镜像 X");
    assert_eq!(r.app.effect.frame(62)?.len(), 176);
    r.click("转为独立曲面");
    assert_eq!(r.app.doc["emitters"].as_array().unwrap().len(), 2);
    r.click("左右细分");
    assert_eq!(r.app.doc["emitters"].as_array().unwrap().len(), 3);
    assert!(r.app.doc["emitters"][2]["seam"]["smooth"] == true);
    assert_eq!(r.app.effect.frame(62)?.len(), 176);
    r.click("解除接缝");
    assert!(r.app.doc["emitters"][2].get("seam").is_none());
    Ok(())
}
#[test]
fn all_tabs_can_inspect_a_linked_surface_without_edits() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(WING)?;
    let initial = app.snapshot.clone();
    let mut r = Session {
        app,
        ctx,
        time: 0.,
        log: vec![],
    };
    for tab in [
        Tab::Home,
        Tab::View,
        Tab::Project,
        Tab::Draw,
        Tab::Animate,
        Tab::Field,
        Tab::Budget,
        Tab::Life,
        Tab::Emit,
    ] {
        r.app.choose_tab(tab);
        r.draw(vec![]);
        r.draw(vec![]);
        assert!(
            initial == r.app.snapshot,
            "inspecting {tab:?} changed source"
        );
    }
    Ok(())
}

#[test]
fn gui_only_from_blank_pose53() -> Result<()> {
    for (id, title, base) in [
        ("crane", "云汀 · 惊鸿", "仙鹤骨架"),
        ("egret", "云汀 · 一羽", "一羽骨架"),
    ] {
        exercise(
            id,
            title,
            &["骨架", base, "姿态", "惊鸿六式", "动态 IK", "双足着地"],
        )?;
    }
    for (id, title, follow) in [
        ("glanceb", "云海 · 回眸 · 姿态", false),
        ("glance", "云海 · 回眸", true),
    ] {
        let mut recipe = vec![
            "骨架",
            "游龙骨架",
            "路径",
            "延展到 260 刻",
            "盘旋路径",
            "动作轨",
            "六段动作",
            "约束",
            "停驻回望",
            "多视角",
            "三面保护",
            "姿态",
            "昂首回望",
        ];
        if follow {
            recipe.extend(["动态 IK", "追光注视"])
        }
        exercise(id, title, &recipe)?;
    }
    Ok(())
}
#[test]
fn gui_only_from_blank_choreo52() -> Result<()> {
    for (id, name, base) in [
        ("coil", "云海 · 盘龙", "游龙骨架"),
        ("brush", "云海 · 行墨", "一笔骨架"),
    ] {
        exercise(
            id,
            name,
            &[
                "骨架",
                base,
                "路径",
                "延展到 260 刻",
                "盘旋路径",
                "动作轨",
                "六段动作",
                "约束",
                "停驻回望",
                "多视角",
                "三面保护",
            ],
        )?;
    }
    for (id, name, step) in [
        ("tide_r", "灯河 · 洄游 · 整移", "洄游整移"),
        ("tide", "灯河 · 洄游", "洄游跟随"),
    ] {
        exercise(
            id,
            name,
            &[
                "灯岸",
                "加密一档",
                "汇入长河",
                "月色",
                "汇入长河",
                "星芒",
                "节奏",
                "节奏练习",
                "双流合星",
                "编队",
                "编队练习",
                "星落离场",
                step,
                "编排",
                "余烬",
            ],
        )?;
    }
    Ok(())
}
#[test]
fn gui_only_from_blank_rig51() -> Result<()> {
    for (id, name, base) in [
        ("dragon", "云海 · 游龙", "游龙骨架"),
        ("inkline", "云海 · 一笔", "一笔骨架"),
    ] {
        exercise(
            id,
            name,
            &[
                "骨架",
                base,
                "动作",
                "游动波",
                "惯性摆动",
                "多视角",
                "三面保护",
            ],
        )?;
    }
    for (id, name, step) in [
        ("carp_n", "灯河 · 灵鲤 · 骨架", "灵鲤骨架"),
        ("carp", "灯河 · 灵鲤", "灵鲤保护"),
    ] {
        exercise(
            id,
            name,
            &[
                "灯岸",
                "加密一档",
                "汇入长河",
                "月色",
                "汇入长河",
                "星芒",
                "节奏",
                "节奏练习",
                "双流合星",
                "编队",
                "编队练习",
                "星落离场",
                step,
                "编排",
                "余烬",
            ],
        )?;
    }
    Ok(())
}
#[test]
fn gui_only_from_blank_fin50() -> Result<()> {
    exercise(
        "jin_p",
        "灯河 · 锦游 · 外观",
        &[
            "灯岸",
            "加密一档",
            "汇入长河",
            "月色",
            "汇入长河",
            "星芒",
            "节奏",
            "节奏练习",
            "双流合星",
            "编队",
            "编队练习",
            "星落离场",
            "锦游外观",
            "编排",
            "余烬",
        ],
    )?;
    exercise(
        "bai_p",
        "灯河 · 白描 · 外观",
        &[
            "灯岸",
            "汇入长河",
            "小星芒",
            "节奏",
            "节奏练习",
            "一线收束",
            "编队",
            "编队练习",
            "余芒离场",
            "白描外观",
            "编排",
        ],
    )?;
    exercise(
        "jin",
        "灯河 · 锦游",
        &[
            "灯岸",
            "加密一档",
            "汇入长河",
            "月色",
            "汇入长河",
            "星芒",
            "节奏",
            "节奏练习",
            "双流合星",
            "编队",
            "编队练习",
            "星落离场",
            "锦游智能",
            "编排",
            "余烬",
        ],
    )?;
    exercise(
        "bai",
        "灯河 · 白描",
        &[
            "灯岸",
            "汇入长河",
            "小星芒",
            "节奏",
            "节奏练习",
            "一线收束",
            "编队",
            "编队练习",
            "余芒离场",
            "白描智能",
            "编排",
        ],
    )?;
    Ok(())
}

#[test]
fn gui_only_from_blank_shoal49() -> Result<()> {
    exercise(
        "shoal",
        "灯河 · 游鳞",
        &[
            "灯岸",
            "加密一档",
            "汇入长河",
            "月色",
            "汇入长河",
            "星芒",
            "节奏",
            "节奏练习",
            "双流合星",
            "编队",
            "编队练习",
            "星落离场",
            "游鳞鱼群",
            "编排",
            "余烬",
        ],
    )?;
    exercise(
        "koi",
        "灯河 · 一尾",
        &[
            "灯岸",
            "汇入长河",
            "小星芒",
            "节奏",
            "节奏练习",
            "一线收束",
            "编队",
            "编队练习",
            "余芒离场",
            "一尾金鳞",
            "编排",
        ],
    )
}

#[test]
fn gui_only_from_blank_ripple48() -> Result<()> {
    exercise(
        "starlet",
        "灯河 · 星漪",
        &[
            "灯岸",
            "加密一档",
            "汇入长河",
            "月色",
            "汇入长河",
            "星芒",
            "节奏",
            "节奏练习",
            "双流合星",
            "编队",
            "编队练习",
            "星落离场",
            "星漪金环",
            "编排",
            "余烬",
        ],
    )?;
    exercise(
        "eddy",
        "灯河 · 微澜",
        &[
            "灯岸",
            "汇入长河",
            "小星芒",
            "节奏",
            "节奏练习",
            "一线收束",
            "编队",
            "编队练习",
            "余芒离场",
            "微澜轻弧",
            "编排",
        ],
    )
}

#[test]
fn gui_only_from_blank_rain47() -> Result<()> {
    exercise(
        "rain",
        "灯河 · 星雨",
        &[
            "灯岸",
            "加密一档",
            "汇入长河",
            "月色",
            "汇入长河",
            "星芒",
            "节奏",
            "节奏练习",
            "双流合星",
            "编队",
            "编队练习",
            "星落离场",
            "星雨事件",
            "编排",
            "余烬",
        ],
    )?;
    exercise(
        "twinkle",
        "灯河 · 点星",
        &[
            "灯岸",
            "汇入长河",
            "小星芒",
            "节奏",
            "节奏练习",
            "一线收束",
            "编队",
            "编队练习",
            "余芒离场",
            "点星事件",
            "编排",
        ],
    )
}

#[test]
fn gui_only_from_blank_meteor46() -> Result<()> {
    exercise(
        "meteor",
        "灯河 · 星落",
        &[
            "灯岸",
            "加密一档",
            "汇入长河",
            "月色",
            "汇入长河",
            "星芒",
            "节奏",
            "节奏练习",
            "双流合星",
            "编队",
            "编队练习",
            "星落离场",
            "编排",
            "余烬",
        ],
    )?;
    exercise(
        "vesper",
        "灯河 · 余芒",
        &[
            "灯岸",
            "汇入长河",
            "小星芒",
            "节奏",
            "节奏练习",
            "一线收束",
            "编队",
            "编队练习",
            "余芒离场",
            "编排",
        ],
    )
}

#[test]
fn gui_only_from_blank_ever45() -> Result<()> {
    exercise(
        "ever",
        "灯河 · 长明",
        &[
            "灯岸",
            "加密一档",
            "汇入长河",
            "月色",
            "汇入长河",
            "星芒",
            "节奏",
            "节奏练习",
            "双流合星",
            "编队",
            "编队练习",
            "长明星花",
            "编排",
            "余烬",
        ],
    )?;
    exercise(
        "six",
        "灯河 · 六芒",
        &[
            "灯岸",
            "汇入长河",
            "小星芒",
            "节奏",
            "节奏练习",
            "一线收束",
            "编队",
            "编队练习",
            "六芒留白",
            "编排",
        ],
    )
}

#[test]
fn gui_only_from_blank_aster44() -> Result<()> {
    exercise(
        "aster",
        "灯河 · 星绽",
        &[
            "灯岸",
            "加密一档",
            "汇入长河",
            "月色",
            "汇入长河",
            "节奏",
            "节奏练习",
            "双流合星",
            "编队",
            "编队练习",
            "双环星绽",
            "编排",
            "星芒",
            "余烬",
        ],
    )?;
    exercise(
        "bow",
        "灯河 · 月弦",
        &[
            "灯岸",
            "汇入长河",
            "节奏",
            "节奏练习",
            "一线收束",
            "编队",
            "编队练习",
            "开弓月弦",
            "编排",
            "小星芒",
        ],
    )
}

#[test]
fn gui_only_from_blank_crown43() -> Result<()> {
    exercise(
        "crown",
        "灯河 · 星冕",
        &[
            "灯岸",
            "加密一档",
            "汇入长河",
            "月色",
            "汇入长河",
            "节奏",
            "节奏练习",
            "双流合星",
            "编队",
            "编队练习",
            "交错双环",
            "编排",
            "星芒",
            "余烬",
        ],
    )?;
    exercise(
        "lune",
        "灯河 · 月弧",
        &[
            "灯岸",
            "汇入长河",
            "节奏",
            "节奏练习",
            "一线收束",
            "编队",
            "编队练习",
            "月弧留白",
            "编排",
            "小星芒",
        ],
    )
}

#[test]
fn gui_only_from_blank_tempo() -> Result<()> {
    for (id, title, style) in [
        ("even", "灯河 · 引星 · 等距版", "等距行进"),
        ("tempo", "灯河 · 合星", "双流合星"),
    ] {
        exercise(
            id,
            title,
            &[
                "灯岸",
                "加密一档",
                "汇入长河",
                "月色",
                "汇入长河",
                "节奏",
                "节奏练习",
                style,
                "编排",
                "星芒",
                "余烬",
            ],
        )?;
    }
    exercise(
        "line",
        "灯河 · 一线",
        &[
            "灯岸",
            "汇入长河",
            "节奏",
            "节奏练习",
            "一线收束",
            "编排",
            "小星芒",
        ],
    )
}
#[test]
fn gui_only_from_blank_river() -> Result<()> {
    exercise("drift", "灯河 · 直升", &["灯岸", "小星芒"])?;
    exercise("reed", "灯河 · 疏星", &["灯岸", "汇入长河", "小星芒"])?;
    exercise(
        "river",
        "灯河 · 引星",
        &[
            "灯岸",
            "加密一档",
            "汇入长河",
            "月色",
            "汇入长河",
            "星芒",
            "余烬",
        ],
    )
}
#[test]
fn gui_only_from_blank_ink() -> Result<()> {
    let mut steps = vec![
        "上翅",
        "左右镜像",
        "固定根部",
        "展翼",
        "振翅",
        "飘散",
        "笔刷",
        "启用笔刷",
        "权重",
        "绘制权重",
        "组合",
        "绘色",
        "渐变",
        "深海",
        "根尖渐变",
        "遮挡",
        "掩翅根",
        "流光",
        "扫光",
        "画笔",
        "暮紫",
        "翅缘",
        "流光",
        "呼吸",
        "描线",
        "晨金",
        "额外加点",
        "主脉",
        "流光",
        "沿线",
        "描线",
        "金环",
        "流光",
        "沿线",
        "回到组合",
        "尾翅",
        "左右镜像",
        "固定根部",
        "展翼",
        "迟拍",
        "飘散",
        "绘色",
        "渐变",
        "暮紫",
        "根尖渐变",
        "流光",
        "扫光",
        "描线",
        "深海",
        "额外加点",
        "尾羽",
        "流光",
        "沿线",
        "回到组合",
        "纺锤",
        "汇聚",
        "飘散",
        "绘色",
        "调色",
        "晨金",
        "整面填充",
        "流光",
        "呼吸",
        "回到组合",
        "弧须",
        "左右镜像",
        "汇聚",
        "飘散",
        "弧线飞行",
    ];
    if std::env::var_os("MCFX_GUI_CAPTURE").is_none() || std::env::var_os("MCFX_NEW_ONLY").is_none()
    {
        exercise("glow", "蝶梦 · 流光", &steps)?;
    }
    let mut halo = steps.clone();
    let ix = halo.iter().position(|&s| s == "金环").unwrap() + 3;
    halo.insert(ix, "连续环行");
    let mut scales = halo.clone();
    scales.splice(ix + 1..ix + 1, ["用作发射源", "浮尘", "返回绘色"]);
    scales.extend(["编辑发射源", "预留轨迹", "返回组合"]);
    let mut stars = scales.clone();
    stars.extend([
        "首个面片",
        "多重发射",
        "星屑",
        "星尘",
        "联合预留",
        "返回面片",
    ]);
    exercise("stars", "蝶梦 · 星屑", &stars)?;
    let morning = vec![
        "长瓣",
        "倾斜花面",
        "七等分",
        "固定根部",
        "含苞",
        "飘散",
        "绘色",
        "渐变",
        "丹霞",
        "根尖渐变",
        "流光",
        "扩散",
        "回到组合",
        "短瓣",
        "倾斜花面",
        "五等分",
        "固定根部",
        "含苞",
        "飘散",
        "绘色",
        "渐变",
        "晨金",
        "根尖渐变",
        "流光",
        "扩散",
        "回到组合",
        "花蕊",
        "倾斜花面",
        "汇聚",
        "飘散",
        "绘色",
        "调色",
        "晨金",
        "整面填充",
        "流光",
        "呼吸",
        "回到组合",
    ];
    let mut flower = morning.clone();
    let mut sparse = flower.clone();
    flower.extend([
        "首个面片",
        "多重发射",
        "掠光",
        "萤点",
        "联合预留",
        "返回面片",
    ]);
    sparse.extend([
        "轮廓减量",
        "首个面片",
        "多重发射",
        "萤点",
        "联合预留",
        "返回面片",
    ]);
    let mut pearl = flower.clone();
    pearl.pop();
    pearl.extend([
        "行为",
        "归心弧",
        "节奏",
        "节奏练习",
        "同步回归",
        "编队",
        "编队练习",
        "露华花冠",
        "返回面片",
    ]);
    if std::env::var_os("MCFX_ONLY44").is_none() {
        let mut gleam = pearl.clone();
        let idx = gleam.iter().position(|&s| s == "露华花冠").unwrap();
        if std::env::var_os("MCFX_ONLY45").is_none() {
            gleam[idx] = "风种离场";
            let mut scent = gleam.clone();
            scent.insert(idx + 1, "留香事件");
            let mut aroma = scent.clone();
            aroma[idx + 1] = "香痕双瓣";
            let mut nectar = aroma.clone();
            nectar[idx + 1] = "蝶醒外观";
            exercise("wake_p", "花信 · 蝶醒 · 外观", &nectar)?;
            nectar[idx + 1] = "蝶醒智能";
            exercise("wake", "花信 · 蝶醒", &nectar)?;
            if std::env::var_os("MCFX_ONLY50").is_some() {
                return Ok(());
            }
            nectar[idx + 1] = "逐香光蝶";
            exercise("nectar", "花信 · 逐香", &nectar)?;
            if std::env::var_os("MCFX_GUI_CAPTURE").is_some()
                && std::env::var_os("MCFX_ONLY49").is_some()
            {
                return Ok(());
            }
            exercise("aroma", "花信 · 香痕", &aroma)?;
            if std::env::var_os("MCFX_GUI_CAPTURE").is_some()
                && std::env::var_os("MCFX_ONLY48").is_some()
            {
                return Ok(());
            }
            exercise("scent", "花信 · 留香", &scent)?;
            if std::env::var_os("MCFX_GUI_CAPTURE").is_some()
                && std::env::var_os("MCFX_ONLY47").is_some()
            {
                return Ok(());
            }
            exercise("zephyr", "花信 · 风种", &gleam)?;
            if std::env::var_os("MCFX_GUI_CAPTURE").is_some()
                && std::env::var_os("MCFX_ONLY46").is_some()
            {
                return Ok(());
            }
        }
        gleam[idx] = "凝光花冠";
        exercise("gleam", "花信 · 凝光", &gleam)?;
        if std::env::var_os("MCFX_GUI_CAPTURE").is_some()
            && std::env::var_os("MCFX_ONLY45").is_some()
        {
            return Ok(());
        }
    }
    exercise("pearl", "花信 · 露华", &pearl)?;
    if std::env::var_os("MCFX_GUI_CAPTURE").is_some() && std::env::var_os("MCFX_ONLY44").is_some() {
        return Ok(());
    }
    let mut home = flower.clone();
    home.pop();
    home.extend(["行为", "归心弧", "返回面片"]);
    exercise("home", "花信 · 归萤", &home)?;
    home.pop();
    home.extend(["节奏", "节奏练习", "同步回归", "返回面片"]);
    exercise("chime", "花信 · 归萤 · 同步版", &home)?;
    home.pop();
    home.extend(["编队", "编队练习", "露珠环", "返回面片"]);
    exercise("dew", "花信 · 凝露", &home)?;
    exercise("firefly", "花信 · 流萤", &flower)?;
    exercise("ember", "花信 · 萤火", &sparse)?;
    if std::env::var_os("MCFX_GUI_CAPTURE").is_some() && std::env::var_os("MCFX_NEW_ONLY").is_some()
    {
        return Ok(());
    }
    exercise("scales", "蝶梦 · 鳞光", &scales)?;
    if std::env::var_os("MCFX_NEW_ONLY").is_none() || std::env::var_os("MCFX_GUI_CAPTURE").is_none()
    {
        exercise("halo", "蝶梦 · 回环", &halo)?;
    }
    if std::env::var_os("MCFX_GUI_CAPTURE").is_some() && std::env::var_os("MCFX_NEW_ONLY").is_some()
    {
        return Ok(());
    }

    steps.push("轮廓减量");
    exercise("glint", "蝶梦 · 微光", &steps)?;
    exercise("pollen", "花信 · 朝露", &morning)?;
    Ok(())
}

#[test]
fn ink_path_repair_masks_history_and_lane_drag() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut r = Session {
        app,
        ctx,
        time: 0.,
        log: vec![],
    };
    for label in ["空白造型", "方片", "绘色", "画笔", "晨金"] {
        r.click(label);
    }
    let init = r.app.snapshot.clone();
    r.trace("中线", &[[0.18, 0.5], [0.82, 0.5]]);
    let first = r.app.snapshot.clone();
    r.click("遮挡");
    r.trace("遮挡笔触", &[[0.45, 0.5], [0.55, 0.5]]);
    let painted = |r: &Session| sculpt::settings(&r.app.doc["emitters"][0]).paint[0].clone();
    assert!(painted(&r).mask_at([0.5, 0.5]) < 0.01);
    r.click("恢复");
    r.trace("恢复笔触", &[[0.45, 0.5], [0.55, 0.5]]);
    assert!(painted(&r).mask_at([0.5, 0.5]) > 0.99);
    r.app.history(true);
    r.app.history(true);
    assert!(first == r.app.snapshot);
    r.app.history(true);
    assert!(init == r.app.snapshot);
    r.app.history(false);
    r.click("色层");
    r.click("转描线");
    assert_eq!(painted(&r).samples, 17);
    assert_eq!(r.app.effect.counts.peak, 88);
    let line = r.app.snapshot.clone();
    r.click("修线");
    r.trace("局部修线", &[[0.5, 0.5], [0.5, 0.7]]);
    assert!(painted(&r).path.iter().any(|p| p[1] > 0.6));
    r.app.history(true);
    assert!(r.app.snapshot == line);
    r.click("流光");
    r.click("沿线");
    r.click("此刻加帧");
    assert_eq!(painted(&r).flow.unwrap().keys.len(), 3);
    let before = r.app.snapshot.clone();
    let rect = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new("ink-lane")))
        .unwrap();
    let pos = |t: f32| Pos2::new(rect.left() + t / 183. * rect.width(), rect.center().y + 6.);
    let old = pos(62.);
    let new = pos(82.);
    r.draw(vec![Event::PointerMoved(old), down(old, true)]);
    r.draw(vec![Event::PointerMoved(new)]);
    r.draw(vec![down(new, false)]);
    assert_eq!(painted(&r).flow.unwrap().keys[1].tick, 82);
    r.app.history(true);
    assert!(before == r.app.snapshot);
    r.click("删帧");
    assert_eq!(painted(&r).flow.unwrap().keys.len(), 3);
    r.draw(vec![Event::PointerMoved(old), down(old, true)]);
    r.draw(vec![down(old, false)]);
    r.click("删帧");
    assert_eq!(painted(&r).flow.unwrap().keys.len(), 2);
    r.app.history(true);
    assert!(r.app.snapshot == before);
    r.click("描线");
    let point = r.app.editor.rect.unwrap().center();
    r.draw(vec![Event::PointerMoved(point), down(point, true)]);
    r.draw(vec![Event::PointerMoved(point + vec2(40., 15.))]);
    assert!(r.app.ink.stroke.is_some());
    r.draw(vec![Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }]);
    r.draw(vec![down(point, false)]);
    assert!(r.app.ink.stroke.is_none() && before == r.app.snapshot);
    Ok(())
}
#[test]
fn ink_welcome_link_and_empty_space_navigation() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    r.open_older_example("折扇 · 游金");
    r.draw(vec![]);
    assert_eq!(r.app.doc["id"], "fan");
    assert_eq!(r.app.tab, Tab::Ink);
    assert_eq!(r.app.tick, 76);
    r.click("画笔");
    let before = r.app.snapshot.clone();
    let yaw = r.app.camera.yaw;
    let p = r.app.editor.rect.unwrap().left_top() + vec2(24., 24.);
    let q = p + vec2(38., 0.);
    r.draw(vec![Event::PointerMoved(p), down(p, true)]);
    r.draw(vec![Event::PointerMoved(q)]);
    r.draw(vec![down(q, false)]);
    assert_ne!(yaw, r.app.camera.yaw);
    assert!(before == r.app.snapshot);
    Ok(())
}
#[test]
fn ink_reopens_and_inspects_without_writing_changes() -> Result<()> {
    let ctx = Context::default();
    let app = Studio::start(&ctx)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    for (source, namespace) in [(GLOW, "fxglow"), (GLINT, "fxglint"), (POLLEN, "fxpollen")] {
        r.app.load(source)?;
        let bytes = r.app.snapshot.clone();
        assert_eq!(r.app.tab, Tab::Ink);
        assert_eq!(r.app.namespace, namespace);
        for name in ["图层", "动画", "形状", "绘色", "色层", "调色", "流光"] {
            // Animation in the top ribbon opens the existing general timeline.
            if name == "动画" {
                r.click("流光页");
            } else {
                r.click(name);
            }
            r.draw(vec![]);
            assert!(r.app.snapshot == bytes, "{namespace} {name}");
        }
    }
    Ok(())
}

#[test]
fn gui_only_from_blank_fan() -> Result<()> {
    let mut recipe = vec![
        "拼接",
        "添加扇面",
        "描扇骨",
        "展扇",
        "收扇",
        "化散",
        "跨面绘制",
        "金箔",
        "长线",
        "扇缘",
        "流光",
        "沿线",
        "往返",
        "跟光采样",
        "描线",
        "碧玉",
        "中线",
        "扇纹",
        "流光",
        "沿线",
        "往返",
        "描线",
        "月白",
        "短线",
        "左支",
        "流光",
        "沿线",
        "色层",
        "分叉",
        "描线",
        "月白",
        "短线",
        "右支",
        "流光",
        "沿线",
        "色层",
        "分叉",
        "检查",
        "检查连续性",
        "回到组合",
    ];
    let mut flying = recipe.clone();
    flying.insert(6, "挥扇");
    flying.pop();
    flying.extend(["上一条", "上一条", "上一条", "用作发射源"]);
    let mut sparse = flying.clone();
    flying.extend(["飞散", "预留轨迹", "返回组合"]);
    sparse.extend([
        "疏落",
        "返回组合",
        "轮廓减量",
        "编辑发射源",
        "预留轨迹",
        "返回组合",
    ]);
    exercise("gilt", "折扇 · 飞金", &flying)?;
    exercise("fleck", "折扇 · 疏金", &sparse)?;
    if std::env::var_os("MCFX_NEW_ONLY").is_some() && std::env::var_os("MCFX_GUI_CAPTURE").is_some()
    {
        return Ok(());
    }
    exercise("fan", "折扇 · 游金", &recipe)?;
    recipe.push("轮廓减量");
    exercise("silk", "折扇 · 素金", &recipe)
}

#[test]
fn painted_split_promotes_one_route_and_undo_restores_the_whole_sheet() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    for label in ["空白造型", "方片", "绘色", "渐变", "深海"] {
        r.click(label);
    }
    r.trace("蓝底", &[[0.15, 0.32], [0.85, 0.64]]);
    r.click("描线");
    r.click("晨金");
    r.trace("金线", &[[0.18, 0.5], [0.82, 0.5]]);
    for label in ["流光", "沿线", "回到组合", "副本与共边"] {
        r.click(label);
    }
    let before = r.app.snapshot.clone();
    let peak = r.app.effect.counts.peak;
    r.click("左右细分");
    assert_eq!(
        r.app.doc["emitters"].as_array().unwrap().len(),
        2,
        "{}",
        r.app.message
    );
    assert_eq!(r.app.routes()[0].parts.len(), 2);
    assert_eq!(r.app.effect.counts.peak, peak);
    let split = r.app.snapshot.clone();
    r.app.history(true);
    assert!(before == r.app.snapshot);
    r.app.history(false);
    assert!(split == r.app.snapshot);
    for label in ["拼接", "跨面绘制", "色层", "反转笔顺"] {
        r.click(label);
    }
    assert_eq!(
        r.app.routes()[0].parts[0].surface,
        r.app.doc["emitters"][1]["id"]
    );
    r.app.history(true);
    assert!(split == r.app.snapshot);
    r.click("检查");
    r.click("检查连续性");
    assert!(split == r.app.snapshot);
    Ok(())
}

#[test]
fn branches_reopen_and_inspect_without_writing_baked_time_offsets() -> Result<()> {
    let ctx = Context::default();
    let app = Studio::start(&ctx)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    r.app.load(FAN)?;
    let fan = r.app.snapshot.clone();
    for label in ["下一条", "下一条", "色层", "流光", "检查", "检查连续性"] {
        r.click(label);
    }
    assert!(fan == r.app.snapshot);
    r.click("色层");
    r.click("接力");
    assert_eq!(r.app.doc["routes"][2]["branch"]["mode"], "relay");
    r.click("汇聚");
    assert_eq!(r.app.doc["routes"][2]["branch"]["mode"], "gather");
    r.app.history(true);
    r.app.history(true);
    assert!(fan == r.app.snapshot);
    r.click("删除纹路");
    assert_eq!(r.app.routes().len(), 3);
    r.app.history(true);
    assert!(fan == r.app.snapshot);
    Ok(())
}

#[test]
fn drag_edges_then_mask_two_adjacent_patches_in_one_undo_step() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    for label in ["空白造型", "拼接", "添加扇面", "边缘吸附"] {
        r.click(label);
    }
    r.draw(vec![]);
    let rect = r.app.editor.rect.unwrap();
    let tip = |id: &str| {
        let s = r.app.effect.surface(id).unwrap();
        let map = r.app.effect.layer_map(id, r.app.tick).unwrap();
        let center = mcfx::effect::morph::patch(&s.controls(r.app.tick), [0.5, 1.]);
        r.app
            .camera
            .project(rect, map.point(center).map(|v| v as f32))
            .0
    };
    let (from, to) = (tip("surface_8"), tip("surface_5"));
    let original = r.app.snapshot.clone();
    r.draw(vec![Event::PointerMoved(from), down(from, true)]);
    r.draw(vec![Event::PointerMoved(to)]);
    r.draw(vec![down(to, false)]);
    assert_eq!(
        r.app.doc["emitters"][7]["seam"]["master"], "surface_5",
        "{}",
        r.app.message
    );
    r.app.history(true);
    assert!(original == r.app.snapshot);
    r.click("跨面绘制");
    r.click("短线");
    let line = [[2.2, 0.7], [2.6, 0.8], [3.2, 0.8], [3.8, 0.7]];
    r.fold_stroke("双面描线", &line);
    let stroke = r.app.snapshot.clone();
    r.click("遮挡");
    r.fold_stroke("双面遮挡", &line);
    let masked = r.app.routes();
    assert_eq!(masked[0].parts.len(), 2);
    assert!(masked[0].parts.iter().all(|p| p.masks.len() == 1));
    r.app.history(true);
    assert!(stroke == r.app.snapshot);
    r.app.history(true);
    assert!(original == r.app.snapshot);
    Ok(())
}

#[test]
fn release_inspection_and_density_history() -> Result<()> {
    let ctx = Context::default();
    let app = Studio::start(&ctx)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    for data in [GILT, FLECK, SCALES] {
        r.app.load(data)?;
        let before = r.app.snapshot.clone();
        r.app.open_source(0);
        for t in [0, 65, 105, 182, 105] {
            r.app.seek(t);
            r.draw(vec![]);
        }
        r.click("预留轨迹");
        assert!(before == r.app.snapshot);
    }
    let before = r.app.snapshot.clone();
    r.click("发射密度笔");
    r.trace("减弱密度", &[[0.32, 0.54], [0.45, 0.54], [0.55, 0.61]]);
    let drawn = r.app.snapshot.clone();
    assert_eq!(
        r.app.doc["emitters"][0]["emission"]["surface"]["density"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    r.app.history(true);
    assert!(r.app.snapshot == before);
    r.app.history(false);
    assert!(r.app.snapshot == drawn);
    r.click("清空密度");
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn stream_tools_reopen_cleanly_and_copy_or_delete_without_touching_the_parent() -> Result<()> {
    let ctx = Context::default();
    let app = Studio::start(&ctx)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    for (bytes, ns) in [
        (FIREFLY, "fxfirefly"),
        (EMBER, "fxember"),
        (STARS, "fxstars"),
    ] {
        r.app.load(bytes)?;
        let initial = r.app.snapshot.clone();
        assert_eq!(r.app.tab, Tab::Emit);
        assert_eq!(r.app.namespace, ns);
        for label in ["行为", "笔刷", "预算"] {
            r.click(label);
            r.app.jump(86);
            r.draw(vec![]);
            assert!(r.app.snapshot == initial, "{label} 意外编辑了工程");
        }
        r.click("复制");
        let copy = r.app.snapshot.clone();
        assert!(initial != copy);
        let row = &r.app.doc["emitters"][r.app.selected];
        assert_eq!(row["source"]["settings"]["parent"], "surface_1");
        assert_eq!(row["emission"]["draw_source"], false);
        r.click("删除");
        assert!(r.app.snapshot == initial);
        r.app.history(true);
        assert!(r.app.snapshot == copy);
        r.app.history(true);
        assert!(r.app.snapshot == initial);
        r.app.history(false);
        assert!(r.app.snapshot == copy);
    }
    Ok(())
}

#[test]
fn stream_brush_scopes_marks_to_connected_patches_and_cancels_as_one_transaction() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(GILT)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    r.app.jump(105);
    r.click("复制");
    r.click("笔刷");
    r.click("减量");
    let initial = r.app.snapshot.clone();
    r.fold_stroke(
        "扇缘跨面减量",
        &[[2.45, 0.96], [2.9, 0.96], [3.2, 0.96], [3.65, 0.96]],
    );
    let marks = r.app.doc["emitters"][r.app.selected]["emission"]["surface"]["marks"]
        .as_array()
        .unwrap();
    assert!(marks.len() >= 2 && marks.first().unwrap()["patch"] != marks.last().unwrap()["patch"]);
    let painted = r.app.snapshot.clone();
    r.app.history(true);
    assert!(initial == r.app.snapshot);
    r.app.history(false);
    assert!(painted == r.app.snapshot);
    r.click("方向");
    let id = r.app.doc["emitters"][2]["id"].as_str().unwrap();
    let net = r.app.effect.surface(id).unwrap().controls(105);
    let world = r
        .app
        .effect
        .layer_map(id, 105)
        .unwrap()
        .point(mcfx::effect::morph::patch(&net, [0.5, 0.72]));
    let p = r
        .app
        .camera
        .project(r.app.editor.rect.unwrap(), world.map(|v| v as f32))
        .0;
    r.draw(vec![Event::PointerMoved(p), down(p, true)]);
    assert!(r.app.mark_dragging());
    let q = p + vec2(12., 4.);
    r.draw(vec![Event::PointerMoved(q)]);
    r.draw(vec![Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }]);
    r.draw(vec![down(q, false)]);
    assert!(!r.app.mark_dragging() && r.app.snapshot == painted);
    Ok(())
}

fn motion41_session(src: &[u8]) -> Result<Session> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.load(src)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    for _ in 0..3 {
        r.draw(vec![]);
    }
    Ok(r)
}
fn motion41_drag(r: &mut Session, from: Pos2, to: Pos2, cancel: bool) {
    r.draw(vec![Event::PointerMoved(from)]);
    r.draw(vec![down(from, true)]);
    r.draw(vec![Event::PointerMoved(to)]);
    if cancel {
        r.draw(vec![Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }]);
    }
    r.draw(vec![down(to, false)]);
    r.draw(vec![]);
}
#[test]
fn motion41_reopen_percent_and_inspect_all_modes_never_modify_source() -> Result<()> {
    for src in [RIVER, REED, DRIFT, HOMEWARD] {
        let mut r = motion41_session(src)?;
        let before: Value = serde_json::from_slice(src)?;
        assert!(r.app.motion_open());
        assert!(r.app.doc == before);
        for label in ["调试", "资产", "编排"] {
            r.click(label);
        }
        let n = before["emitters"][r.app.selected]["emission"]["behaviors"]
            .as_array()
            .unwrap()
            .len();
        for k in 0..n {
            r.app.channels.behavior = k;
            r.draw(vec![]);
            r.draw(vec![]);
        }
        assert!(
            before == r.app.doc,
            "inspecting the selected behavior modified it"
        );
        assert!(!r.app.dirty());
    }
    Ok(())
}
#[test]
fn motion41_curve_and_range_have_single_undo_and_cancel() -> Result<()> {
    let mut r = motion41_session(RIVER)?;
    let before = r.app.snapshot.clone();
    let get = |r: &Session, i: usize| {
        r.ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new(("age_bar", i))).unwrap())
    };
    let bar = get(&r, 3);
    let p = bar.left_center() + vec2(2., 0.);
    let n = r.app.undo.len();
    motion41_drag(&mut r, p, p + vec2(31., 0.), false);
    assert!(
        r.app.doc["emitters"][0]["emission"]["behaviors"][3]["start"]
            .as_u64()
            .unwrap()
            > 15
    );
    assert_eq!(r.app.undo.len(), n + 1);
    r.app.history(true);
    r.draw(vec![]);
    assert!(before == r.app.snapshot);
    let p = get(&r, 1).center();
    motion41_drag(&mut r, p, p - vec2(21., 0.), true);
    assert!(before == r.app.snapshot);
    r.app.channels.behavior = 3;
    r.draw(vec![]);
    let graph = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new("weight_graph")).unwrap());
    let p = graph.left_bottom() - vec2(0., 0.23 * graph.height());
    motion41_drag(&mut r, p, p + vec2(4., -23.), false);
    assert!(before != r.app.snapshot);
    let k = &r.app.doc["emitters"][0]["emission"]["behaviors"][3]["curve"]["keyframes"][0];
    assert!(k["value"].as_f64().unwrap() > 0.3);
    assert_eq!(r.app.undo.len(), n + 1);
    r.app.history(true);
    assert!(before == r.app.snapshot);
    let p = graph.center();
    for _ in 0..2 {
        r.draw(vec![Event::PointerMoved(p), down(p, true)]);
        r.draw(vec![down(p, false)]);
    }
    assert_eq!(
        r.app.doc["emitters"][0]["emission"]["behaviors"][3]["curve"]["keyframes"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    Ok(())
}
#[test]
fn motion41_guide_grips_picking_and_cohort_isolation() -> Result<()> {
    let mut r = motion41_session(REED)?;
    let before = r.app.snapshot.clone();
    let viewport = r.app.editor.rect.unwrap();
    let target = r.app.camera.project(viewport, [1.32, 5.12, 0.]).0;
    motion41_drag(&mut r, target, target + vec2(18., 20.), true);
    assert!(r.app.snapshot == before);
    motion41_drag(&mut r, target, target + vec2(18., 20.), false);
    assert!(r.app.snapshot != before);
    assert_ne!(
        r.app.doc["emitters"][0]["emission"]["behaviors"][3]["target"],
        json!([1.32, 5.12, 0.])
    );
    r.app.history(true);
    r.draw(vec![]);
    assert!(r.app.snapshot == before);
    let q = r.app.effect.particle_trace("disc_1", 69, 0).unwrap().path[11];
    let pt = r.app.camera.project(viewport, q.map(|v| v as f32)).0;
    assert!(r.app.motion_pick(pt, viewport));
    let tr = r.app.motion_trace().unwrap();
    assert_eq!(tr.released, 69);
    r.click("重播这批");
    assert_eq!(r.app.isolated_batch(), Some(("disc_1", 69)));
    r.app.advance(100, 184, false);
    assert!(!r.app.running);
    assert_eq!(r.app.tick, 140);
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn motion41_assets_create_reference_restore_unlink_and_copy_through_the_panel() -> Result<()> {
    let dir = test_directory("motion-library")?;
    fs::create_dir_all(dir.join("src/demo"))?;
    fs::write(
        dir.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        dir.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut r = motion41_session(REED)?;
    r.app.connect(&dir)?;
    r.app.workspace.visible = false;
    r.click("资产");
    r.type_text("行为 ID", "warm");
    r.type_text("行为名称", "暖金");
    r.click("新建并关联");
    let path = dir.join("content/mcfx-behaviors/warm.behavior.json");
    let asset = fs::read(&path)?;
    assert_eq!(
        r.app.doc["emitters"][0]["emission"]["behavior_link"]["id"],
        "warm"
    );
    r.click("解除关联");
    assert!(r.app.doc["emitters"][0]["emission"]["behavior_link"].is_null());
    r.click("warm");
    r.click("关联");
    assert_eq!(
        r.app.doc["emitters"][0]["emission"]["behavior_link"]["id"],
        "warm"
    );
    r.click("编排");
    r.click("归心弧");
    r.click("资产");
    assert_eq!(
        r.app.doc["emitters"][0]["emission"]["behaviors"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    r.click("还原参数");
    r.click("独立副本");
    let p = &r.app.doc["emitters"][0]["emission"];
    assert!(p["behavior_link"].is_null());
    assert_eq!(p["behaviors"].as_array().unwrap().len(), 4);
    assert_eq!(fs::read(path)?, asset);
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn tempo42_inspect_and_retime_without_touching_strength() -> Result<()> {
    for src in [TEMPO, EVEN, LINE, CHIME] {
        let mut r = motion41_session(src)?;
        let before = r.app.snapshot.clone();
        assert!(r.app.tempo_probe().is_some());
        for label in ["速度", "束宽", "强度", "进度", "分析全部路径"] {
            r.click(label);
        }
        assert!(r.app.snapshot == before && !r.app.dirty());
        assert!(serde_json::from_slice::<Value>(src)? == r.app.doc);
    }
    let mut r = motion41_session(TEMPO)?;
    let old = r.app.snapshot.clone();
    let graph = |r: &Session| {
        r.ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new("tempo_graph")).unwrap())
    };
    let g = graph(&r);
    let a = g.left_bottom() + vec2(g.width() * 0.52, -g.height() * 0.52);
    let p = a + vec2(12., 17.);
    motion41_drag(&mut r, a, p, true);
    assert!(old == r.app.snapshot);
    let n = r.app.undo.len();
    motion41_drag(&mut r, a, p, false);
    assert_eq!(r.app.undo.len(), n + 1);
    let before: Value = serde_json::from_slice(&old)?;
    let b = &r.app.doc["emitters"][0]["emission"]["behaviors"][3];
    assert_eq!(
        b["curve"],
        before["emitters"][0]["emission"]["behaviors"][3]["curve"]
    );
    assert!(
        b["tempo"]["progress"]["keyframes"][2]["value"]
            .as_f64()
            .unwrap()
            < 0.5
    );
    r.app.history(true);
    r.draw(vec![]);
    assert!(r.app.snapshot == old);
    r.click("速度");
    r.draw(vec![]);
    let g = graph(&r);
    motion41_drag(&mut r, g.center(), g.center() + vec2(0., 20.), false);
    assert!(old != r.app.snapshot);
    assert_eq!(r.app.tempo_probe().unwrap().due, 100);
    r.app.history(true);
    r.draw(vec![]);
    assert!(r.app.snapshot == old);
    r.click("束宽");
    r.draw(vec![]);
    let g = graph(&r);
    let point = g.left_bottom() + vec2(0., -g.height() / 4.);
    motion41_drag(&mut r, point, point - vec2(0., 20.), false);
    let b = &r.app.doc["emitters"][0]["emission"]["behaviors"][3];
    assert!(
        b["tempo"]["spread"]["keyframes"][0]["value"]
            .as_f64()
            .unwrap()
            > 1.
    );
    Ok(())
}

#[test]
fn tempo42_directly_drag_and_insert_a_beat_then_undo() -> Result<()> {
    let mut r = motion41_session(EVEN)?;
    let original = r.app.snapshot.clone();
    let path = r.app.tempo_probe().unwrap().route;
    let screen = r.app.editor.rect.unwrap();
    let at = |i: usize| r.app.camera.project(screen, path[i].map(|x| x as f32)).0;
    let (a, b, c) = (at(50), at(58), at(35));
    let n = r.app.undo.len();
    motion41_drag(&mut r, a, b, true);
    assert!(original == r.app.snapshot);
    motion41_drag(&mut r, a, b, false);
    assert_eq!(r.app.undo.len(), n + 1);
    let m =
        &r.app.doc["emitters"][0]["emission"]["behaviors"][3]["tempo"]["progress"]["keyframes"][1];
    assert_eq!(m["tick"], 50);
    assert!((m["value"].as_f64().unwrap() - 0.58).abs() < 0.005);
    r.app.history(true);
    r.draw(vec![]);
    assert!(r.app.snapshot == original);
    for _ in 0..2 {
        r.draw(vec![Event::PointerMoved(c), down(c, true)]);
        r.draw(vec![down(c, false)]);
    }
    let m =
        &r.app.doc["emitters"][0]["emission"]["behaviors"][3]["tempo"]["progress"]["keyframes"][1];
    assert_eq!(m["tick"], 35);
    r.app.history(true);
    r.draw(vec![]);
    assert!(r.app.snapshot == original);
    Ok(())
}

#[test]
fn tempo42_group_relay_preserves_geometry_and_is_a_single_edit() -> Result<()> {
    let mut r = motion41_session(EVEN)?;
    let baseline = r.app.snapshot.clone();
    let n = r.app.undo.len();
    r.click("多路径同步");
    for _ in 0..6 {
        r.draw(vec![]);
    }
    r.click("接力");
    r.click("应用同步");
    assert_eq!(r.app.undo.len(), n + 1);
    for i in 0..=1 {
        let guide = &r.app.doc["emitters"][i]["emission"]["behaviors"][3];
        assert_eq!(guide["tempo"]["arrival"], 80 + 10 * i);
    }
    let edit = r.app.snapshot.clone();
    r.app.history(true);
    r.draw(vec![]);
    assert!(r.app.snapshot == baseline);
    r.app.history(false);
    r.draw(vec![]);
    assert!(r.app.snapshot == edit);
    r.click("停驻");
    let guide = &r.app.doc["emitters"][0]["emission"]["behaviors"][3];
    assert_eq!(guide["tempo"]["progress"]["keyframes"][1]["value"], 0.5);
    assert_eq!(guide["tempo"]["arrival"], 80);
    Ok(())
}

#[test]
fn tempo42_welcome_opens_the_confluence_on_the_first_shared_beat() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    r.open_older_example("灯河 · 合星");
    r.draw(vec![]);
    assert_eq!(r.app.doc["id"], "tempo");
    assert!(r.app.tempo_open());
    assert_eq!(r.app.tick, 80);
    assert!(!r.app.dirty());
    Ok(())
}

#[test]
fn formation43_handles_chart_and_inspection() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    r.open_older_example("灯河 · 星冕");
    r.draw(vec![]);
    assert_eq!(r.app.doc["id"], "crown");
    assert!(r.app.formation_open());
    assert_eq!(r.app.tick, 84);
    let original = r.app.snapshot.clone();
    let chart = r
        .ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("formation-beats")))
        .unwrap();
    let p = egui::pos2(chart.left() + chart.width() * 100. / 183., chart.center().y);
    r.draw(vec![Event::PointerMoved(p), down(p, true)]);
    r.draw(vec![down(p, false)]);
    r.draw(vec![]);
    assert_eq!(r.app.tick, 100);
    r.click("定位峰速");
    r.draw(vec![]);
    assert!(r.app.channels.pinned.is_some());
    assert!(original == r.app.snapshot && !r.app.dirty());
    r.app.jump(84);
    r.draw(vec![]);
    for (i, key, delta) in [
        (1, "radius", vec2(21., -5.)),
        (2, "tilt", vec2(0., -21.)),
        (3, "expand", vec2(-22., 0.)),
        (0, "target", vec2(-16., -14.)),
    ] {
        let points = r
            .ctx
            .data(|d| d.get_temp::<Vec<Pos2>>(egui::Id::new("formation43-grips")))
            .unwrap();
        assert_eq!(points.len(), 4);
        let from = points[i];
        let n = r.app.undo.len();
        motion41_drag(&mut r, from, from + delta, true);
        assert!(r.app.snapshot == original);
        assert_eq!(r.app.undo.len(), n);
        let get = |doc: &Value| {
            let b = &doc["emitters"][0]["emission"]["behaviors"][3];
            if i == 0 {
                b[key].clone()
            } else {
                b["formation"][key].clone()
            }
        };
        let before = get(&r.app.doc);
        motion41_drag(&mut r, from, from + delta, false);
        assert_ne!(before, get(&r.app.doc), "{key}");
        assert_eq!(r.app.undo.len(), n + 1);
        r.app.history(true);
        r.draw(vec![]);
        assert!(original == r.app.snapshot);
    }
    Ok(())
}

#[test]
fn formation43_two_streams_one_undo_and_spacing_assist() -> Result<()> {
    let mut r = motion41_session(TEMPO)?;
    let baseline = r.app.snapshot.clone();
    let n = r.app.undo.len();
    r.click("编队");
    r.click("编队练习");
    r.click("交错双环");
    let applied = r.app.snapshot.clone();
    assert_ne!(baseline, applied);
    assert_eq!(r.app.undo.len(), n + 1);
    for i in 0..=1 {
        assert!(r.app.doc["emitters"][i]["emission"]["behaviors"][3]["formation"].is_object());
    }
    r.app.history(true);
    r.draw(vec![]);
    assert!(r.app.snapshot == baseline);
    r.app.history(false);
    r.draw(vec![]);
    assert!(r.app.snapshot == applied);
    let mut d: Value = serde_json::from_slice(LUNE)?;
    d["emitters"][0]["emission"]["behaviors"][3]["formation"]["radius"] = json!(0.2);
    let mut r = motion41_session(&serde_json::to_vec(&d)?)?;
    let before = r.app.snapshot.clone();
    r.click("按间距放大");
    let radius = r.app.doc["emitters"][0]["emission"]["behaviors"][3]["formation"]["radius"]
        .as_f64()
        .unwrap();
    assert!((1.65..1.67).contains(&radius));
    r.app.history(true);
    r.draw(vec![]);
    assert!(r.app.snapshot == before);
    Ok(())
}

#[test]
fn formation43_reopen_custom_work_and_pick_small_controls() -> Result<()> {
    let mut d: Value = serde_json::from_slice(CROWN)?;
    d["id"] = json!("my_formation");
    let f = &mut d["emitters"][0]["emission"]["behaviors"][3]["formation"];
    f["delay"] = json!(3);
    f["expand"] = json!(9);
    f["radius"] = json!(0.01);
    let r = motion41_session(&serde_json::to_vec(&d)?)?;
    assert!(r.app.formation_open());
    assert_eq!(r.app.tick, 92);
    assert!(!r.app.dirty() && r.app.doc == d);
    let points = r
        .ctx
        .data(|d| d.get_temp::<Vec<Pos2>>(egui::Id::new("formation43-grips")))
        .unwrap();
    for i in 1..points.len() {
        for q in &points[..i] {
            assert!(points[i].distance(*q) > 30.);
        }
    }
    Ok(())
}

#[test]
fn sequence44_handles_keys_and_snapshot() -> Result<()> {
    for (src, tick, index) in [(ASTER, 90, 0), (BOW, 105, 3), (PEARL, 183, 1)] {
        let r = motion41_session(src)?;
        assert!(r.app.formation_open());
        assert_eq!((r.app.tick, r.app.sequence_index()), (tick, Some(index)));
        assert!(!r.app.dirty());
    }
    let mut r = motion41_session(ASTER)?;
    let original = r.app.snapshot.clone();
    let b = |d: &Value| d["emitters"][0]["emission"]["behaviors"][3].clone();
    let init = b(&r.app.doc);
    let points = |r: &Session, id: &str| {
        r.ctx
            .data(|d| d.get_temp::<Vec<Pos2>>(egui::Id::new(id)))
            .unwrap()
    };
    for (kind, i, key, delta) in [
        ("formation43-grips", 1, "radius", vec2(22., -9.)),
        ("formation43-grips", 2, "tilt", vec2(0., -23.)),
        ("formation43-grips", 0, "offset", vec2(-19., -16.)),
        ("formation43-grips", 3, "at", vec2(-8., 0.)),
        ("sequence44-points", 0, "at", vec2(-37., 0.)),
    ] {
        let from = points(&r, kind)[i];
        let n = r.app.undo.len();
        motion41_drag(&mut r, from, from + delta, true);
        assert!(original == r.app.snapshot, "cancel {key}");
        assert_eq!(r.app.undo.len(), n);
        motion41_drag(&mut r, from, from + delta, false);
        let now = b(&r.app.doc);
        assert_eq!(now["target"], init["target"]);
        assert_eq!(now["formation"]["radius"], init["formation"]["radius"]);
        let keys = |f: &Value| f["formation"]["track"]["keys"].clone();
        let get = |f: &Value| {
            if matches!(key, "radius" | "tilt") {
                keys(f)[0]["pose"][key].clone()
            } else {
                keys(f)[0][key].clone()
            }
        };
        assert_ne!(get(&init), get(&now), "{kind} {key} {from:?}");
        assert_eq!(keys(&init)[1], keys(&now)[1]);
        assert_eq!(r.app.undo.len(), n + 1);
        r.app.history(true);
        r.app.jump(90);
        r.draw(vec![]);
        assert!(original == r.app.snapshot);
    }
    let p = points(&r, "sequence44-points")[1];
    r.draw(vec![Event::PointerMoved(p), down(p, true)]);
    r.draw(vec![down(p, false)]);
    r.draw(vec![]);
    assert_eq!((r.app.sequence_index(), r.app.tick), (Some(1), 92));
    assert!(original == r.app.snapshot);
    r.click("复制造型");
    r.draw(vec![]);
    assert_eq!(r.app.sequence_index(), Some(2));
    assert_eq!(b(&r.app.doc)["formation"]["track"]["keys"][2]["at"], 16);
    assert_eq!(r.app.tick, 96);
    r.click("删帧");
    r.draw(vec![]);
    assert!(original == r.app.snapshot);
    Ok(())
}
#[test]
fn sequence44_from_base_and_undo() -> Result<()> {
    let mut r = motion41_session(CROWN)?;
    let original = r.app.snapshot.clone();
    r.click("＋ 连续造型");
    r.draw(vec![]);
    assert_eq!(r.app.sequence_index(), Some(0));
    r.click("手动");
    r.draw(vec![]);
    r.click("配对");
    r.draw(vec![]);
    assert_eq!(
        r.app.doc["emitters"][0]["emission"]["behaviors"][3]["formation"]["track"]["keys"][0]["pins"],
        json!([[0, 0]])
    );
    for _ in 0..3 {
        r.app.history(true);
        r.draw(vec![]);
    }
    assert!(original == r.app.snapshot);
    Ok(())
}

#[test]
fn stay45_welcome_opens_a_live_handoff() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    r.open_older_example("灯河 · 长明");
    r.draw(vec![]);
    assert_eq!(r.app.doc["id"], "ever");
    assert_eq!(r.app.tick, 97);
    assert!(r.app.formation_open() && !r.app.dirty());
    Ok(())
}
#[test]
fn stay45_timeline_grip_and_weight_gestures() -> Result<()> {
    for (src, tick, index) in [(EVER, 97, 0), (SIX, 98, 0), (GLEAM, 180, 1)] {
        let r = motion41_session(src)?;
        assert_eq!((r.app.tick, r.app.sequence_index()), (tick, Some(index)));
        assert!(r.app.formation_open() && r.app.channels.formation.sequence.hold.open);
        assert!(!r.app.dirty());
    }
    let mut r = motion41_session(EVER)?;
    let old = r.app.snapshot.clone();
    let pos = |r: &Session, id: &str| {
        r.ctx
            .data(|d| d.get_temp::<Vec<Pos2>>(egui::Id::new(id)))
            .unwrap()
    };
    let hold = |r: &Session| {
        r.app.doc["emitters"][0]["emission"]["behaviors"][3]["formation"]["track"]["keys"][0]["stay"].clone()
    };
    for action in ["时间轴", "手柄", "框选", "笔刷"] {
        r.app.jump(97);
        r.draw(vec![]);
        let (from, delta) = match action {
            "时间轴" => (
                r.ctx
                    .data(|d| d.get_temp::<Pos2>(egui::Id::new("hold45-end")))
                    .unwrap(),
                vec2(-39., 0.),
            ),
            "手柄" => (pos(&r, "formation43-grips")[4], vec2(-12., 0.)),
            label => {
                r.click(label);
                r.draw(vec![]);
                let p = pos(&r, "hold45-slots")[3];
                (p - vec2(9., 9.), vec2(18., 18.))
            }
        };
        let n = r.app.undo.len();
        motion41_drag(&mut r, from, from + delta, true);
        assert!(old == r.app.snapshot, "cancel {action}");
        assert_eq!(r.app.undo.len(), n);
        motion41_drag(&mut r, from, from + delta, false);
        assert!(old != r.app.snapshot, "{action} {from:?} {}", r.app.message);
        assert_eq!(r.app.undo.len(), n + 1);
        let h = hold(&r);
        match action {
            "时间轴" | "手柄" => assert!(h["ticks"].as_u64().unwrap() < 9),
            _ => assert!(h["weights"].as_array().unwrap().iter().any(|w| w[1] == 100)),
        }
        r.app.history(true);
        r.draw(vec![]);
        assert!(old == r.app.snapshot);
    }
    Ok(())
}
#[test]
fn stay45_create_from_a_key_and_remove() -> Result<()> {
    let mut r = motion41_session(ASTER)?;
    let old = r.app.snapshot.clone();
    r.click("＋ 造型驻留");
    r.draw(vec![]);
    assert!(r.app.channels.formation.sequence.hold.open);
    let report = r.app.effect.stay_report("disc_1", 80, 0).unwrap();
    assert_eq!((report.start, report.end), (90, 91));
    r.click("轮廓");
    r.draw(vec![]);
    r.click("移除驻留");
    r.draw(vec![]);
    assert!(old == r.app.snapshot);
    Ok(())
}

#[test]
fn departure46_open_add_and_remove() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    r.open_older_example("灯河 · 星落");
    r.draw(vec![]);
    assert_eq!(
        (r.app.doc["id"].as_str(), r.app.tick),
        (Some("meteor"), 103)
    );
    for (src, tick, key) in [(METEOR, 103, 0), (VESPER, 106, 0), (ZEPHYR, 168, 1)] {
        let r = motion41_session(src)?;
        assert_eq!((r.app.tick, r.app.sequence_index()), (tick, Some(key)));
        assert!(r.app.channels.formation.sequence.hold.departure && !r.app.dirty());
    }
    let mut r = motion41_session(EVER)?;
    let old = r.app.snapshot.clone();
    r.click("离场");
    r.draw(vec![]);
    assert!(r.app.snapshot == old);
    r.click("＋ 离场接力");
    r.draw(vec![]);
    assert_eq!(
        r.app
            .effect
            .departure_report("disc_1", 80, 0)
            .unwrap()
            .silent,
        0
    );
    for tab in ["外观", "调配", "局部", "运动", "回旋", "移除离场"] {
        r.click(tab);
        r.draw(vec![]);
    }
    assert!(old == r.app.snapshot);
    Ok(())
}
#[test]
fn departure46_timeline_3d_and_local_gestures() -> Result<()> {
    let pos = |r: &Session, id: &str| {
        r.ctx
            .data(|d| d.get_temp::<Vec<Pos2>>(egui::Id::new(id)))
            .unwrap()
    };
    for action in [
        "离场时长",
        "沿途偏移",
        "弯曲",
        "拖动花尖",
        "框选离场",
        "延迟笔刷",
    ] {
        let mut r = motion41_session(if action == "离场时长" {
            VESPER
        } else {
            METEOR
        })?;
        let old = r.app.snapshot.clone();
        let (from, delta, field) = match action {
            "离场时长" => (
                r.ctx
                    .data(|d| d.get_temp::<Pos2>(egui::Id::new("exit46-end")))
                    .unwrap(),
                vec2(-36., 0.),
                "ticks",
            ),
            "沿途偏移" => (pos(&r, "formation43-grips")[0], vec2(-25., 13.), "drift"),
            "弯曲" => (pos(&r, "formation43-grips")[1], vec2(17., -18.), "bend"),
            _ => {
                r.click("局部");
                r.draw(vec![]);
                r.click(action);
                r.draw(vec![]);
                if action == "拖动花尖" {
                    (pos(&r, "formation43-grips")[0], vec2(18., -15.), "marks")
                } else {
                    (
                        pos(&r, "hold45-slots")[3] - vec2(9., 9.),
                        vec2(18., 18.),
                        "marks",
                    )
                }
            }
        };
        let x = |r: &Session| {
            r.app.doc["emitters"][0]["emission"]["behaviors"][3]["formation"]["track"]["keys"][0]["stay"]["exit"][field].clone()
        };
        let before = x(&r);
        let count = r.app.undo.len();
        motion41_drag(&mut r, from, from + delta, true);
        assert!(r.app.snapshot == old, "cancel {action}");
        assert_eq!(r.app.undo.len(), count);
        motion41_drag(&mut r, from, from + delta, false);
        assert_ne!(before, x(&r), "{action} {from:?} {}", r.app.message);
        assert_eq!(r.app.undo.len(), count + 1);
        let changed = r.app.snapshot.clone();
        r.app.history(true);
        r.draw(vec![]);
        assert!(old == r.app.snapshot);
        r.app.history(false);
        r.draw(vec![]);
        assert!(changed == r.app.snapshot);
    }
    Ok(())
}

#[test]
fn departure46_upgrade_from_previous_works_keeps_unrelated_art() -> Result<()> {
    for (old, new, lesson) in [
        (EVER, METEOR, "星落离场"),
        (SIX, VESPER, "余芒离场"),
        (GLEAM, ZEPHYR, "风种离场"),
    ] {
        let mut r = motion41_session(old)?;
        let before = r.app.snapshot.clone();
        r.click("编队练习");
        r.draw(vec![]);
        r.click(lesson);
        r.draw(vec![]);
        let mut wanted: Value = serde_json::from_slice(new)?;
        for k in ["id", "label"] {
            wanted[k] = r.app.doc[k].clone();
        }
        assert!(wanted == r.app.doc, "{lesson}");
        assert!(r.app.channels.formation.sequence.hold.departure);
        assert_eq!(
            r.app.tick,
            match lesson {
                "星落离场" => 103,
                "余芒离场" => 106,
                _ => 168,
            }
        );
        r.app.history(true);
        r.draw(vec![]);
        assert!(r.app.snapshot == before, "{lesson} undo");
    }
    Ok(())
}

#[test]
fn event47_switch_and_upgrade_works() -> Result<()> {
    for (old, new, lesson, tick) in [
        (METEOR, RAIN, "星雨事件", 109),
        (VESPER, TWINKLE, "点星事件", 111),
        (ZEPHYR, SCENT, "留香事件", 116),
    ] {
        let mut r = motion41_session(old)?;
        let baseline = r.app.snapshot.clone();
        r.click("编队练习");
        r.draw(vec![]);
        r.click(lesson);
        r.draw(vec![]);
        let mut wanted: Value = serde_json::from_slice(new)?;
        for k in ["id", "label"] {
            wanted[k] = r.app.doc[k].clone();
        }
        assert!(wanted == r.app.doc, "{lesson}");
        r.app.history(true);
        r.draw(vec![]);
        assert!(baseline == r.app.snapshot);
        let s = motion41_session(new)?;
        assert!(s.app.events_open() && !s.app.dirty());
        assert_eq!(s.app.tick, tick);
        assert!(s.app.active_batch().unwrap().1.count > 0);
    }
    Ok(())
}
#[test]
fn event47_edit_viewport_and_delay_undo() -> Result<()> {
    for (j, key) in [
        "speed", "spread", "gravity", "delay", "size", "center", "radius",
    ]
    .iter()
    .enumerate()
    {
        let mut doc: Value = serde_json::from_slice(if j == 4 { TWINKLE } else { RAIN })?;
        if j > 4 {
            doc["emitters"][0]["emission"]["events"]["rules"][0] =
                json!({"on":"enter","center":[0.,3.2,0.],"radius":1.45});
        }
        let mut r = motion41_session(&serde_json::to_vec(&doc)?)?;
        let old = r.app.snapshot.clone();
        let n = r.app.undo.len();
        let from = if j == 3 {
            r.ctx
                .data(|d| d.get_temp::<Pos2>(egui::Id::new("event47-bar")))
                .unwrap()
        } else {
            r.ctx
                .data(|d| d.get_temp::<Vec<Pos2>>(egui::Id::new("event47-grips")))
                .unwrap()[if j < 3 { j } else { j.saturating_sub(5) }]
        };
        let x =
            |r: &Session| r.app.doc["emitters"][0]["emission"]["events"]["rules"][0][*key].clone();
        let old_value = x(&r);
        let to = from + vec2(23., -16.);
        motion41_drag(&mut r, from, to, true);
        assert!(old == r.app.snapshot, "{key} cancel");
        assert_eq!(n, r.app.undo.len());
        motion41_drag(&mut r, from, to, false);
        assert_ne!(old_value, x(&r), "{key} {from:?} {}", r.app.message);
        assert_eq!(r.app.undo.len(), n + 1);
        let changed = r.app.snapshot.clone();
        r.app.history(true);
        r.draw(vec![]);
        assert!(r.app.snapshot == old);
        r.app.history(false);
        r.draw(vec![]);
        assert!(r.app.snapshot == changed);
    }
    Ok(())
}
#[test]
fn event47_rules_and_home() -> Result<()> {
    let ctx = Context::default();
    let mut app = Studio::start(&ctx)?;
    app.workflow(None)?;
    let mut r = Session {
        ctx,
        app,
        time: 0.,
        log: vec![],
    };
    r.open_older_example("灯河 · 游鳞");
    r.draw(vec![]);
    assert!(r.app.events_open() && !r.app.dirty() && r.app.doc["id"] == "shoal");
    let mut r = motion41_session(RAIN)?;
    r.draw(vec![]);
    assert!(r.app.events_open() && !r.app.dirty());
    let old = r.app.snapshot.clone();
    for label in [
        "发射器",
        "预算",
        "触发",
        "只用此位",
        "恢复全部位置",
        "＋ 接续子粒子",
    ] {
        r.click(label);
        r.draw(vec![]);
    }
    assert!(
        r.app
            .effect
            .particle_events("disc_1")
            .iter()
            .any(|b| b.depth == 2 && b.count > 0)
    );
    r.click("删除规则");
    r.draw(vec![]);
    assert!(old == r.app.snapshot);
    let mut s = motion41_session(METEOR)?;
    let old = s.app.snapshot.clone();
    s.click("事件");
    s.draw(vec![]);
    assert!(s.app.events_open() && old == s.app.snapshot);
    s.click("＋ 规则");
    s.draw(vec![]);
    assert!(s.app.doc["emitters"][0]["emission"]["events"]["rules"].is_array());
    s.click("删除规则");
    s.draw(vec![]);
    assert!(s.app.snapshot == old);
    Ok(())
}

#[test]
fn pattern48_grips_cancel_undo_redo() -> Result<()> {
    for (j, key) in ["offset", "scale", "rotation"].iter().enumerate() {
        let mut r = motion41_session(RIPPLE)?;
        let old = r.app.snapshot.clone();
        let n = r.app.undo.len();

        let from = r
            .ctx
            .data(|d| d.get_temp::<Vec<Pos2>>(egui::Id::new("event47-grips")))
            .unwrap()[j];
        let x = |r: &Session| {
            r.app.doc["emitters"][0]["emission"]["events"]["rules"][0]["pattern"][*key].clone()
        };
        let old_value = x(&r);
        let to = from + vec2(23., -16.);
        motion41_drag(&mut r, from, to, true);
        assert!(old == r.app.snapshot, "{key} cancel");
        assert_eq!(n, r.app.undo.len());
        motion41_drag(&mut r, from, to, false);
        assert_ne!(old_value, x(&r), "{key} {from:?} {}", r.app.message);
        assert_eq!(r.app.undo.len(), n + 1);
        let changed = r.app.snapshot.clone();
        r.app.history(true);
        r.draw(vec![]);
        assert!(r.app.snapshot == old);
        r.app.history(false);
        r.draw(vec![]);
        assert!(r.app.snapshot == changed);
    }
    Ok(())
}

fn anchor48(r: &Session) -> Pos2 {
    let b = r.app.active_batch().unwrap().1;
    r.app
        .camera
        .project(
            r.app.editor.rect.unwrap(),
            b.anchors[0].position.map(|x| x as f32),
        )
        .0
}

#[test]
fn pattern48_open_source_with_double_click_and_return() -> Result<()> {
    let mut r = motion41_session(RIPPLE)?;
    let old = r.app.snapshot.clone();
    let pos = anchor48(&r);
    let camera = r.app.camera;
    let tick = r.app.tick;
    r.draw(vec![Event::PointerMoved(pos)]);
    for _ in 0..2 {
        r.draw(vec![down(pos, true)]);
        r.draw(vec![down(pos, false)]);
    }
    assert!(r.app.parent.is_some(), "{}", r.app.message);
    assert_eq!(r.app.doc["id"], "tidelet");
    assert_eq!(r.app.tick, 2);
    r.app.doc["emitters"][0]["source"]["settings"]["count"]["const"] = json!(18);
    r.app.finish_edit();
    r.app.return_choice = Some(true);
    r.draw(vec![]);
    assert!(r.app.parent.is_none(), "{}", r.app.message);
    assert_eq!(r.app.tick, tick);
    assert_eq!(r.app.camera.target, camera.target);
    assert_eq!(r.app.effect.child_samples("disc_1", 109).len(), 18);
    r.app.history(true);
    r.draw(vec![]);
    assert!(old == r.app.snapshot);
    Ok(())
}

#[test]
fn pattern48_library_drag_to_trigger_and_focus() -> Result<()> {
    let mut r = motion41_session(RAIN)?;
    let old = r.app.snapshot.clone();
    r.click("子图案");
    r.draw(vec![]);
    r.draw(vec![]);
    let from = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "弦月轻弧"))))
        .unwrap()
        .center();
    let to = anchor48(&r);
    r.draw(vec![Event::PointerMoved(from)]);
    r.draw(vec![down(from, true)]);
    r.draw(vec![Event::PointerMoved(from + vec2(-20., 2.))]);
    r.draw(vec![Event::PointerMoved(to)]);
    r.draw(vec![down(to, false)]);
    r.draw(vec![]);
    assert_eq!(
        r.app.doc["emitters"][0]["emission"]["events"]["rules"][0]["pattern"]["source"]["id"],
        "moonlet",
        "{}",
        r.app.message
    );
    r.click("几何中心");
    assert_eq!(r.app.active_batch().unwrap().1.anchors.len(), 1);
    r.click("只看本实例");
    assert_eq!(r.app.channels.events.solo, 2);
    r.app.history(true);
    r.app.history(true);
    r.draw(vec![]);
    assert!(old == r.app.snapshot);
    Ok(())
}

#[test]
fn pattern48_stretch_preserves_range_then_undo() -> Result<()> {
    let mut r = motion41_session(RIPPLE)?;
    let old = r.app.snapshot.clone();
    let p = r
        .ctx
        .data(|d| d.get_temp::<Pos2>(egui::Id::new("pattern48-edge")))
        .unwrap();
    motion41_drag(&mut r, p, p + vec2(10., 0.), false);
    let rule = &r.app.doc["emitters"][0]["emission"]["events"]["rules"][0];
    assert!(rule["ticks"].as_u64().unwrap() > 5, "{}", r.app.message);
    assert_eq!(rule["pattern"]["to"], 4);
    assert_eq!(rule["delay"], 1);
    r.app.history(true);
    assert!(old == r.app.snapshot);
    Ok(())
}

#[test]
fn pattern48_project_write_updates_instances_and_protects_conflicts() -> Result<()> {
    use mcfx::project::Project;
    let dir = test_directory("pattern48-link")?;
    fs::create_dir_all(dir.join("src/demo"))?;
    fs::write(
        dir.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        dir.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut p = Project::open(&dir)?;
    let mut v: Value = serde_json::from_slice(RIPPLE)?;
    let c = &mut v["emitters"][0]["emission"]["events"]["rules"][0]["pattern"];
    c["linked"] = json!(true);
    p.save("tidelet", &source_bytes(&c["source"])?, None)?;
    p.save("starlet", &source_bytes(&v)?, None)?;
    let mut r = motion41_session(&p.read("starlet")?)?;
    r.app.workspace.project = Some(p);
    r.click("编辑源图案");
    assert_eq!(r.app.doc["id"], "tidelet");
    r.app.doc["emitters"][0]["source"]["settings"]["count"]["const"] = json!(16);
    r.app.finish_edit();
    r.app.return_choice = Some(true);
    r.draw(vec![]);
    assert!(r.app.parent.is_none(), "{}", r.app.message);
    let p = r.app.workspace.project.as_ref().unwrap();
    let from_disk = Effect::parse(&p.read("starlet")?)?;
    assert_eq!(from_disk.child_samples("disc_1", 109).len(), 16);
    assert_eq!(r.app.effect.child_samples("disc_1", 109).len(), 16);
    r.click("编辑源图案");
    r.app.doc["label"] = json!("本地变更");
    r.app.finish_edit();
    let mut other = r.app.doc.clone();
    other["label"] = json!("外部变更");
    let path = dir.join("content/mcfx/tidelet.mcfx.json");
    fs::write(&path, source_bytes(&other)?)?;
    r.app.return_choice = Some(true);
    r.draw(vec![]);
    assert!(r.app.parent.is_some());
    assert_eq!(fs::read(&path)?, source_bytes(&other)?);
    r.app.return_choice = Some(false);
    r.draw(vec![]);
    assert!(r.app.parent.is_none());
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn instances49_inspection_is_non_destructive_and_optional() -> Result<()> {
    for source in [SHOAL, KOI, NECTAR] {
        let mut r = motion41_session(source)?;
        let old: Value = serde_json::from_slice(source)?;
        assert!(r.app.doc == old);
        r.click("选中实例");
        r.click("整组");
        r.draw(vec![]);
        assert!(r.app.doc == old);
    }
    let mut r = motion41_session(RIPPLE)?;
    let before = r.app.snapshot.clone();
    r.click("实例");
    r.click("启用动态实例");
    r.draw(vec![]);
    let b = r.app.active_batch().unwrap().1;
    assert_eq!(b.instances.len(), 1);
    assert_eq!(b.instances[0].poses.len(), b.ticks as usize);
    r.click("沿朝向");
    r.draw(vec![]);
    assert_eq!(
        r.app.doc["emitters"][0]["emission"]["events"]["rules"][0]["pattern"]["motion"]["attach"],
        "heading"
    );
    r.app.history(true);
    r.app.history(true);
    assert_eq!(r.app.snapshot, before);
    Ok(())
}

#[test]
fn instances49_marquee_relative_drag_single_undo_and_source_clock() -> Result<()> {
    let mut r = motion41_session(SHOAL)?;
    let old = r.app.snapshot.clone();
    let rect = r.app.editor.rect.unwrap();
    let tick = r.app.tick;
    let b = r.app.active_batch().unwrap().1;
    let positions = b
        .instances
        .iter()
        .map(|u| {
            r.app
                .camera
                .project(rect, u.pose(tick).position.map(|x| x as f32))
                .0
        })
        .collect::<Vec<_>>();
    let bounds = Rect::from_points(&positions).expand(22.);
    let (from, to) = (bounds.left_top(), bounds.right_bottom());
    let alt = egui::Modifiers::ALT;
    r.modified(vec![Event::PointerMoved(from), down(from, true)], alt);
    r.modified(vec![Event::PointerMoved(to)], alt);
    r.modified(vec![down(to, false)], alt);
    r.draw(vec![]);
    assert_eq!(
        r.app.channels.events.selected.len(),
        3,
        "{rect:?} {bounds:?}"
    );
    let grips = r
        .ctx
        .data(|d| d.get_temp::<Vec<Pos2>>(egui::Id::new("event47-grips")))
        .unwrap();
    assert_eq!(grips.len(), 4);
    let p = grips[1];
    let q = p + vec2(26., -4.);
    motion41_drag(&mut r, p, q, true);
    assert!(r.app.snapshot == old);
    motion41_drag(&mut r, p, q, false);
    let edits =
        r.app.doc["emitters"][0]["emission"]["events"]["rules"][0]["pattern"]["motion"]["edits"]
            .as_array()
            .unwrap();
    assert_eq!(edits.len(), 3);
    assert!(
        edits
            .iter()
            .all(|v| v["phase"].as_f64().is_some_and(|x| x > 0.))
    );
    r.app.history(true);
    r.draw(vec![]);
    assert!(r.app.snapshot == old);
    let at = positions[2];
    let expected = r.app.active_batch().unwrap().1.instances[2]
        .pose(tick)
        .source_tick;
    r.draw(vec![Event::PointerMoved(at)]);
    for _ in 0..2 {
        r.draw(vec![down(at, true)]);
        r.draw(vec![down(at, false)]);
    }
    assert!(r.app.parent.is_some(), "{}", r.app.message);
    assert_eq!(r.app.doc["id"], "minnow");
    assert_eq!(r.app.tick, expected);
    r.app.return_choice = Some(false);
    r.draw(vec![]);
    assert!(r.app.snapshot == old);
    assert_eq!(r.app.tick, tick);
    Ok(())
}

#[test]
fn fin50_local_brush_preview_cancel_and_commit() -> Result<()> {
    let mut r = motion41_session(JIN)?;
    assert_eq!(r.app.channels.events.part, 5);
    let old = r.app.snapshot.clone();
    let recipe =
        |a: &Studio| a.doc["emitters"][0]["emission"]["events"]["rules"][0]["pattern"].clone();
    let old_pattern = recipe(&r.app);
    r.click("轮廓笔");
    r.draw(vec![]);
    let rect = r.app.editor.rect.unwrap();
    let mark = r
        .app
        .effect
        .child_samples("disc_1", r.app.tick)
        .iter()
        .find(|p| p.mark.is_some_and(|m| m.weight < 0.8) && !p.protected)
        .unwrap();
    let point = r
        .app
        .camera
        .project(rect, mark.position.map(|v| v as f32))
        .0;
    let layer = mark.mark.unwrap().layer;
    let n = r.app.undo.len();
    motion41_drag(&mut r, point, point, true);
    assert!(old == r.app.snapshot);
    assert_eq!(n, r.app.undo.len());
    motion41_drag(&mut r, point, point, false);
    assert_eq!(r.app.undo.len(), n + 1);
    let new = recipe(&r.app);
    assert_eq!(new["look"]["layers"][layer]["weight"], 1.);
    assert!(old_pattern["source"] == new["source"]);
    assert!(old_pattern["motion"] == new["motion"]);
    r.app.history(true);
    r.draw(vec![]);
    assert!(old == r.app.snapshot);
    Ok(())
}

#[test]
fn fin50_camera_follows_the_selected_instance_and_restores_the_editor() -> Result<()> {
    for src in [JIN, BAI, WAKE, JIN_P, BAI_P, WAKE_P] {
        let mut r = motion41_session(src)?;
        let old = r.app.snapshot.clone();
        let tick = r.app.tick;
        let zoom = r.app.camera.zoom;
        let u = &r.app.active_batch().unwrap().1.instances[0];
        let span = u.start..u.start + u.poses.len() as u32;
        r.app.start_render(&r.ctx);
        r.app.running = false;
        r.click("跟拍循环");
        let render = r.app.render.as_ref().unwrap();
        let (index, _) = r.app.active_batch().unwrap();
        let id = r.app.doc["emitters"][r.app.selected]["id"]
            .as_str()
            .unwrap();
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1024., 540.));
        for t in span.clone() {
            let camera = render.preview_camera(r.app.camera, t);
            for dot in r
                .app
                .effect
                .child_samples(id, t)
                .iter()
                .filter(|p| p.batch == index && p.origin == 0)
            {
                let pt = camera.project(area, dot.position.map(|v| v as f32)).0;
                assert!(area.contains(pt), "{id} tick {t} outside {pt:?}");
            }
        }
        r.app.seek(0);
        r.draw(vec![]);
        assert_eq!(r.app.tick, span.start);
        r.app.seek(183);
        r.draw(vec![]);
        assert_eq!(r.app.tick, span.end - 1);
        r.draw(vec![Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }]);
        assert!(r.app.render.is_none());
        assert_eq!(r.app.tick, tick);
        assert_eq!(r.app.camera.zoom, zoom);
        assert!(r.app.snapshot == old);
    }
    Ok(())
}

#[test]
fn fin50_applying_to_previous_art_rebuilds_the_blank_canvas_result() -> Result<()> {
    for (src, goal, lesson) in [
        (SHOAL, JIN, "锦游智能"),
        (KOI, BAI, "白描智能"),
        (NECTAR, WAKE, "蝶醒智能"),
        (SHOAL, JIN_P, "锦游外观"),
        (KOI, BAI_P, "白描外观"),
        (NECTAR, WAKE_P, "蝶醒外观"),
    ] {
        let mut r = motion41_session(src)?;
        let before = r.app.snapshot.clone();
        r.click("编队");
        r.click("编队练习");
        r.click(lesson);
        let mut expected: Value = serde_json::from_slice(goal)?;
        for k in ["label", "id"] {
            expected[k] = r.app.doc[k].clone();
        }
        assert!(
            r.app.doc == expected,
            "{lesson} 旧作与从空白画布重做的结果不同"
        );
        r.app.history(true);
        assert!(before == r.app.snapshot);
    }
    Ok(())
}

#[test]
fn rig51_viewport_draw_drag_brush_cancel_and_undo() -> Result<()> {
    let mut r = motion41_session(DRAGON)?;
    for name in ["单点起稿", "点线", "落点", "连线"] {
        r.click(name);
    }
    r.draw(vec![]);
    let idx = r.app.selected;
    let id = r.app.doc["emitters"][idx]["id"].as_str().unwrap();
    let map = r.app.effect.layer_map(id, r.app.tick).unwrap();
    let center = r
        .app
        .camera
        .project(
            r.app.editor.rect.unwrap(),
            map.point([0.; 3]).map(|x| x as f32),
        )
        .0;
    let to = center + vec2(92., 20.);
    let end = to + vec2(25., -62.);
    let settings = |app: &Studio| app.doc["emitters"][idx]["source"]["settings"].clone();
    for pos in [to, end] {
        r.draw(vec![Event::PointerMoved(pos)]);
        r.draw(vec![down(pos, true)]);
        r.draw(vec![down(pos, false)]);
    }
    assert_eq!(settings(&r.app)["points"].as_array().unwrap().len(), 3);
    assert_eq!(settings(&r.app)["edges"].as_array().unwrap().len(), 2);
    let before = r.app.snapshot.clone();
    let count = r.app.undo.len();
    motion41_drag(&mut r, to, to + vec2(-30., 50.), true);
    assert!(before == r.app.snapshot);
    motion41_drag(&mut r, to, to + vec2(-30., 50.), false);
    assert!(before != r.app.snapshot);
    assert_eq!(r.app.undo.len(), count + 1);
    r.app.history(true);
    assert!(before == r.app.snapshot);
    r.click("关节");
    r.click("接子骨");
    let before = r.app.snapshot.clone();
    let count = r.app.undo.len();
    r.click("刷绑定");
    motion41_drag(&mut r, center, to, false);
    let points = settings(&r.app)["points"].clone();
    assert_eq!(points[0]["joint"], 1);
    assert_eq!(points[1]["joint"], 1);
    assert_eq!(points[2]["joint"], 0);
    assert_eq!(r.app.undo.len(), count + 1);
    r.app.history(true);
    assert!(before == r.app.snapshot);
    Ok(())
}
#[test]
fn rig51_tabs_do_not_change_the_design_on_inspection() -> Result<()> {
    let mut r = motion41_session(DRAGON)?;
    let before = r.app.snapshot.clone();
    for n in ["点线", "关节", "动作", "多视角", "关节", "点线"] {
        r.click(n);
        r.draw(vec![]);
    }
    assert!(before == r.app.snapshot);
    Ok(())
}
#[test]
fn choreo52_direct_path_goal_cancel_and_undo() -> Result<()> {
    let mut r = motion41_session(COIL)?;
    let before = r.app.snapshot.clone();
    for (name, key) in [("路径", "path"), ("约束", "goals")] {
        r.click(name);
        r.draw(vec![]);
        let id = r.app.doc["emitters"][0]["id"].as_str().unwrap();
        let map = r.app.effect.layer_map(id, r.app.tick).unwrap();
        let coord =
            || r.app.doc["emitters"][0]["source"]["settings"]["performance"][key][0]["at"].clone();
        let center = r
            .app
            .camera
            .project(
                r.app.editor.rect.unwrap(),
                map.point(serde_json::from_value(coord())?)
                    .map(|v| v as f32),
            )
            .0;
        let count = r.app.undo.len();
        let end = center + vec2(24., -31.);
        motion41_drag(&mut r, center, end, true);
        assert!(before == r.app.snapshot);
        motion41_drag(&mut r, center, end, false);
        assert!(before != r.app.snapshot, "{name}");
        assert_eq!(count + 1, r.app.undo.len());
        r.app.history(true);
        assert!(before == r.app.snapshot);
        r.app.history(false);
        assert!(before != r.app.snapshot);
        r.app.history(true);
    }
    Ok(())
}
#[test]
fn choreo52_lane_move_trim_and_escape() -> Result<()> {
    let mut r = motion41_session(COIL)?;
    r.click("动作轨");
    r.draw(vec![]);
    let lane = r.app.rig.lane_rect();
    let before = r.app.snapshot.clone();
    let item =
        |a: &Studio| a.doc["emitters"][0]["source"]["settings"]["performance"]["clips"][1].clone();
    let prev = item(&r.app);
    for (tick, changer) in [(58., "both"), (33., "start"), (107., "end")] {
        let pos = egui::pos2(lane.left() + lane.width() * tick / 260., lane.top() + 35.);
        let dest = pos + vec2(15., 0.);
        let n = r.app.undo.len();
        motion41_drag(&mut r, pos, dest, true);
        assert!(before == r.app.snapshot);
        motion41_drag(&mut r, pos, dest, false);
        let now = item(&r.app);
        assert_eq!(prev["start"] != now["start"], changer != "end", "{changer}");
        assert_eq!(prev["end"] != now["end"], changer != "start", "{changer}");
        assert_eq!(r.app.undo.len(), n + 1);
        r.app.history(true);
        assert!(before == r.app.snapshot);
    }
    Ok(())
}
#[test]
fn pose53_gizmo_keys_and_escape() -> Result<()> {
    let mut r = motion41_session(CRANE)?;
    r.app.jump(58);
    r.click("姿态");
    r.draw(vec![]);
    let before = r.app.snapshot.clone();
    let layer = &r.app.doc["emitters"][0];
    let rig: mcfx::effect::skeleton::Skeleton =
        serde_json::from_value(layer["source"]["settings"].clone())?;
    let m = r
        .app
        .effect
        .layer_map(layer["id"].as_str().unwrap(), 58)
        .unwrap();
    let center = r
        .app
        .camera
        .project(
            r.app.editor.rect.unwrap(),
            m.point(rig.frame(58).pivots[0]).map(|x| x as f32),
        )
        .0;
    let start = center + vec2(52., 0.);
    let to = center + vec2(34., -37.);
    for cancel in [true, false] {
        motion41_drag(&mut r, start, to, cancel);
        assert_eq!(r.app.snapshot == before, cancel, "旋转环拖动");
    }
    r.app.history(true);
    assert!(before == r.app.snapshot);
    r.draw(vec![]);
    let panel = r.app.rig.pose_board();
    let p = panel.min + vec2(114. + (panel.width() - 124.) * 46. / 239., 31.);
    for cancel in [true, false] {
        motion41_drag(&mut r, p, p + vec2(25., 0.), cancel);
        assert_eq!(r.app.snapshot == before, cancel, "姿态轨拖动");
    }
    r.app.history(true);
    assert!(before == r.app.snapshot);
    r.click("记录全身");
    let tracks = &r.app.doc["emitters"][0]["source"]["settings"]["animation"]["take"]["tracks"];
    assert!(tracks.as_array().unwrap().iter().all(|tr| {
        tr.as_array()
            .unwrap()
            .iter()
            .any(|k| k["tick"] == r.app.tick)
    }));
    Ok(())
}
#[test]
fn pose53_inspection_preserves_new_and_old_rigs() -> Result<()> {
    for source in [CRANE, GLANCE, COIL] {
        let mut r = motion41_session(source)?;
        let before = r.app.snapshot.clone();
        for label in ["姿态", "动态 IK", "动作库", "运动分析", "姿态"] {
            r.click(label);
            r.draw(vec![]);
            assert!(r.app.snapshot == before, "仅查看 {label} 改变作品")
        }
    }
    Ok(())
}
#[test]
fn pose53_dynamic_target_direct_edit_and_bake() -> Result<()> {
    let mut r = motion41_session(GLANCE)?;
    r.app.jump(121);
    r.click("动态 IK");
    r.draw(vec![]);
    let before = r.app.snapshot.clone();
    let e = &r.app.doc["emitters"][0];
    let s: mcfx::effect::skeleton::Skeleton =
        serde_json::from_value(e["source"]["settings"].clone())?;
    let v = mcfx::effect::skeleton::animation::sample(
        &s.animation.as_ref().unwrap().take.targets[0].keys,
        121.,
        false,
    );
    let world = r
        .app
        .effect
        .layer_map(e["id"].as_str().unwrap(), 121)
        .unwrap()
        .point(v);
    let start = r
        .app
        .camera
        .project(r.app.editor.rect.unwrap(), world.map(|x| x as f32))
        .0;
    motion41_drag(&mut r, start, start + vec2(14., 21.), false);
    assert!(before != r.app.snapshot, "注视点未移动");
    r.app.history(true);
    r.click("烘焙为 FK");
    assert!(r.app.doc["emitters"][0]["source"]["settings"]["performance"].is_null());
    r.app.history(true);
    assert!(before == r.app.snapshot);
    Ok(())
}

#[test]
fn pose53_drag_motion_asset_transition_detach_and_undo() -> Result<()> {
    let dir = test_directory("pose53-library")?;
    let source: Value = serde_json::from_slice(CRANE)?;
    let rig: mcfx::effect::skeleton::Skeleton =
        serde_json::from_value(source["emitters"][0]["source"]["settings"].clone())?;
    let asset = mcfx::project::PoseAsset {
        format: "mcfx-motion-v1".into(),
        id: "takeoff".into(),
        label: "云汀 · 起飞".into(),
        motion: rig.motion(240)?,
    };
    asset.save(&dir, None)?;
    let mut r = motion41_session(EGRET)?;
    r.app.root = dir.clone();
    r.click("动作库");
    r.click("插入关联引用");
    r.draw(vec![]);
    let before = r.app.snapshot.clone();
    let panel = r.app.rig.pose_board();
    let from = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "插入动作 takeoff"))))
        .unwrap()
        .center();
    let to = panel.min + vec2(114. + (panel.width() - 124.) * 38. / 239., 35.);
    r.draw(vec![Event::PointerMoved(from)]);
    r.draw(vec![down(from, true)]);
    for p in [from.lerp(to, 0.15), from.lerp(to, 0.6), to, to] {
        r.draw(vec![Event::PointerMoved(p)]);
    }
    r.draw(vec![down(to, false)]);
    r.draw(vec![]);
    fn inserted(r: &Session) -> &Value {
        &r.app.doc["emitters"][0]["source"]["settings"]["animation"]["clips"][0]
    }
    assert_eq!(inserted(&r)["start"], 38, "{}", r.app.message);
    assert_eq!(inserted(&r)["source"], "takeoff");
    assert_eq!(r.app.tick, 38);
    r.click("自动过渡");
    assert!((1..=16).contains(&inserted(&r)["fade_in"].as_u64().unwrap()));
    assert_eq!(inserted(&r)["fade_out"], 0);
    r.click("解除关联");
    assert!(inserted(&r)["source"].is_null());
    r.app.history(true);
    assert_eq!(inserted(&r)["source"], "takeoff");
    r.app.history(true);
    r.app.history(true);
    assert!(r.app.snapshot == before);
    r.app.history(false);
    assert_eq!(inserted(&r)["start"], 38);
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn gui_only_from_blank_retarget54() -> Result<()> {
    for (id, title, shape, src, pass) in [
        ("luan", "云汀 · 青鸾", "青鸾骨架", "惊鸿起飞", "C 接触保护"),
        (
            "suling",
            "云汀 · 素翎",
            "素翎骨架",
            "惊鸿起飞",
            "C 接触保护",
        ),
        (
            "whelp_a",
            "云海 · 幼龙 · 基础",
            "幼龙骨架",
            "回眸动作",
            "A 基础映射",
        ),
        (
            "whelp_b",
            "云海 · 幼龙 · 比例",
            "幼龙骨架",
            "回眸动作",
            "B 比例适配",
        ),
        ("whelp", "云海 · 幼龙", "幼龙骨架", "回眸动作", "C 接触保护"),
    ] {
        exercise(id, title, &["骨架", "适配", shape, src, pass])?;
    }
    Ok(())
}

#[test]
fn retarget54_drag_paint_and_switch_passes() -> Result<()> {
    let mut r = motion41_session(LUAN)?;
    r.click("适配");
    let before = r.app.doc.clone();
    let (src, dst, _) = r.app.retarget_handles();
    assert_eq!((src.len(), dst.len()), (17, 21));
    motion41_drag(&mut r, src[3], dst[4], true);
    r.click("C 接触保护");
    assert_eq!(r.app.doc, before);
    motion41_drag(&mut r, src[3], dst[4], false);
    assert_eq!(r.app.doc, before);
    r.click("B 比例适配");
    let tracks = &r.app.doc["emitters"][0]["source"]["settings"]["animation"]["take"];
    assert!(tracks["targets"].as_array().unwrap().is_empty());
    assert_ne!(
        tracks["tracks"][4],
        before["emitters"][0]["source"]["settings"]["animation"]["take"]["tracks"][4]
    );
    r.click("自动匹配");
    r.click("C 接触保护");
    assert_eq!(r.app.doc, before);
    r.click("绘制权重");
    r.click("权重画笔");
    r.draw(vec![]);
    let (_, _, dots) = r.app.retarget_handles();
    let a = dots[2];
    let b = dots[3];
    motion41_drag(&mut r, a, b, true);
    assert_eq!(r.app.doc, before);
    motion41_drag(&mut r, a, b, false);
    assert_ne!(r.app.doc, before);
    r.app.history(true);
    assert_eq!(r.app.doc, before);
    Ok(())
}

#[test]
fn retarget54_project_motion_and_saved_map_are_editable_snapshots() -> Result<()> {
    use mcfx::{
        effect::skeleton::Skeleton,
        project::{MapAsset, PoseAsset, RigAsset},
    };
    let dir = test_directory("retarget54-library")?;
    let shape = |bytes: &[u8]| -> Result<Skeleton> {
        let mut doc: Value = serde_json::from_slice(bytes)?;
        Ok(serde_json::from_value(
            doc["emitters"][0]["source"]["settings"].take(),
        )?)
    };
    let crane = shape(CRANE)?;
    let mut take = crane.motion(240)?;
    take.reference = None;
    PoseAsset {
        format: "mcfx-motion-v1".into(),
        id: "legacy".into(),
        label: "旧起飞".into(),
        motion: take,
    }
    .save(&dir, None)?;
    RigAsset::capture("crane", "仙鹤", &crane).save_new(&dir)?;
    let mut r = motion41_session(LUAN)?;
    r.app.root = dir.clone();
    let src = r.app.doc.clone();
    r.click("适配");
    r.click("载入动作");
    r.click("B 比例适配");
    assert_ne!(src, r.app.doc);
    r.click("C 接触保护");
    assert_eq!(src, r.app.doc);
    r.click("骨架资产");
    r.type_text("骨架资产 ID", "new_skin");
    r.click("新存骨架与外观");
    r.click("新存映射");
    r.click("恢复映射");
    assert_eq!(RigAsset::open(&dir, "new_skin")?.rig.count(), 91);
    assert_eq!(
        MapAsset::open(&dir, "new_skin")?.mapping.coverage(),
        (21, 17, 2)
    );
    r.click("适配分析");
    r.click("逐刻检查");
    assert_eq!(src, r.app.doc);
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn gui_only_from_blank_plume55() -> Result<()> {
    for (id, title, shape, action, strokes) in [
        (
            "liuyu",
            "云汀 · 流羽",
            "青鸾骨架",
            "惊鸿起飞",
            &["双翼流金", "翼尖光迹", "振翅碎金", "尾翎余辉", "心口呼吸"][..],
        ),
        (
            "yihen",
            "云汀 · 一痕",
            "素翎骨架",
            "惊鸿起飞",
            &["翼尖光迹"],
        ),
        ("orb_a", "云海 · 衔光 · 原版", "幼龙骨架", "回眸动作", &[]),
        (
            "orb_b",
            "云海 · 衔光 · 固定",
            "幼龙骨架",
            "回眸动作",
            &["口衔光珠", "龙须微光", "脊背游光", "固定配额"],
        ),
        (
            "orb",
            "云海 · 衔光",
            "幼龙骨架",
            "回眸动作",
            &["口衔光珠", "龙须微光", "脊背游光"],
        ),
    ] {
        let mut steps = vec!["骨架", "适配", shape, action, "C 接触保护", "随动特效"];
        steps.extend_from_slice(strokes);
        exercise(id, title, &steps)?;
    }
    Ok(())
}

#[test]
fn plume55_handle_cancel_undo_switch_and_reopen() -> Result<()> {
    let mut r = motion41_session(ORB)?;
    r.app.jump(60);
    r.draw(vec![]);
    let original = r.app.snapshot.clone();
    assert_eq!(r.app.rig.page, 12);
    let sample = r.app.effect.accents("skeleton_1", 60).unwrap().signals[0].sample;
    let from = r
        .app
        .camera
        .project(
            r.app.editor.rect.unwrap(),
            sample.position.map(|x| x as f32),
        )
        .0;
    let to = from + vec2(21., -12.);
    motion41_drag(&mut r, from, to, true);
    assert!(original == r.app.snapshot);
    motion41_drag(&mut r, from, to, false);
    let changed = r.app.snapshot.clone();
    assert!(original != changed, "{}", r.app.message);
    let shifted = r.app.effect.accents("skeleton_1", 60).unwrap().signals[0].sample;
    assert_ne!(shifted.position, sample.position);
    r.app.history(true);
    assert!(original == r.app.snapshot);
    r.app.history(false);
    assert!(changed == r.app.snapshot);
    r.app.load(&changed)?;
    r.app.jump(121);
    r.click("多视角");
    r.click("随动特效");
    assert!(changed == r.app.snapshot);
    Ok(())
}
#[test]
fn plume55_drop_onto_joint_then_mirror_and_delete() -> Result<()> {
    let mut r = motion41_session(LUAN)?;
    r.click("随动特效");
    r.app.jump(107);
    r.draw(vec![]);
    let p = r
        .ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::new(("assembly", "碎光"))))
        .unwrap()
        .center();
    let get = |doc: &Value| -> mcfx::effect::skeleton::Skeleton {
        serde_json::from_value(doc["emitters"][0]["source"]["settings"].clone()).unwrap()
    };
    let f = get(&r.app.doc).frame(107);
    let map = r.app.effect.layer_map("skeleton_1", 107).unwrap();
    let target = r
        .app
        .camera
        .project(
            r.app.editor.rect.unwrap(),
            map.point(f.pivots[8]).map(|x| x as f32),
        )
        .0;
    let original = r.app.snapshot.clone();
    r.draw(vec![Event::PointerMoved(p)]);
    r.draw(vec![down(p, true)]);
    for pos in [p.lerp(target, 0.18), p.lerp(target, 0.72), target, target] {
        r.draw(vec![Event::PointerMoved(pos)]);
    }
    r.draw(vec![down(target, false)]);
    r.draw(vec![]);
    let tracks = get(&r.app.doc).plume.context("未挂载")?.tracks;
    assert_eq!(tracks[0].route, [8]);
    assert_eq!(
        tracks[0].mode,
        mcfx::effect::skeleton::plume::Follow::Release
    );
    r.click("镜像挂点");
    assert_eq!(get(&r.app.doc).plume.unwrap().tracks[1].route, [15]);
    r.click("删轨");
    r.click("删轨");
    assert!(original == r.app.snapshot);
    Ok(())
}

#[test]
fn gui_only_from_blank_feather56() -> Result<()> {
    for (id, title, rig, motion, steps) in [
        (
            "luoyu",
            "云汀 · 落羽",
            "青鸾骨架",
            "惊鸿起飞",
            &["双翼流金", "三羽飘落", "翼尖光迹", "尾翎余辉", "心口呼吸"][..],
        ),
        (
            "yiling",
            "云汀 · 一翎",
            "素翎骨架",
            "惊鸿起飞",
            &["单羽飘落"],
        ),
        (
            "tuzhu_a",
            "云海 · 吐珠 · 衔光",
            "幼龙骨架",
            "回眸动作",
            &["口衔光珠", "龙须微光", "脊背游光"],
        ),
        (
            "tuzhu_b",
            "云海 · 吐珠 · 固定",
            "幼龙骨架",
            "回眸动作",
            &["琉璃吐珠", "龙须微光", "脊背游光", "固定配额"],
        ),
        (
            "tuzhu",
            "云海 · 吐珠",
            "幼龙骨架",
            "回眸动作",
            &["琉璃吐珠", "龙须微光", "脊背游光"],
        ),
    ] {
        let mut path = vec!["骨架", "适配", rig, motion, "C 接触保护", "随动特效"];
        path.extend_from_slice(steps);
        exercise(id, title, &path)?;
    }
    Ok(())
}

#[test]
fn feather56_drag_and_enter_detached_source_restores_parent() -> Result<()> {
    let mut r = motion41_session(LUOYU)?;
    r.app.jump(120);
    r.draw(vec![]);
    let original = r.app.snapshot.clone();
    let pose = r.app.effect.accents("skeleton_1", 120).unwrap().signals[2]
        .pose
        .unwrap();
    let from = r
        .app
        .camera
        .project(r.app.editor.rect.unwrap(), pose.center.map(|x| x as f32))
        .0;
    let to = from + vec2(-18., 12.);
    motion41_drag(&mut r, from, to, true);
    assert!(r.app.snapshot == original);
    motion41_drag(&mut r, from, to, false);
    assert!(r.app.snapshot != original, "{}", r.app.message);
    r.app.history(true);
    assert!(r.app.snapshot == original);
    r.app.enter_mount(2)?;
    assert_eq!(r.app.doc["id"], "goldwing");
    assert_eq!(r.app.tick, pose.source_tick);
    r.app.doc["label"] = json!("独立金羽");
    r.app.finish_edit();
    r.app.return_choice = Some(true);
    r.draw(vec![]);
    assert!(r.app.parent.is_none(), "{}", r.app.message);
    assert_eq!(r.app.tick, 120);
    let tracks = &r.app.doc["emitters"][0]["source"]["settings"]["plume"]["tracks"];
    assert_eq!(
        tracks[2]["instance"]["pattern"]["source"]["label"],
        "独立金羽"
    );
    assert_ne!(
        tracks[3]["instance"]["pattern"]["source"]["label"],
        "独立金羽"
    );
    r.app.history(true);
    assert!(r.app.snapshot == original);
    Ok(())
}

#[test]
fn feather56_timeline_drags_only_the_release_fence() -> Result<()> {
    let mut v: Value = serde_json::from_slice(TUZHU)?;
    let tr = &mut v["emitters"][0]["source"]["settings"]["plume"]["tracks"][0];
    tr["drive"] = json!("marker");
    tr["markers"] = json!([160]);
    let mut r = motion41_session(&source_bytes(&v)?)?;
    r.app.jump(99);
    r.draw(vec![]);
    let original = r.app.snapshot.clone();
    let from = r
        .ctx
        .data(|d| d.get_temp::<Pos2>(egui::Id::new(("release-marker", 0usize))))
        .unwrap();
    motion41_drag(&mut r, from, from + vec2(50., 0.), false);
    let tr = &r.app.doc["emitters"][0]["source"]["settings"]["plume"]["tracks"][0];
    assert!(tr["instance"]["depart"].as_u64().unwrap() > 114);
    assert_eq!(tr["drive"], "marker");
    assert_eq!(
        r.app.effect.accents("skeleton_1", 161).unwrap().signals[0]
            .pose
            .unwrap()
            .released,
        Some(160)
    );
    r.app.history(true);
    assert!(r.app.snapshot == original);
    Ok(())
}

#[test]
fn feather56_linked_source_returns_to_all_owners_and_detects_external_changes() -> Result<()> {
    use mcfx::project::Project;
    let dir = test_directory("feather56-link")?;
    fs::create_dir_all(dir.join("src/demo"))?;
    fs::write(
        dir.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        dir.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut p = Project::open(&dir)?;
    let mut v: Value = serde_json::from_slice(LUOYU)?;
    let tracks = &mut v["emitters"][0]["source"]["settings"]["plume"]["tracks"];
    for j in 2..5 {
        tracks[j]["instance"]["pattern"]["linked"] = json!(true);
    }
    p.save(
        "goldwing",
        &source_bytes(&tracks[2]["instance"]["pattern"]["source"])?,
        None,
    )?;
    p.save("luoyu", &source_bytes(&v)?, None)?;
    let mut r = motion41_session(&p.read("luoyu")?)?;
    r.app.workspace.project = Some(p);
    r.app.jump(120);
    r.app.enter_mount(2)?;
    r.app.doc["label"] = json!("全组新羽");
    r.app.finish_edit();
    r.app.return_choice = Some(true);
    r.draw(vec![]);
    assert!(r.app.parent.is_none(), "{}", r.app.message);
    let disk: Value =
        serde_json::from_slice(&r.app.workspace.project.as_ref().unwrap().read("luoyu")?)?;
    for doc in [&disk, &r.app.doc] {
        for j in 2..5 {
            assert_eq!(
                doc["emitters"][0]["source"]["settings"]["plume"]["tracks"][j]["instance"]["pattern"]
                    ["source"]["label"],
                "全组新羽"
            );
        }
    }
    assert_eq!(r.app.tick, 120);
    r.app.enter_mount(2)?;
    r.app.doc["label"] = json!("本地羽");
    r.app.finish_edit();
    let mut other = r.app.doc.clone();
    other["label"] = json!("外部羽");
    let path = dir.join("content/mcfx/goldwing.mcfx.json");
    fs::write(&path, source_bytes(&other)?)?;
    r.app.return_choice = Some(true);
    r.draw(vec![]);
    assert!(r.app.parent.is_some());
    assert_eq!(fs::read(&path)?, source_bytes(&other)?);
    r.app.return_choice = Some(false);
    r.draw(vec![]);
    assert_eq!(r.app.doc["id"], "luoyu");
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn gui_only_from_blank_fall57() -> Result<()> {
    for (id, title, rig, motion, steps) in [
        (
            "yuyu",
            "云汀 · 羽雨",
            "青鸾骨架",
            "惊鸿起飞",
            &["双翼流金", "双翼羽雨", "翼尖光迹", "尾翎余辉", "心口呼吸"][..],
        ),
        ("shuyu", "云汀 · 疏羽", "素翎骨架", "惊鸿起飞", &["疏羽"]),
        (
            "beads_a",
            "云海 · 连珠 · 吐珠原版",
            "幼龙骨架",
            "回眸动作",
            &["琉璃吐珠", "龙须微光", "脊背游光"],
        ),
        (
            "beads_b",
            "云海 · 连珠 · 固定",
            "幼龙骨架",
            "回眸动作",
            &["三珠连发", "龙须微光", "脊背游光", "固定配额"],
        ),
        (
            "beads",
            "云海 · 连珠",
            "幼龙骨架",
            "回眸动作",
            &["三珠连发", "龙须微光", "脊背游光"],
        ),
    ] {
        let mut path = vec!["骨架", "适配", rig, motion, "C 接触保护", "随动特效"];
        path.extend_from_slice(steps);
        exercise(id, title, &path)?;
    }
    for (id, title) in [
        ("pop57", "白色爆破"),
        ("ember57", "篝火余烬"),
        ("edge57", "剑锋火星"),
    ] {
        exercise(id, title, &["骨架", title])?;
    }
    Ok(())
}

#[test]
fn fall57_drag_one_flying_member_and_enter_its_own_source_time() -> Result<()> {
    let mut r = motion41_session(BEADS)?;
    r.app.jump(137);
    r.draw(vec![]);
    let original = r.app.snapshot.clone();
    let first = r.app.effect.accents("skeleton_1", 137).unwrap().members[0].clone();
    let center = first.pose.center;
    let from = r
        .app
        .camera
        .project(r.app.editor.rect.unwrap(), center.map(|k| k as f32))
        .0;
    let to = from + vec2(-21., 15.);
    motion41_drag(&mut r, from, to, true);
    assert!(r.app.snapshot == original);
    motion41_drag(&mut r, from, to, false);
    let edits = &r.app.doc["emitters"][0]["source"]["settings"]["plume"]["tracks"][0]["instance"]["stream"]
        ["edits"];
    assert_eq!(edits.as_array().unwrap().len(), 1, "{}", r.app.message);
    assert_eq!(edits[0]["key"], json!(first.key));
    assert_ne!(
        center,
        r.app.effect.accents("skeleton_1", 137).unwrap().members[0]
            .pose
            .center
    );
    r.app.enter_mount(0)?;
    assert_eq!(r.app.tick, first.pose.source_tick);
    r.app.return_choice = Some(false);
    r.draw(vec![]);
    assert_eq!(r.app.tick, 137);
    r.app.history(true);
    assert!(r.app.snapshot == original);
    Ok(())
}

#[test]
fn fall57_move_marker_with_personal_edits_and_undo() -> Result<()> {
    let mut v: Value = serde_json::from_slice(BEADS)?;
    v["emitters"][0]["source"]["settings"]["plume"]["tracks"][0]["instance"]["stream"]["edits"] = json!([
        {"key":{"copy":0,"tick":114,"ordinal":0},"seed":438,"offset":[0.1,0.,0.]}
    ]);
    let mut r = motion41_session(&source_bytes(&v)?)?;
    r.app.jump(113);
    r.draw(vec![]);
    let before = r.app.snapshot.clone();
    let from = r
        .ctx
        .data(|d| d.get_temp::<Pos2>(egui::Id::new(("stream-marker", 0usize, 114u32))))
        .unwrap();
    motion41_drag(&mut r, from, from + vec2(25., 0.), false);
    let a = &r.app.doc["emitters"][0]["source"]["settings"]["plume"]["tracks"][0];
    let t = a["markers"][1].as_u64().unwrap() as u32;
    assert!((115..131).contains(&t));
    assert_eq!(a["instance"]["stream"]["edits"][0]["key"]["tick"], t);
    let frame = r.app.effect.accents("skeleton_1", t).unwrap();
    assert!(
        frame
            .members
            .iter()
            .any(|m| m.key.tick == t && m.seed == 438)
    );
    r.app.history(true);
    assert!(r.app.snapshot == before);
    r.app.history(false);
    assert_ne!(r.app.snapshot, before);
    Ok(())
}
#[test]
fn gui_only_from_blank_wind58() -> Result<()> {
    for (id, title, rig, motion, steps) in [
        (
            "huifeng",
            "云汀 · 回风",
            "青鸾骨架",
            "惊鸿起飞",
            &["双翼流金", "双翼回风", "翼尖光迹", "尾翎余辉", "心口呼吸"][..],
        ),
        (
            "breeze",
            "云汀 · 轻风",
            "素翎骨架",
            "惊鸿起飞",
            &["单翼轻风"],
        ),
        (
            "orbs_a",
            "云海 · 环珠 · 连珠原版",
            "幼龙骨架",
            "回眸动作",
            &["三珠连发", "龙须微光", "脊背游光"],
        ),
        (
            "orbs_b",
            "云海 · 环珠 · 引力",
            "幼龙骨架",
            "回眸动作",
            &["引力环珠", "龙须微光", "脊背游光"],
        ),
        (
            "orbs",
            "云海 · 环珠",
            "幼龙骨架",
            "回眸动作",
            &["疏影环珠", "龙须微光", "脊背游光"],
        ),
    ] {
        let mut path = vec!["骨架", "适配", rig, motion, "C 接触保护", "随动特效"];
        path.extend_from_slice(steps);
        exercise(id, title, &path)?;
    }
    for (id, title) in [
        ("wind58", "风吹余烬"),
        ("leaf58", "落叶回旋"),
        ("pull58", "灵气归心"),
    ] {
        exercise(id, title, &["骨架", title])?;
    }
    Ok(())
}

#[test]
fn wind58_field_key_drag_cancel_undo_and_life_tab() -> Result<()> {
    let mut r = motion41_session(ORBS)?;
    r.app.jump(137);
    r.draw(vec![]);
    let before = r.app.snapshot.clone();
    let count = r.app.undo.len();
    let s: mcfx::effect::skeleton::Skeleton =
        serde_json::from_value(r.app.doc["emitters"][0]["source"]["settings"].clone())?;
    let p = r
        .app
        .wind_handles(&s, r.app.editor.rect.unwrap())
        .unwrap()
        .0[0];
    let from = r
        .app
        .camera
        .project(r.app.editor.rect.unwrap(), p.map(|x| x as f32))
        .0;
    let to = from + vec2(28., -15.);
    motion41_drag(&mut r, from, to, true);
    assert!(r.app.snapshot == before);
    motion41_drag(&mut r, from, to, false);
    let keys = &r.app.doc["emitters"][0]["source"]["settings"]["plume"]["zones"][0]["keys"];
    assert_eq!(keys[2]["tick"], 137, "{}", r.app.message);
    assert_eq!(count + 1, r.app.undo.len());
    r.app.history(true);
    assert!(r.app.snapshot == before);
    r.click("寿命");
    r.draw(vec![]);
    r.click("加行为");
    r.draw(vec![]);
    assert!(r.app.snapshot != before);
    r.click("分析");
    r.draw(vec![]);
    r.click("定位最近");
    r.draw(vec![]);
    assert!((114..190).contains(&r.app.tick));
    Ok(())
}

#[test]
fn wind58_radius_direction_strength_and_presets_preserve_source_until_edited() -> Result<()> {
    let mut r = motion41_session(WIND58)?;
    r.app.jump(38);
    r.draw(vec![]);
    let original = r.app.snapshot.clone();
    let s: mcfx::effect::skeleton::Skeleton =
        serde_json::from_value(r.app.doc["emitters"][0]["source"]["settings"].clone())?;
    let (points, _) = r.app.wind_handles(&s, r.app.editor.rect.unwrap()).unwrap();
    let rect = r.app.editor.rect.unwrap();
    let screen = |p: [f64; 3], cam: crate::view::Camera| cam.project(rect, p.map(|x| x as f32)).0;
    for (i, key) in [(1, "axis"), (2, "radius"), (3, "strength")] {
        let from = screen(points[i], r.app.camera);
        let delta = if i == 2 {
            (from - screen(points[0], r.app.camera)).normalized() * -21.
        } else {
            vec2(3., -22.)
        };
        let before = s.plume.as_ref().unwrap().zones[0].at(38);
        assert!(rect.contains(from), "{key}");
        motion41_drag(&mut r, from, from + delta, false);
        let keys = r.app.doc["emitters"][0]["source"]["settings"]["plume"]["zones"][0]["keys"]
            .as_array()
            .unwrap();
        let found = keys
            .iter()
            .find(|v| v["tick"] == 38)
            .unwrap_or_else(|| panic!("{key} 没有写入当前刻"));
        assert_ne!(found[key], json!(before)[key]);
        r.app.history(true);
        r.draw(vec![]);
        assert!(original == r.app.snapshot);
    }
    for name in ["分析", "寿命", "力场"] {
        r.click(name);
        r.draw(vec![]);
        assert!(original == r.app.snapshot, "{name}");
    }
    r.click("新力场");
    r.draw(vec![]);
    assert!(original != r.app.snapshot);
    r.click("删场");
    r.draw(vec![]);
    assert!(original == r.app.snapshot);
    Ok(())
}

#[test]
fn gui_only_from_blank_mirror59() -> Result<()> {
    for (id, title, body, moon) in [
        ("xianyue", "水镜 · 衔月", "白羽燕", "升起满月"),
        ("yuebai", "水镜 · 月白", "银线燕", "升起月弧"),
    ] {
        exercise(
            id,
            title,
            &[
                "骨架",
                body,
                moon,
                "翼尖点水",
                "月 → 燕 → 水 → 月",
                "启用动态留白",
            ],
        )?;
    }
    for (id, title, add, cue) in [
        ("lamp59", "灯下浮尘", "添浮尘", "保护灯芯"),
        ("stars59", "双星交错", "添晨星", "交接双星"),
        ("bird59", "飞鸟穿月", "添满月", "保留剪影"),
    ] {
        exercise(id, title, &["骨架", title, add, cue, "启用动态留白"])?;
    }
    for (id, title, extra) in [
        ("mz_a", "云海 · 明珠 · 环珠原版", &[][..]),
        ("mz_b", "云海 · 明珠 · 手工分层", &["龙首交给光珠"]),
        ("mingzhu", "云海 · 明珠", &["龙首交给光珠", "启用动态留白"]),
    ] {
        let mut steps = vec![
            "骨架",
            "适配",
            "幼龙骨架",
            "回眸动作",
            "C 接触保护",
            "随动特效",
            "疏影环珠",
            "龙须微光",
            "脊背游光",
        ];
        steps.extend_from_slice(extra);
        exercise(id, title, &steps)?;
    }
    Ok(())
}

#[test]
fn mirror59_reopen_scrub_and_return_without_changing_the_work() -> Result<()> {
    for id in [
        "xianyue", "yuebai", "lamp59", "stars59", "bird59", "mz_a", "mz_b", "mingzhu",
    ] {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        assert_eq!(r.app.namespace, format!("fx{id}"));
        assert_eq!(r.app.tick, mirror_preview(id).unwrap());
        r.click("视图");
        r.click("视觉焦点");
        r.click("机位");
        let tick = r.app.tick;
        let from = egui::pos2(280., 929.);
        motion41_drag(&mut r, from, from + vec2(930., 0.), false);
        assert_ne!(r.app.tick, tick, "{id}");
        r.click("角色");
        r.click("骨架");
        r.draw(vec![]);
        assert!(
            source_bytes(&r.app.doc)? == src,
            "{id} 检查构图后源文件发生变化"
        );
        assert!(!r.app.dirty());
        if id == "mz_b" {
            r.click("启用动态留白");
            let after = r.app.snapshot.clone();
            assert_eq!(r.app.doc["focus"]["smart"], true);
            r.app.history(true);
            assert!(source_bytes(&r.app.doc)? == src);
            r.app.history(false);
            assert!(r.app.snapshot == after);
        }
    }
    Ok(())
}

#[test]
fn gui_only_from_blank_contact60() -> Result<()> {
    for (id, title, steps) in [
        ("spark60", "火星落地", &["骨架", "火星落地", "接住火星"][..]),
        (
            "rain60",
            "雨落池塘",
            &["骨架", "雨落池塘", "两阵新雨", "遇水成环"],
        ),
        (
            "veil60",
            "穿越光幕",
            &["骨架", "穿越光幕", "描出光幕", "入幕变色"],
        ),
        (
            "yidi",
            "水镜 · 一滴",
            &["骨架", "悬水滴", "冰蓝涟漪", "月色回波", "落水联动"],
        ),
    ] {
        exercise(id, title, steps)?;
    }
    for (id, title, actions) in [
        ("xy_a", "水镜 · 衔月 · 固定水纹", &[][..]),
        ("xy_b", "水镜 · 衔月 · 自动接触", &["追踪翼尖"]),
        (
            "xy_c",
            "水镜 · 衔月 · 完整交互",
            &["追踪翼尖", "水痕与回落"],
        ),
        (
            "dianbo",
            "水镜 · 点波",
            &["追踪翼尖", "水痕与回落", "低空长掠"],
        ),
    ] {
        let mut steps = vec![
            "骨架",
            "白羽燕",
            "升起满月",
            "翼尖点水",
            "月 → 燕 → 水 → 月",
            "启用动态留白",
        ];
        steps.extend_from_slice(actions);
        exercise(id, title, &steps)?;
    }
    Ok(())
}

#[test]
fn contact60_reopen_and_scrub_is_non_destructive() -> Result<()> {
    for id in [
        "xy_a", "xy_b", "xy_c", "dianbo", "yidi", "spark60", "rain60", "veil60",
    ] {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        assert_eq!(r.app.namespace, format!("fx{id}"));
        assert_eq!(r.app.tick, mirror_preview(id).unwrap());
        let tick = r.app.tick;
        let from = egui::pos2(280., 929.);
        motion41_drag(&mut r, from, from + vec2(930., 0.), false);
        assert_ne!(r.app.tick, tick, "{id}");
        r.click("视图");
        r.click("骨架");
        r.draw(vec![]);
        assert!(
            source_bytes(&r.app.doc)? == src,
            "{id} 检查接触后作品被修改"
        );
        assert!(!r.app.dirty());
        if id == "xy_a" {
            r.click("追踪翼尖");
            assert_eq!(r.app.doc["contacts"]["rules"][0]["point"], 5);
            r.app.history(true);
            assert!(source_bytes(&r.app.doc)? == src);
            r.app.history(false);
            assert_eq!(r.app.doc["contacts"]["rules"][0]["point"], 5);
        }
    }
    Ok(())
}

#[test]
fn gui_only_from_blank_eaves61() -> Result<()> {
    for (id, title, steps) in [
        (
            "yanyu",
            "水镜 · 檐雨",
            &["骨架", "画出屋檐", "描灯升月", "砌两级石阶", "三阵檐雨"][..],
        ),
        ("yudi", "水镜 · 余滴", &["骨架", "一角残檐", "余滴入水"]),
        (
            "pond_a",
            "雨落池塘 · 原版",
            &["骨架", "雨落池塘", "两阵新雨", "遇水成环"],
        ),
        (
            "pond_b",
            "雨落池塘 · 独立发射",
            &["骨架", "新雨带", "遇水消散"],
        ),
        (
            "pond_c",
            "雨落池塘 · 风与石",
            &["骨架", "新雨带", "遇水消散", "迎风架石"],
        ),
        ("wall61", "火星撞墙", &["骨架", "火星撞墙", "金属反弹"]),
        ("slip61", "水珠滑落", &["骨架", "水珠滑落", "滑至边缘"]),
        ("leaf61", "落叶归根", &["骨架", "落叶归根", "随风入土"]),
    ] {
        exercise(id, title, steps)?;
    }
    Ok(())
}

#[test]
fn eaves61_reopen_and_scrub_is_non_destructive() -> Result<()> {
    for id in [
        "yanyu", "yudi", "pond_a", "pond_b", "pond_c", "wall61", "slip61", "leaf61",
    ] {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        assert_eq!(r.app.namespace, format!("fx{id}"));
        assert_eq!(r.app.tick, mirror_preview(id).unwrap());
        let tick = r.app.tick;
        let from = egui::pos2(280., 929.);
        motion41_drag(&mut r, from, from + vec2(930., 0.), false);
        assert_ne!(r.app.tick, tick, "{id}");
        r.click("视图");
        r.click("骨架");
        r.draw(vec![]);
        assert!(
            source_bytes(&r.app.doc)? == src,
            "{id} 检查发射器后作品被修改"
        );
        assert!(!r.app.dirty());
        if id == "pond_b" {
            r.click("迎风架石");
            assert_eq!(r.app.doc["contacts"]["surfaces"][1]["id"], "bank");
            r.app.history(true);
            assert!(source_bytes(&r.app.doc)? == src);
            r.app.history(false);
            assert_eq!(r.app.doc["contacts"]["surfaces"][1]["id"], "bank");
        }
    }
    Ok(())
}

#[test]
fn gui_only_from_blank_bamboo62() -> Result<()> {
    for (id, title, steps) in [
        (
            "tingzhu",
            "水镜 · 听竹",
            &["骨架", "竹下支架", "疏竹映月", "承雨倾竹", "水过石阶"][..],
        ),
        ("yiqing", "水镜 · 一倾", &["骨架", "一节青竹", "竹端滴水"]),
        (
            "slip_a",
            "水珠滑落 · 原版",
            &["骨架", "水珠滑落", "滑至边缘"],
        ),
        (
            "slip_b",
            "水珠滑落 · 绑定",
            &["骨架", "水珠滑落", "滑至边缘", "绑定冰轨"],
        ),
        (
            "slip_c",
            "水珠滑落 · 倾转",
            &["骨架", "水珠滑落", "滑至边缘", "绑定冰轨", "冰面倾转"],
        ),
        ("edge62", "斜面描边", &["骨架", "设斜台", "描出四边"]),
        ("spin62", "旋盾弹火", &["骨架", "画出盾轴", "转盾反弹"]),
        ("flow62", "两段引流", &["骨架", "错开水渠", "引水过桥"]),
    ] {
        exercise(id, title, steps)?;
    }
    Ok(())
}
#[test]
fn bamboo62_reopen_and_scrub_is_non_destructive() -> Result<()> {
    for id in [
        "tingzhu", "yiqing", "slip_a", "slip_b", "slip_c", "edge62", "spin62", "flow62",
    ] {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        assert_eq!(r.app.namespace, format!("fx{id}"));
        assert_eq!(r.app.tick, mirror_preview(id).unwrap());
        let tick = r.app.tick;
        let from = egui::pos2(280., 929.);
        motion41_drag(&mut r, from, from + vec2(930., 0.), false);
        assert_ne!(r.app.tick, tick, "{id}");
        r.click("视图");
        r.click("骨架");
        r.draw(vec![]);
        assert!(
            source_bytes(&r.app.doc)? == src,
            "{id} 检查交互面后作品被修改"
        );
        assert!(!r.app.dirty());
        if id == "slip_b" {
            r.click("冰面倾转");
            let tilted = r.app.doc["contacts"].clone();
            let c: Value = serde_json::from_slice(flow::builtin_bytes("slip_c")?)?;
            assert_eq!(tilted, c["contacts"]);
            r.app.history(true);
            assert!(source_bytes(&r.app.doc)? == src);
            r.app.history(false);
            assert_eq!(r.app.doc["contacts"], tilted);
        }
    }
    Ok(())
}

#[test]
fn gui_only_from_blank_lotus63() -> Result<()> {
    for (id, title, steps) in [
        (
            "slian",
            "水镜 · 生莲",
            &[
                "骨架",
                "竹下支架",
                "疏竹映月",
                "承雨倾竹",
                "水过石阶",
                "银珠青尾",
                "竹影错峰",
                "筒口贴金",
                "挂上银丝",
                "池上生莲",
            ][..],
        ),
        (
            "yiban",
            "水镜 · 一瓣",
            &["骨架", "一节青竹", "竹端滴水", "留第一滴", "一瓣迎水"],
        ),
        ("pour_a", "一倾 · 原版", &["骨架", "一节青竹", "竹端滴水"]),
        (
            "pour_b",
            "一倾 · 预设",
            &["骨架", "一节青竹", "竹端滴水", "银珠青尾"],
        ),
        (
            "pour_c",
            "一倾 · 自绘",
            &[
                "骨架",
                "一节青竹",
                "竹端滴水",
                "银珠青尾",
                "筒口贴金",
                "挂上银丝",
                "池上生莲",
            ],
        ),
        (
            "ring63",
            "落水生纹",
            &["骨架", "新雨带", "遇水消散", "四滴疏雨", "画一圈纹"],
        ),
        (
            "mark63",
            "旋盾留印",
            &["骨架", "画出盾轴", "转盾反弹", "盾上刻印"],
        ),
        (
            "silk63",
            "光丝断落",
            &["骨架", "设斜台", "描出四边", "离面牵丝"],
        ),
    ] {
        exercise(id, title, steps)?;
    }
    Ok(())
}
#[test]
fn lotus63_edited_with_real_controls_keeps_the_original_tracks() -> Result<()> {
    for id in [
        "slian", "yiban", "pour_a", "pour_b", "pour_c", "ring63", "mark63", "silk63",
    ] {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        assert_eq!(r.app.namespace, format!("fx{id}"));
        assert_eq!(r.app.tick, mirror_preview(id).unwrap());
        let tick = r.app.tick;
        let from = egui::pos2(280., 929.);
        motion41_drag(&mut r, from, from + vec2(930., 0.), false);
        assert_ne!(r.app.tick, tick, "{id}");
        r.click("视图");
        r.click("骨架");
        r.draw(vec![]);
        assert!(
            source_bytes(&r.app.doc)? == src,
            "{id} 检查图案后作品被修改"
        );
        assert!(!r.app.dirty());
        if id == "pour_b" {
            for step in ["筒口贴金", "挂上银丝", "池上生莲"] {
                r.click(step)
            }
            let edited = r.app.doc["contacts"].clone();
            let c: Value = serde_json::from_slice(flow::builtin_bytes("pour_c")?)?;
            assert_eq!(edited, c["contacts"]);
            for _ in 0..3 {
                r.app.history(true);
            }
            assert!(source_bytes(&r.app.doc)? == src);
            for _ in 0..3 {
                r.app.history(false);
            }
            assert_eq!(r.app.doc["contacts"], edited);
        }
    }
    Ok(())
}

#[test]
fn gui_only_from_blank_blossom64() -> Result<()> {
    let pond = &[
        "骨架",
        "竹下支架",
        "疏竹映月",
        "承雨倾竹",
        "水过石阶",
        "银珠青尾",
        "竹影错峰",
        "筒口贴金",
        "挂上银丝",
        "池上生莲",
    ][..];
    let pool = &["骨架", "新雨带", "遇水消散", "四滴疏雨", "画一圈纹"][..];
    for (id, title, setup, steps) in [
        (
            "hua64",
            "水镜 · 花时",
            pond,
            &["青环托花", "五瓣低开", "迟开的三瓣", "三蕊升空"][..],
        ),
        (
            "chu64",
            "水镜 · 初绽",
            &["骨架", "一节青竹", "竹端滴水", "留第一滴", "一瓣迎水"][..],
            &["单滴开花"],
        ),
        ("lot_a", "生莲 · 原版", pond, &[]),
        (
            "lot_b",
            "生莲 · 等间隔",
            pond,
            &["五瓣开合", "叠入银瓣", "四点金蕊"],
        ),
        (
            "lot_c",
            "生莲 · 智能",
            pond,
            &["五瓣开合", "叠入银瓣", "四点金蕊", "保护转折"],
        ),
        ("ripple6", "涟漪渐远", pool, &["圈纹渐远"]),
        (
            "star64",
            "星芒绽放",
            &["骨架", "画出盾轴", "转盾反弹", "盾上刻印"][..],
            &["金印变星"],
        ),
        ("petal64", "花瓣舒展", pool, &["水上舒瓣"]),
    ] {
        exercise(id, title, &[setup, steps].concat())?;
    }
    Ok(())
}

#[test]
fn blossom64_reopens_at_impact_and_undo_restores_the_legacy_mark() -> Result<()> {
    for id in [
        "hua64", "chu64", "lot_a", "lot_b", "lot_c", "ripple6", "star64", "petal64",
    ] {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        assert_eq!(r.app.namespace, format!("fx{id}"));
        assert_eq!(r.app.tick, mirror_preview(id).unwrap());
        let tick = r.app.tick;
        let from = egui::pos2(280., 929.);
        motion41_drag(&mut r, from, from + vec2(930., 0.), false);
        assert_ne!(r.app.tick, tick, "{id}");
        r.click("视图");
        r.click("骨架");
        r.draw(vec![]);
        assert!(source_bytes(&r.app.doc)? == src);
        assert!(!r.app.dirty());
        if id == "lot_a" {
            for step in ["五瓣开合", "叠入银瓣", "四点金蕊", "保护转折"] {
                r.click(step);
            }
            let c: Value = serde_json::from_slice(flow::builtin_bytes("lot_c")?)?;
            assert_eq!(r.app.doc["contacts"], c["contacts"]);
            for _ in 0..4 {
                r.app.history(true);
            }
            assert!(source_bytes(&r.app.doc)? == src);
            for _ in 0..4 {
                r.app.history(false);
            }
            assert_eq!(r.app.doc["contacts"], c["contacts"]);
        }
    }
    Ok(())
}

#[test]
fn gui_only_from_blank_bindi65() -> Result<()> {
    let base = &[
        "骨架",
        "竹下支架",
        "疏竹映月",
        "承雨倾竹",
        "水过石阶",
        "银珠青尾",
        "竹影错峰",
        "筒口贴金",
        "挂上银丝",
        "池上生莲",
        "青环托花",
        "五瓣低开",
        "迟开的三瓣",
        "三蕊升空",
    ][..];
    for (id, title, steps) in [
        ("hua_a", "花时 · 原版", &[][..]),
        ("hua_b", "花时 · 编排", &["两滴共环", "错落成簇"]),
        (
            "hua_c",
            "花时 · 联合预算",
            &["两滴共环", "错落成簇", "联合留白"],
        ),
        (
            "bin65",
            "水镜 · 并蒂",
            &["两滴共环", "错落成簇", "联合留白", "收瓣衔金"],
        ),
        ("duo65", "水镜 · 双生", &["两滴共环", "素白双花"]),
        ("late65", "单朵晚开", &["错开一朵"]),
        ("pair65", "双滴共环", &["两滴共环"]),
        ("space65", "群花让位", &["群花留白"]),
    ] {
        exercise(id, title, &[base, steps].concat())?;
    }
    Ok(())
}

#[test]
fn bindi65_reopens_without_changing_instance_keys_or_physics() -> Result<()> {
    for id in [
        "bin65", "duo65", "hua_a", "hua_b", "hua_c", "late65", "pair65", "space65",
    ] {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        assert_eq!(r.app.namespace, format!("fx{id}"));
        let tick = mirror_preview(id).unwrap();
        assert_eq!(r.app.tick, tick);
        let from = egui::pos2(280., 929.);
        motion41_drag(&mut r, from, from + vec2(930., 0.), false);
        assert_ne!(r.app.tick, tick);
        r.click("视图");
        r.click("骨架");
        r.draw(vec![]);
        assert!(source_bytes(&r.app.doc)? == src);
        assert!(!r.app.dirty());
        if id == "hua_b" {
            r.click("联合留白");
            let c: Value = serde_json::from_slice(flow::builtin_bytes("hua_c")?)?;
            assert_eq!(r.app.doc["contacts"], c["contacts"]);
            r.app.history(true);
            assert!(source_bytes(&r.app.doc)? == src);
            r.app.history(false);
            assert_eq!(r.app.doc["contacts"], c["contacts"]);
        }
    }
    Ok(())
}

const LANTERNS: &[(&str, &str, &[&str])] = &[
    (
        "deng66",
        "水镜 · 流灯",
        &["五灯入水", "五灯成环", "月弧远去"],
    ),
    ("dual66", "水镜 · 双灯", &["两灯交错"]),
    ("bin_a", "并蒂 · 原版", &[]),
    ("bin_b", "并蒂 · 空间构图", &["前后错层"]),
    ("bin_c", "并蒂 · 智能构图", &["前后错层", "机位择优"]),
    ("bank66", "沿河排灯", &["五灯入水"]),
    ("ring66", "聚散成环", &["五灯入水", "五灯成环"]),
    ("depth66", "前后错落", &["前后错层"]),
];

#[test]
fn gui_only_from_blank_lantern66() -> Result<()> {
    let base = &[
        "骨架",
        "竹下支架",
        "疏竹映月",
        "承雨倾竹",
        "水过石阶",
        "银珠青尾",
        "竹影错峰",
        "筒口贴金",
        "挂上银丝",
        "池上生莲",
        "青环托花",
        "五瓣低开",
        "迟开的三瓣",
        "三蕊升空",
        "两滴共环",
    ][..];
    for &(id, title, steps) in LANTERNS {
        let petals = if id == "depth66" {
            &["素白双花"][..]
        } else {
            &["错落成簇", "联合留白", "收瓣衔金"][..]
        };
        exercise(id, title, &[base, petals, steps].concat())?;
    }
    Ok(())
}

#[test]
fn lantern66_reopens_and_edits_without_replacing_old_art() -> Result<()> {
    for &(id, _, _) in LANTERNS {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        assert_eq!(r.app.tick, mirror_preview(id).unwrap());
        assert!(!r.app.dirty());
        assert!(source_bytes(&r.app.doc)? == src);
        r.click("视图");
        r.click("空间编排");
        r.draw(vec![]);
        assert!(r.app.instance_lane_open());
        assert!(source_bytes(&r.app.doc)? == src);
        r.click("粒子物理");
        r.click("骨架");
        r.draw(vec![]);
        if id == "bin_b" || id == "ring66" {
            let (step, target) = if id == "bin_b" {
                ("机位择优", "bin_c")
            } else {
                ("月弧远去", "deng66")
            };
            let other: Value = serde_json::from_slice(flow::builtin_bytes(target)?)?;
            r.click(step);
            assert_eq!(r.app.doc["contacts"], other["contacts"]);
            r.app.history(true);
            assert!(source_bytes(&r.app.doc)? == src);
            r.app.history(false);
            assert_eq!(r.app.doc["contacts"], other["contacts"]);
        }
    }
    Ok(())
}

const STREAMS: &[(&str, &str, &[&str])] = &[
    ("deng_a", "流灯 · 原版", &[]),
    ("deng_b", "流灯 · 引导", &["灯随弯道"]),
    ("deng_c", "流灯 · 避让", &["灯随弯道", "灯间让行"]),
    ("line67", "循线而行", &["拉出水线"]),
    ("queue67", "鱼贯而入", &["拉出水线", "鱼贯过弯"]),
    (
        "flow67",
        "水镜 · 逐流",
        &["拉出水线", "鱼贯过弯", "分汊再合"],
    ),
    ("meet67", "擦肩而过", &["双灯相向", "擦肩让路"]),
    (
        "pass67",
        "水镜 · 借道",
        &["双灯相向", "擦肩让路", "借势起伏"],
    ),
];

#[test]
fn gui_only_from_blank_stream67() -> Result<()> {
    let base = STREAM_BASE;
    for &(id, title, steps) in STREAMS {
        let route = if matches!(id, "meet67" | "pass67") {
            LANTERNS[1].2
        } else {
            LANTERNS[0].2
        };
        exercise(id, title, &[base, route, steps].concat())?;
    }
    Ok(())
}

#[test]
fn streams_reopen_and_change_one_motion_step_without_baking() -> Result<()> {
    for &(id, _, _) in STREAMS {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        assert_eq!(r.app.tick, mirror_preview(id).unwrap());
        r.click("视图");
        r.click("运动引导");
        r.draw(vec![]);
        assert!(r.app.instance_lane_open());
        assert!(source_bytes(&r.app.doc)? == src);
        assert!(!r.app.dirty());
        r.click("粒子物理");
        r.click("骨架");
        r.draw(vec![]);
        let Some((step, other)) = (match id {
            "deng_a" => Some(("灯随弯道", "deng_b")),
            "deng_b" => Some(("灯间让行", "deng_c")),
            "line67" => Some(("鱼贯过弯", "queue67")),
            "queue67" => Some(("分汊再合", "flow67")),
            "meet67" => Some(("借势起伏", "pass67")),
            _ => None,
        }) else {
            continue;
        };
        let target: Value = serde_json::from_slice(flow::builtin_bytes(other)?)?;
        r.click(step);
        assert_eq!(r.app.doc["contacts"], target["contacts"]);
        r.app.history(true);
        assert!(source_bytes(&r.app.doc)? == src);
        r.app.history(false);
        assert_eq!(r.app.doc["contacts"], target["contacts"]);
    }
    Ok(())
}

const STREAM_BASE: &[&str] = &[
    "骨架",
    "竹下支架",
    "疏竹映月",
    "承雨倾竹",
    "水过石阶",
    "银珠青尾",
    "竹影错峰",
    "筒口贴金",
    "挂上银丝",
    "池上生莲",
    "青环托花",
    "五瓣低开",
    "迟开的三瓣",
    "三蕊升空",
    "两滴共环",
    "错落成簇",
    "联合留白",
    "收瓣衔金",
];

const INK_STEPS: &[(&str, &str, &[&str])] = &[
    (
        "solo68",
        "墨境 · 一尾",
        &["落墨入水", "勾出白鲤", "摆尾入画"],
    ),
    (
        "koi68",
        "墨境 · 游鱼",
        &["落墨入水", "勾出白鲤", "摆尾入画", "双鱼回转", "过隙留白"],
    ),
    ("flow_a", "逐流 · 原版", &[]),
    ("flow_b", "逐流 · 智能余辉", &["收拢灯影"]),
    ("flow_c", "逐流 · 多角度避让", &["收拢灯影", "灯影避让"]),
    ("ember68", "余烬渐熄", &["点起星火", "渐熄"]),
    ("trace68", "一笔留痕", &["落笔起势", "保留笔痕"]),
    (
        "cross68",
        "双光交错",
        &["落笔起势", "保留笔痕", "回锋交错", "主笔优先"],
    ),
];

#[test]
fn gui_only_from_blank_ink68() -> Result<()> {
    for &(id, title, steps) in INK_STEPS {
        let intro = if id.starts_with("flow_") {
            [
                STREAM_BASE,
                LANTERNS[0].2,
                STREAMS.iter().find(|s| s.0 == "flow67").unwrap().2,
            ]
            .concat()
        } else {
            vec!["骨架"]
        };
        exercise(id, title, &[&intro[..], steps].concat())?;
    }
    Ok(())
}

#[test]
fn ink68_reopen_and_edit_without_baking() -> Result<()> {
    for &(id, _, _) in INK_STEPS {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        assert_eq!(r.app.tick, mirror_preview(id).unwrap());
        r.click("视图");
        r.click("骨架");
        r.draw(vec![]);
        assert!(!r.app.dirty());
        assert!(source_bytes(&r.app.doc)? == src);
        if let Some((step, target)) = match id {
            "flow_b" => Some(("灯影避让", "flow_c")),
            "trace68" => Some(("回锋交错", "cross68")),
            "solo68" => Some(("双鱼回转", "koi68")),
            _ => None,
        } {
            r.click(step);
            let expected: Value = serde_json::from_slice(flow::builtin_bytes(target)?)?;
            assert_eq!(r.app.doc["emitters"], expected["emitters"]);
            let changed = source_bytes(&r.app.doc)?;
            assert!(changed != src);
            r.app.history(true);
            assert!(source_bytes(&r.app.doc)? == src);
            r.app.history(false);
            assert!(source_bytes(&r.app.doc)? == changed);
        }
    }
    Ok(())
}

const BRUSH_STEPS: &[(&str, &str, &[&str])] = &[
    (
        "dian69",
        "墨境 · 点睛",
        &["落墨入水", "聚墨成鲤", "金线游背", "朱砂点睛", "绡尾随波"],
    ),
    (
        "bai69",
        "墨境 · 留白",
        &["落墨入水", "略写鱼身", "疏写留白"],
    ),
    ("koi_a", "游鱼 · 原版", &[]),
    ("koi_b", "游鱼 · 局部收笔", &["游鱼收笔"]),
    ("koi_c", "游鱼 · 轮廓保真", &["游鱼收笔", "护住鳍线"]),
    ("red69", "一点朱砂", &["落笔起势", "一点着红"]),
    ("tri69", "一笔三色", &["落笔起势", "长锋入纸", "蘸墨三色"]),
    ("mist69", "墨散成烟", &["点起星火", "墨烟起势", "虚实晕染"]),
    (
        "moon69",
        "逐流 · 护月",
        &["收拢灯影", "灯影避让", "月满如初"],
    ),
];

#[test]
fn gui_only_from_blank_brush69() -> Result<()> {
    for &(id, title, steps) in BRUSH_STEPS {
        let mut intro = vec!["骨架"];
        if id == "moon69" {
            intro = [
                STREAM_BASE,
                LANTERNS[0].2,
                STREAMS.iter().find(|s| s.0 == "flow67").unwrap().2,
            ]
            .concat();
        } else if id.starts_with("koi_") {
            intro.extend_from_slice(INK_STEPS[1].2);
        }
        intro.extend_from_slice(steps);
        exercise(id, title, &intro)?;
    }
    Ok(())
}

#[test]
fn brush69_sources_reopen_and_undo_without_mutating_old_projects() -> Result<()> {
    for &(id, _, _) in BRUSH_STEPS {
        let src = flow::builtin_bytes(id)?;
        let mut r = motion41_session(src)?;
        assert_eq!(r.app.tick, mirror_preview(id).unwrap());
        r.click("视图");
        r.click("骨架");
        r.draw(vec![]);
        ensure!(
            !r.app.dirty() && source_bytes(&r.app.doc)? == src,
            "打开 {id} 意外修改了文档"
        );
        if let Some((label, to)) = match id {
            "koi_a" => Some(("游鱼收笔", "koi_b")),
            "koi_b" => Some(("护住鳍线", "koi_c")),
            _ => None,
        } {
            r.click(label);
            let expected: Value = serde_json::from_slice(flow::builtin_bytes(to)?)?;
            assert_eq!(r.app.doc["vision"], expected["vision"]);
            let changed = source_bytes(&r.app.doc)?;
            ensure!(changed != src);
            r.app.history(true);
            ensure!(source_bytes(&r.app.doc)? == src);
            r.app.history(false);
            ensure!(source_bytes(&r.app.doc)? == changed);
        }
    }
    Ok(())
}

const PEN_LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "lan70",
        "墨境 · 幽兰",
        &["幽兰起势", "抽叶", "引茎", "兰花五瓣", "花心点金"],
    ),
    ("ye70", "墨境 · 一叶", &["一叶起势", "清风拂叶"]),
    ("dian_a", "点睛 · 原版", &[]),
    ("dian_b", "点睛 · 笔触造型", &["以笔写鲤"]),
    ("dian_c", "点睛 · 动态书写", &["以笔写鲤", "游笔成形"]),
    ("line70", "一笔成线", &["一笔起线"]),
    ("press70", "提按有致", &["一笔起线", "提按收锋"]),
    ("light70", "落笔生辉", &["一笔起线", "提按收锋", "笔尖流光"]),
];
#[test]
fn gui_only_from_blank_pen70() -> Result<()> {
    for &(id, label, steps) in PEN_LESSONS {
        let mut recipe = vec![];
        if id.starts_with("dian_") {
            recipe.push("骨架");
            recipe.extend_from_slice(BRUSH_STEPS[0].2);
        }
        if !steps.is_empty() {
            recipe.extend(["形状", "书写笔"]);
            recipe.extend_from_slice(steps);
        }
        exercise(id, label, &recipe)?;
    }
    Ok(())
}

#[test]
fn pen70_save_recall_and_replace_only_the_project_brush() -> Result<()> {
    let dir = test_directory("ink-project")?;
    fs::create_dir_all(dir.join("src/demo"))?;
    fs::write(
        dir.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        dir.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut r = motion41_session(flow::builtin_bytes("press70")?)?;
    r.app.connect(&dir)?;
    r.app.workspace.visible = false;
    r.app.open_pen();
    r.click("书写笔画笔库");
    r.type_text("画笔 ID", "sample");
    r.click("另存新画笔");
    let path = dir.join("content/mcfx-pens/sample.pen.json");
    let saved = fs::read(&path)?;
    assert!(!r.app.dirty());
    let original = r.app.doc["emitters"][0]["source"]["settings"].clone();
    let mut expected = original.clone();
    expected["style"] = serde_json::from_slice::<Value>(&saved)?["style"].clone();
    let preset = pen_assets::presets().remove(0).0;
    r.click(&preset);
    assert_ne!(
        r.app.doc["emitters"][0]["source"]["settings"]["style"],
        original["style"]
    );
    r.click("应用画笔 sample");
    let recalled = &r.app.doc["emitters"][0]["source"]["settings"];
    for key in ["write", "points", "count", "smooth"] {
        assert_eq!(recalled[key], expected[key]);
    }
    let typed =
        |v: &Value| serde_json::from_value::<mcfx::effect::stroke::Style>(v["style"].clone());
    assert_eq!(typed(recalled)?, typed(&expected)?);
    r.click(&preset);
    r.click("更新画笔");
    assert_eq!(fs::read(&path)?, saved);
    let snapshot = source_bytes(&r.app.doc)?;
    r.click("确认更新");
    assert_ne!(fs::read(&path)?, saved);
    assert!(source_bytes(&r.app.doc)? == snapshot);
    assert!(
        flow::builtin_bytes("press70")?
            == fs::read(
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../examples/press70.mcfx.json")
            )?
    );
    fs::remove_dir_all(dir)?;
    Ok(())
}

const CLOUD_LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "xing71",
        "墨境 · 行云",
        &["行云起势", "卷云头", "舒云尾", "描金"],
    ),
    ("lv71", "墨境 · 一缕", &["一缕起势"]),
    ("lan_a", "幽兰 · 原版", &[]),
    ("lan_b", "幽兰 · 连笔", &["幽兰连笔"]),
    ("lan_c", "幽兰 · 凝墨", &["幽兰凝墨"]),
    ("join71", "连点成线", &["一笔起线", "连点成线"]),
    ("gap71", "疏密有间", &["一笔起线", "疏密有间"]),
    (
        "edge71",
        "动中留锋",
        &["一笔起线", "提按收锋", "笔尖流光", "动中留锋"],
    ),
    ("rush_b", "点睛 · 交错", &["鱼尾交错"]),
    ("rush_c", "点睛 · 运动补偿", &["运动补偿"]),
];

#[test]
fn gui_only_from_blank_cloud71() -> Result<()> {
    for &(id, label, steps) in CLOUD_LESSONS {
        let mut recipe = vec![];
        if id.starts_with("rush_") {
            recipe.push("骨架");
            recipe.extend_from_slice(BRUSH_STEPS[0].2);
        }
        recipe.extend(["形状", "书写笔"]);
        if id.starts_with("lan_") {
            recipe.extend_from_slice(PEN_LESSONS[0].2);
        }
        if id.starts_with("rush_") {
            recipe.extend_from_slice(PEN_LESSONS[4].2);
        }
        recipe.extend_from_slice(steps);
        exercise(id, label, &recipe)?;
    }
    Ok(())
}

#[test]
fn continuity71_fixed_reference_does_not_edit_the_current_drawing() -> Result<()> {
    let mut r = motion41_session(flow::builtin_bytes("lan_c")?)?;
    let original = r.app.doc.clone();
    r.app.tick = 212;
    r.app.start_render(&r.ctx);
    r.app.running = false;
    r.click("笔迹检查");
    r.click("固定对照");
    r.draw(vec![]);
    let panel = &r.app.render.as_ref().unwrap().continuity;
    assert!(panel.open && panel.compare);
    assert_eq!(r.app.doc, original);
    r.click("固定对照");
    r.click("笔迹检查");
    assert!(!r.app.render.as_ref().unwrap().continuity.open);
    assert_eq!(r.app.doc, original);
    Ok(())
}

const SWIFT_LESSONS: &[(&str, &str, &[&str])] = &[
    (
        "yan72",
        "墨境 · 燕回",
        &["燕回起笔", "舒展双翼", "燕尾分岔", "翎上描金", "掠水回旋"],
    ),
    (
        "lue72",
        "墨境 · 一掠",
        &["一掠起笔", "舒展双翼", "燕尾分岔", "掠水回旋"],
    ),
    ("dash72", "一线疾行", &["一笔起线", "一线疾行"]),
    ("flick72", "摆尾留锋", &["一笔起线", "摆尾留锋"]),
    ("pace72", "缓急相济", &["一笔起线", "缓急相济"]),
    ("swift_a", "点睛 · 原排程", &[]),
    ("swift_b", "点睛 · 匀时", &["鱼尾匀时"]),
    ("swift_c", "点睛 · 随势", &["鱼尾随势"]),
    ("swift_d", "点睛 · 四点保底", &["鱼尾随势", "四点保底"]),
];
#[test]
fn gui_only_from_blank_swift72() -> Result<()> {
    for &(id, label, steps) in SWIFT_LESSONS {
        let mut recipe = vec![];
        if id.starts_with("swift_") {
            recipe.push("骨架");
            recipe.extend_from_slice(BRUSH_STEPS[0].2);
        }
        recipe.extend(["形状", "书写笔"]);
        if id.starts_with("swift_") {
            recipe.extend_from_slice(PEN_LESSONS[4].2);
            recipe.push("运动补偿");
        }
        recipe.extend_from_slice(steps);
        exercise(id, label, &recipe)?;
    }
    Ok(())
}
