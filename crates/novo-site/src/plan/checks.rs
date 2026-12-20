//! Plan checks `SPLAN-xx` (design `docs/design/site-plan.md` section 4). Pure functions over
//! the site and its plan geometry; the application turns the findings into Problems.
//!
//! | Code | Severity | Finds |
//! | --- | --- | --- |
//! | SPLAN-04 | warning | machines overlapping, or outside the outline of their area |
//! | SPLAN-05 | warning | a link with no tray route (length is the straight rectilinear distance) |
//! | SPLAN-06 | warning | a tray over its fill limit |
//! | SPLAN-07 | warning | power and signal in one tray without a divider |
//! | SPLAN-08 | warning | an aisle narrower than the minimum between two machines |
//! | SPLAN-11 | info | supply values that are typical or estimated, not entered |
//! | SPLAN-21 | error | a cycle in the interlock links |
//!
//! Limits (fill, aisle) are planning values set in [`PlanSettings`](super::PlanSettings). None of
//! these rests on a standard; they are design practice and say so in `basis`.

use std::collections::{BTreeMap, BTreeSet};

use super::PlanData;
use super::route::{Routed, route_all};
use crate::model::{Finding, InstanceId, LinkKind, Rect, Severity, Site};

const PRACTICE: &str = "Design practice with planning values, not a norm limit";

fn find(code: &'static str, severity: Severity, message: String) -> Finding {
    Finding {
        code,
        severity,
        message,
        basis: PRACTICE,
    }
}

/// Runs every plan check.
pub fn run(site: &Site, plan: &PlanData) -> Vec<Finding> {
    let routed = route_all(site, plan);
    let mut out = Vec::new();
    placement(site, &mut out);
    aisles(site, plan, &mut out);
    routing(site, plan, &routed, &mut out);
    supply(site, &mut out);
    interlock_cycle(site, &mut out);
    out
}

fn name(site: &Site, id: InstanceId) -> String {
    site.instances
        .get(&id)
        .map_or_else(|| id.to_string(), |i| i.name.clone())
}

/// SPLAN-04.
pub fn placement(site: &Site, out: &mut Vec<Finding>) {
    let list: Vec<_> = site.instances.values().collect();
    for (i, a) in list.iter().enumerate() {
        for b in &list[i + 1..] {
            if a.footprint().overlaps(&b.footprint()) {
                out.push(find(
                    "SPLAN-04",
                    Severity::Warning,
                    format!("{} and {} overlap on the site plan", a.name, b.name),
                ));
            }
        }
        if let Some(area) = a.area.and_then(|id| site.areas.get(&id))
            && let Some(outline) = area.outline
            && !outline.contains(&a.footprint())
        {
            out.push(find(
                "SPLAN-04",
                Severity::Warning,
                format!(
                    "{} is not inside the outline of its area +{}",
                    a.name, area.code
                ),
            ));
        }
    }
}

/// Gap along one axis between two spans, with the length they share on the other axis.
fn gap(a: &Rect, b: &Rect) -> Option<f64> {
    let overlap_y = a.y.max(b.y) < (a.y + a.h).min(b.y + b.h);
    let overlap_x = a.x.max(b.x) < (a.x + a.w).min(b.x + b.w);
    if overlap_y && !overlap_x {
        Some((b.x - (a.x + a.w)).max(a.x - (b.x + b.w)))
    } else if overlap_x && !overlap_y {
        Some((b.y - (a.y + a.h)).max(a.y - (b.y + b.h)))
    } else {
        None
    }
}

/// SPLAN-08.
pub fn aisles(site: &Site, plan: &PlanData, out: &mut Vec<Finding>) {
    let list: Vec<_> = site.instances.values().collect();
    for (i, a) in list.iter().enumerate() {
        for b in &list[i + 1..] {
            if let Some(g) = gap(&a.footprint(), &b.footprint())
                && g > 0.0
                && g < plan.settings.min_aisle_mm
            {
                out.push(find(
                    "SPLAN-08",
                    Severity::Warning,
                    format!(
                        "The aisle between {} and {} is {:.0} mm, below the planning minimum of {:.0} mm",
                        a.name, b.name, g, plan.settings.min_aisle_mm
                    ),
                ));
            }
        }
    }
}

