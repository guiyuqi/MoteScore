use super::*;

pub const IDS: [&str; 6] = ["frost", "split", "jump", "blade", "seed", "ripple"];
pub const NAMES: [&str; 6] = ["寒矢", "裂火", "跳雷", "回刃", "星种", "涟漪"];
fn ring(id: &str, kind: &str, radius: f64, count: u32) -> Value {
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":id,"label":id,
      "timeline":{"duration_ticks":7,"loop":false},
      "emitters":[{"id":"wave","label":"扩散","source":{"type":"generator","kind":kind,"settings":{
          "count":{"const":count},"radius":{"keyframes":[{"tick":0,"value":0.17,"easing":"linear"},{"tick":6,"value":radius,"easing":"step"}]}}},
        "schedule":{"type":"repeating","start_tick":0,"end_tick":7,"interval_ticks":2},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1.,0.87,0.42]},"scale":{"const":0.69}}}}]})
}
impl Asset {
    pub fn starter() -> Self {
        Self {
            label: "扩散环".into(),
            source: Content::Pattern {
                document: ring("wave", "ring", 1.65, 14),
            },
            links: vec![],
        }
    }
    pub fn bolt(seek: Seek) -> Self {
        Self {
            label: "飞星".into(),
            source: Content::Bolt {
                speed: 0.8,
                ticks: 16,
                seek,
            },
            links: vec![],
        }
    }
}
fn link(on: Event, id: &str) -> Link {
    Link {
        inherit_color: true,
        ..Link::new(on, id)
    }
}
impl Flight {
    pub fn chain_demo(k: usize) -> Self {
        let mut d = Self::preset(0);
        d.interval = 60;
        d.id = IDS[k].into();
        d.label = NAMES[k].into();
        let s = &mut d.shots[0];
        s.label = d.label.clone();
        s.accel = 0.;
        s.speed = 0.8;
        s.ticks = 18;
        s.targets[0].from[2] = 7.;
        s.targets[0].to[2] = 7.;
        s.color = [
            [0.24, 0.85, 1.],
            [1., 0.32, 0.05],
            [0.92, 0.72, 1.],
            [0.13, 1., 0.71],
            [1., 0.7, 0.15],
            [0.34, 0.5, 1.],
        ][k];
        let lib = &mut d.chain.assets;
        match k {
            0 => {
                lib.insert(
                    "ice".into(),
                    Asset {
                        label: "薄冰".into(),
                        ..Asset::starter()
                    },
                );
                s.links.push(Link {
                    anchor: Anchor::Target,
                    ..link(Event::Hit, "ice")
                });
            }
            1 => {
                s.targets.clear();
                s.wall = Some(8.);
                let mut spark = Asset::bolt(Seek::Forward);
                spark.label = "火屑".into();
                spark.source = Content::Bolt {
                    ticks: 6,
                    speed: 0.52,
                    seek: Seek::Forward,
                };
                spark.links.push(Link {
                    scale: 0.28,
                    ..link(Event::End, "ember")
                });
                lib.insert("spark".into(), spark);
                lib.insert(
                    "ember".into(),
                    Asset {
                        label: "余火".into(),
                        source: Content::Pattern {
                            document: ring("ember", "sphere", 1.2, 6),
                        },
                        links: vec![],
                    },
                );
                for (yaw, pitch) in [(-35., -6.), (0., -32.), (35., -6.)] {
                    s.links.push(Link {
                        facing: Facing::Normal,
                        yaw,
                        pitch,
                        ..link(Event::Block, "spark")
                    });
                }
            }
            2 => {
                for p in [[1.5, 1.5, 9.], [-0.8, 1.2, 10.8]] {
                    s.targets.push(Target {
                        from: p,
                        to: p,
                        travel: 1,
                    });
                }
                let mut jump = Asset::bolt(Seek::Next);
                jump.label = "二跳".into();
                jump.links.push(Link {
                    scale: 0.58,
                    ..link(Event::Hit, "flash")
                });
                lib.insert("echo".into(), jump.clone());
                jump.label = "一跳".into();
                jump.links.push(Link {
                    delay: 1,
                    ..link(Event::Hit, "echo")
                });
                lib.insert("jump".into(), jump);
                lib.insert(
                    "flash".into(),
                    Asset {
                        label: "电花".into(),
                        ..Asset::starter()
                    },
                );
                s.links.push(link(Event::Hit, "jump"));
            }
            3 => {
                let mut blade = Asset::bolt(Seek::Caster);
                blade.label = "折返".into();
                blade.links.push(Link {
                    anchor: Anchor::Caster,
                    scale: 0.56,
                    ..link(Event::Hit, "catch")
                });
                lib.insert("return".into(), blade);
                lib.insert(
                    "catch".into(),
                    Asset {
                        label: "收刃".into(),
                        ..Asset::starter()
                    },
                );
                s.links.push(Link {
                    delay: 2,
                    inherit_speed: true,
                    ..link(Event::Hit, "return")
                });
            }
            4 => {
                let document = json!({"format":"mc-particle-scene","schema_version":1,"minecraft_version":"1.21.8",
                    "id":"bloom","label":"星种 · 绽放","duration_ticks":10,"loop":false,
                    "clips":[{"effect":"crown","label":"光冠","lane":1,"start":0,"length":7},
                    {"effect":"core","label":"星核","lane":2,"start":3,"length":7,"offset":[0.,0.48,0.]}]});
                let patterns = BTreeMap::from([
                    ("crown".into(), ring("crown", "ring", 1.8, 16)),
                    ("core".into(), ring("core", "sphere", 1.1, 16)),
                ]);
                lib.insert(
                    "bloom".into(),
                    Asset {
                        label: "绽放".into(),
                        source: Content::Scene { document, patterns },
                        links: vec![],
                    },
                );
                s.links.push(Link {
                    delay: 10,
                    ..link(Event::Hit, "bloom")
                });
            }
            _ => {
                s.targets.clear();
                s.wall = None;
                s.range = 7.;
                lib.insert(
                    "pulse".into(),
                    Asset {
                        label: "水纹".into(),
                        ..Asset::starter()
                    },
                );
                s.links.push(Link {
                    repeat: 3,
                    gap: 7,
                    ..link(Event::End, "pulse")
                });
            }
        }
        d
    }
    pub fn chain_group(count: usize, stress: bool) -> Self {
        let mut d = Self::group(count, false);
        d.id = if stress {
            format!("link{count}")
        } else {
            "chain".into()
        };
        d.label = if stress {
            format!("连锁 · {count} 路耐久")
        } else {
            "实战基础特效合集Ⅳ · 连锁".into()
        };
        d.interval = 60;
        d.rounds = if stress { 8 } else { 1 };
        for (i, s) in d.shots.iter_mut().enumerate() {
            let mut part = Self::chain_demo(i % 6);
            d.chain.assets.append(&mut part.chain.assets);
            let base = s.offset;
            *s = part.shots.remove(0);
            s.offset = base;
        }
        if stress {
            d.chain.per_tick = 10;
        }
        d
    }
}
