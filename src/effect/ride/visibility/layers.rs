//! Attribute a contact before any optional isolated re-render. All projections
//! read the complete composition; hiding other layers would change admission.
use super::*;

#[derive(Clone, Debug, Serialize)]
pub struct Layer {
    pub event: String,
    pub target: String,
    pub key: String,
    pub assigned: u32,
    pub reason: String,
    pub views: Vec<View>,
}

pub fn inspect(effect: &Effect, req: &Request) -> Result<Vec<Layer>> {
    let w = windows_for_effect(effect, req)?;
    let plan = &effect.ride_plan;
    let group = plan.clips.iter().find(|c| c.events.contains(&w.event));
    let events = group.map_or(std::slice::from_ref(&w.event), |c| c.events.as_slice());
    let mut layers = Vec::new();
    for event in events {
        let Some(hit) = plan
            .instances
            .iter()
            .find(|x| x.event == *event && x.key == w.key)
        else {
            continue;
        };
        let views = if hit.active {
            ensure!(
                hit.contact.tick == w.contact && hit.occurrence == w.occurrence,
                "片段各层触点不同"
            );
            let mut local = w.clone();
            local.event.clone_from(event);
            local.target.clone_from(&hit.target);
            local.start = hit.start;
            projection::views(effect, &local, &hit.target)?
        } else {
            vec![]
        };
        layers.push(Layer {
            event: event.clone(),
            target: hit.target.clone(),
            key: hit.key.clone(),
            assigned: hit.assigned,
            reason: hit.reason.clone(),
            views,
        });
    }
    Ok(layers)
}