/// SPLAN-05, SPLAN-06 and SPLAN-07.
pub fn routing(site: &Site, plan: &PlanData, routed: &Routed, out: &mut Vec<Finding>) {
    for (id, route) in &routed.routes {
        if route.straight
            && let Some(link) = site.links.get(id)
        {
            out.push(find(
                "SPLAN-05",
                Severity::Warning,
                format!(
                    "The {:?} link {} to {} has no tray route; its length of {:.1} m is the straight distance",
                    link.kind,
                    name(site, link.from.instance),
                    name(site, link.to.instance),
                    route.length_m
                ),
            ));
        }
    }
    for (id, tray) in &plan.trays {
        let fill = routed.fill(plan, *id);
        if fill > plan.settings.fill_limit {
            out.push(find(
                "SPLAN-06",
                Severity::Warning,
                format!(
                    "{} is {:.0} % full, above the limit of {:.0} %",
                    tray.name,
                    fill * 100.0,
                    plan.settings.fill_limit * 100.0
                ),
            ));
        }
        if !tray.divider
            && let Some(kinds) = routed.kinds.get(id)
            && kinds.contains(&LinkKind::Power)
            && kinds.contains(&LinkKind::Signal)
        {
            out.push(find(
                "SPLAN-07",
                Severity::Warning,
                format!(
                    "{} carries power and signal links without a divider; see the EMC rules",
                    tray.name
                ),
            ));
        }
    }
}

/// SPLAN-11.
pub fn supply(site: &Site, out: &mut Vec<Finding>) {
    let s = &site.supply;
    let mut assumed = Vec::new();
    if s.voltage_v.basis.is_assumed() {
        assumed.push("voltage");
    }
    if s.frequency_hz.basis.is_assumed() {
        assumed.push("frequency");
    }
    if s.short_circuit_ka.basis.is_assumed() {
        assumed.push("short-circuit current");
    }
    if !assumed.is_empty() {
        out.push(find(
            "SPLAN-11",
            Severity::Info,
            format!(
                "The supply {} are typical or estimated values, not entered; results that use them are estimates",
                assumed.join(", ")
            ),
        ));
    }
}

/// SPLAN-21: a cycle among the interlock links (taken in the order they were drawn, from to to).
pub fn interlock_cycle(site: &Site, out: &mut Vec<Finding>) {
    let mut next: BTreeMap<InstanceId, Vec<InstanceId>> = BTreeMap::new();
    for l in site
        .links
        .values()
        .filter(|l| l.kind == LinkKind::Interlock)
    {
        next.entry(l.from.instance).or_default().push(l.to.instance);
    }
    let mut done: BTreeSet<InstanceId> = BTreeSet::new();
    for &start in next.keys() {
        let mut stack: Vec<InstanceId> = Vec::new();
        if let Some(cycle) = dfs(start, &next, &mut stack, &mut done) {
            let names: Vec<String> = cycle.iter().map(|i| name(site, *i)).collect();
            out.push(find(
                "SPLAN-21",
                Severity::Error,
                format!(
                    "The interlocks form a cycle: {}; no machine in it can start first",
                    names.join(" -> ")
                ),
            ));
            return;
        }
    }
}

fn dfs(
    n: InstanceId,
    next: &BTreeMap<InstanceId, Vec<InstanceId>>,
    stack: &mut Vec<InstanceId>,
    done: &mut BTreeSet<InstanceId>,
) -> Option<Vec<InstanceId>> {
    if let Some(pos) = stack.iter().position(|s| *s == n) {
        let mut c = stack[pos..].to_vec();
        c.push(n);
        return Some(c);
    }
    if done.contains(&n) {
        return None;
    }
    stack.push(n);
    for &m in next.get(&n).into_iter().flatten() {
        if let Some(c) = dfs(m, next, stack, done) {
            return Some(c);
        }
    }
    stack.pop();
    done.insert(n);
    None
}
