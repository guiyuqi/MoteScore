//! Clip handles follow the contact in world space. Size and angle grips are
//! deliberately separated in screen space even for a nearly edge-on ripple.
use super::super::clips;
use super::*;
use mcfx::effect::{
    contact::independent::InstanceEdit,
    ride::{Instance, clip::Clip},
};
fn center(plan: &Plan, hit: &Instance, clip: &Clip, offset: Point) -> Point {
    let delta = plan
        .report_map_at(&hit.event, hit.contact.tick)
        .vector(plus(clip.transform.offset, offset));
    plus(hit.contact.position, delta)
}
fn handles(
    app: &Studio,
    hit: &Instance,
    i: usize,
    c: &Clip,
    camera: Camera,
    rect: Rect,
    draft: Option<&Edit>,
) -> (Vec<Handle>, InstanceEdit) {
    let edit = if let Some(Edit::ClipInstance { edit, .. }) = draft
        && edit.key == hit.key
    {
        edit.clone()
    } else {
        clips::entry(c, &hit.key)
    };
    let origin = center(&app.effect.ride_plan, hit, c, edit.transform.offset);
    let mut out = vec![Handle {
        at: origin,
        tick: hit.contact.tick,
        grip: Grip::Clip(i),
    }];
    if hit.key == app.ride.instance {
        let scale = f64::from(screen(camera, rect, origin).1.max(0.1));
        let shift = |d: Vec2| plus(origin, camera.plane(d).map(|s| f64::from(s) / scale));
        let radius = (edit.transform.scale as f32 * 42.).clamp(25., 90.);
        out.push(Handle {
            at: shift(Vec2::new(radius, 0.)),
            tick: hit.contact.tick,
            grip: Grip::ClipScale(i),
        });
        let a = (edit.transform.angle as f32).to_radians() - std::f32::consts::FRAC_PI_2;
        out.push(Handle {
            at: shift(Vec2::angled(a) * (radius + 27.)),
            tick: hit.contact.tick,
            grip: Grip::ClipAngle(i),
        });
        for (row, (j, param)) in c
            .params
            .iter()
            .enumerate()
            .filter(|(_, p)| p.handle && p.exposed)
            .enumerate()
        {
            let value = if let Some(Edit::SetParameter {
                param: id,
                value: Some(v),
                ..
            }) = draft
                && *id == param.id
            {
                *v
            } else {
                hit.motion
                    .values
                    .get(&param.id)
                    .copied()
                    .unwrap_or(param.value)
            };
            let u = ((value - param.min) / (param.max - param.min)).clamp(0., 1.) as f32;
            out.push(Handle {
                at: shift(Vec2::new(-36. - u * 88., -30. - row as f32 * 20.)),
                tick: hit.contact.tick,
                grip: Grip::Driver(i, j),
            });
        }
    }
    (out, edit)
}
pub(super) fn grips(
    app: &Studio,
    c: &Clip,
    cue: &Response,
    camera: Camera,
    rect: Rect,
) -> Vec<Handle> {
    app.effect
        .ride_plan
        .instances
        .iter()
        .enumerate()
        .filter(|(_, h)| h.event == cue.id && !c.detached.contains(&h.key))
        .flat_map(|(i, h)| handles(app, h, i, c, camera, rect, None).0)
        .collect()
}
pub(super) fn change(
    app: &Studio,
    d: &Drag,
    index: usize,
    world: Point,
    px: Vec2,
    snap: bool,
) -> Option<Edit> {
    let clip = app.current_clip()?;
    let h = app.effect.ride_plan.instances.get(index)?;
    let mut edit = clips::entry(&clip, &h.key);
    let tf = &mut edit.transform;
    match d.handle.grip {
        Grip::Driver(_, j) => {
            let param = clip.params.get(j)?;
            let v = h
                .motion
                .values
                .get(&param.id)
                .copied()
                .unwrap_or(param.value);
            let mut u = (v - param.min) / (param.max - param.min) - f64::from(px.x) / 88.;
            if snap {
                u = (u * 20.).round() / 20.;
            }
            return Some(Edit::SetParameter {
                id: clip.id,
                param: param.id.clone(),
                key: Some(h.key.clone()),
                value: Some((param.min + u * (param.max - param.min)).clamp(param.min, param.max)),
            });
        }
        Grip::Clip(_) => {
            let delta = std::array::from_fn(|i| world[i] - h.contact.position[i]);
            let local = app
                .effect
                .ride_plan
                .report_map_at(&h.event, h.contact.tick)
                .local_vector(delta)?;
            tf.offset =
                std::array::from_fn(|i| (local[i] - clip.transform.offset[i]).clamp(-16., 16.));
        }
        Grip::ClipScale(_) => {
            let scale = (tf.scale + f64::from(px.x) / 42.).clamp(0.01, 16.);
            tf.scale = if snap {
                ((scale * 10.).round() / 10.).max(0.1)
            } else {
                scale
            };
        }
        Grip::ClipAngle(_) => {
            let center = screen(
                d.camera,
                d.rect,
                center(&app.effect.ride_plan, h, &clip, tf.offset),
            )
            .0;
            let before = d.mouse - center;
            let after = before + px;
            if after.length() < 8. {
                return None;
            }
            let (u, v) = (before.angle(), after.angle());
            let rotate = (v - u + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            let angle = tf.angle + f64::from(rotate.to_degrees());
            tf.angle = if snap {
                (angle / 15.).round() * 15.
            } else {
                angle
            }
            .clamp(-1080., 1080.);
        }
        _ => return None,
    }
    Some(Edit::ClipInstance { id: clip.id, edit })
}
pub(super) fn pick(app: &mut Studio, camera: Camera, rect: Rect, p: Pos2) -> bool {
    let Some(clip) = app.current_clip() else {
        return false;
    };
    if app.effect.counts.peak > 4096 {
        return false;
    }
    let plan = &app.effect.ride_plan;
    let mut best = 9.;
    let mut target = None;
    // Follow the same row mask as the export, including overlapping instances.
    for t in (app.tick.saturating_sub(5)..=app.tick).rev() {
        let Ok(rows) = app.effect.frame(t) else {
            continue;
        };
        for point in rows {
            let dist = screen(camera, rect, point.position).0.distance(p);
            if dist >= best {
                continue;
            }
            if let Some(hit) = plan.instances.iter().find(|h| {
                h.active
                    && h.target == point.emitter
                    && clip.events.contains(&h.event)
                    && plan.owns(&h.event, h.occurrence, t, point.index)
            }) {
                target = Some(hit);
                best = dist;
            }
        }
    }
    if let Some(h) = target {
        app.ride.instance = h.key.clone();
        app.ride.cue = app.doc["responses"]
            .as_array()
            .unwrap()
            .iter()
            .position(|r| r["id"] == h.event)
            .unwrap();
        app.running = false;
        return true;
    }
    false
}
pub(super) fn draw(
    app: &Studio,
    cue: &Response,
    draw: &Painter,
    rect: Rect,
    draft: Option<&Edit>,
    camera: Camera,
) {
    let Some(clip) = app.current_clip() else {
        return;
    };
    let plan = &app.effect.ride_plan;
    let hits = plan
        .instances
        .iter()
        .enumerate()
        .filter(|(_, h)| h.event == cue.id && !clip.detached.contains(&h.key))
        .collect::<Vec<_>>();
    let current = hits.iter().position(|(_, h)| h.key == app.ride.instance);
    let project = |a| screen(camera, rect, a).0;
    for (j, &(index, h)) in hits.iter().enumerate() {
        let (points, edit) = handles(app, h, index, &clip, camera, rect, draft);
        let chosen = Some(j) == current;
        let color = if !h.active || h.clipped || h.assigned < h.limit {
            Color32::from_rgb(255, 129, 93)
        } else if chosen {
            AMBER
        } else {
            MINT
        };
        let center = project(points[0].at);
        draw.line_segment([center, project(h.contact.position)], (1., color));
        circle(draw, center, color, chosen);
        if chosen {
            let outer = project(points[1].at);
            let direction = project(points[2].at);
            draw.circle_stroke(
                center,
                center.distance(outer),
                (1., color.gamma_multiply(0.55)),
            );
            draw.line_segment([center, outer], (1., color));
            circle(draw, outer, color, false);
            draw.line_segment([center, direction], (1., BLUE));
            circle(draw, direction, BLUE, false);
            for handle in points.iter().skip(3) {
                let Grip::Driver(_, k) = handle.grip else {
                    continue;
                };
                let param = &clip.params[k];
                let pt = project(handle.at);
                let value = if let Some(Edit::SetParameter {
                    param: id,
                    value: Some(v),
                    ..
                }) = draft
                    && *id == param.id
                {
                    *v
                } else {
                    h.motion
                        .values
                        .get(&param.id)
                        .copied()
                        .unwrap_or(param.value)
                };
                draw.line_segment(
                    [
                        Pos2::new(center.x - 124., pt.y),
                        Pos2::new(center.x - 36., pt.y),
                    ],
                    (1., MINT),
                );
                draw.rect_filled(Rect::from_center_size(pt, Vec2::splat(9.)), 2., MINT);
                note(
                    draw,
                    Pos2::new(center.x - 133., pt.y - 17.),
                    &format!(
                        "{} {:.2}",
                        if param.label.is_empty() {
                            &param.id
                        } else {
                            &param.label
                        },
                        value
                    ),
                    MINT,
                );
            }
            if rect.contains(center) {
                note(
                    draw,
                    center + Vec2::new(-32., 18.),
                    &format!(
                        "#{} · {:.2}× · {:.0}°",
                        h.occurrence, edit.transform.scale, edit.transform.angle
                    ),
                    color,
                );
            }
        } else if !app.running
            && app.effect.counts.peak <= 2048
            && current.is_some_and(|i| i.abs_diff(j) == 1)
        {
            // Dim neighbouring outlines sampled at their own +9 t, not a
            // claim that their vanilla particles are still alive.
            let t = h.start.saturating_add(9);
            if t < app.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32
                && let Ok(frame) = app.effect.frame(t)
            {
                for grain in frame
                    .iter()
                    .filter(|s| {
                        s.emitter == h.target && plan.owns(&h.event, h.occurrence, t, s.index)
                    })
                    .take(192)
                {
                    draw.circle_stroke(
                        project(grain.position),
                        2.,
                        (1., MINT.gamma_multiply(0.35)),
                    );
                }
            }
        }
    }
}
