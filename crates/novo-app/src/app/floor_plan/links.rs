//! The two ways between the board drawing and the floor plan, shown in the
//! Inspector: a breaker lists the points it feeds, a point names its breaker.

use novo_checks::plan::{self, route};
use novo_core::{DeviceId, Project, SymbolId, SymbolRole};
use novo_xref::Place;

/// A place to go to and what is there.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct Link {
    pub place: Place,
    pub text: String,
}

/// What the floor plans say about one device.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::app) struct PlanLinks {
    /// The breakers that feed this device's points.
    pub fed_by: Vec<Link>,
    /// The points this breaker feeds.
    pub feeds: Vec<Link>,
    /// The cable of this breaker's circuit, when a route says so.
    pub cable: Option<String>,
}

impl PlanLinks {
    pub(in crate::app) fn is_empty(&self) -> bool {
        self.fed_by.is_empty() && self.feeds.is_empty() && self.cable.is_none()
    }
}

pub(in crate::app) fn plan_links(project: &Project, device: DeviceId) -> PlanLinks {
    let mut links = PlanLinks::default();
    let mut points: Vec<(String, SymbolId, Option<DeviceId>)> = plan::points(project, None)
        .map(|s| {
            let own = match s.role {
                SymbolRole::Device { device, .. } => project.device(device),
                _ => None,
            };
            let tag = own.map_or_else(String::new, |d| d.tag.to_string());
            (tag, s.id, plan::circuit_of(project, s))
        })
        .collect();
    points.sort_by_cached_key(|p| (plan::natural(&p.0), p.1));
    for (tag, id, circuit) in points {
        let Some(symbol) = project.symbol(id) else {
            continue;
        };
        let page = project.page(symbol.page).map_or_else(String::new, |p| {
            format!("page {} {}", p.name, p.title).trim_end().to_owned()
        });
        if circuit == Some(device) {
            links.feeds.push(Link {
                place: Place {
                    page: symbol.page,
                    symbol: Some(id),
                },
                text: format!("{}, {page}", tag.trim_start_matches('-')),
            });
        }
        if symbol.device() == Some(device)
            && let Some(feeder) = circuit.and_then(|c| breaker(project, c))
            && !links.fed_by.contains(&feeder)
        {
            links.fed_by.push(feeder);
        }
    }
    if let Some(run) = route::runs(project).get(&device)
        && run.drawn_m > 0.0
    {
        let far = run.farthest_m.map_or_else(
            || "not connected to the board".to_owned(),
            |m| format!("{m:.1} m to the farthest point"),
        );
        links.cable = Some(format!("Cable {:.1} m, {far} (estimate)", run.total_m));
    }
    links
}

/// Where a breaker is drawn on the board drawing, and its name.
fn breaker(project: &Project, device: DeviceId) -> Option<Link> {
    let d = project.device(device)?;
    let symbol = project
        .symbols()
        .filter(|s| s.device() == Some(device))
        .min_by_key(|s| {
            let main = matches!(s.role, SymbolRole::Device { main: true, .. });
            (!main, s.id)
        })?;
    let tag = d.tag.to_string();
    Some(Link {
        place: Place {
            page: symbol.page,
            symbol: Some(symbol.id),
        },
        text: format!("{} {}", tag.trim_start_matches('-'), d.description)
            .trim_end()
            .to_owned(),
    })
}
