//! Structural validation of the site model (not the engineering checks: those are the
//! site-check thread's). Finds what editing through [`Site`] cannot produce but a hand-edited
//! or older file can, and the plan problems the data model knows by itself.

use super::safety::{Finding, Severity};
use super::site::{PortKind, Site};

/// Problems in the model: dangling references, overlapping machines, machines outside their
/// area. Safety checks are `safety::check`.
pub fn validate(site: &Site) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut push = |code, severity, message: String| {
        out.push(Finding {
            code,
            severity,
            message,
            basis: "Structure of the entered model; no norm limit",
        })
    };
    for a in site.areas.values() {
        if let Some(p) = a.parent
            && !site.areas.contains_key(&p)
        {
            push(
                "SITE-01",
                Severity::Error,
                format!("Area {} has a parent that does not exist", a.name),
            );
        }
    }
    for i in site.instances.values() {
        if let Some(a) = i.area {
            match site.areas.get(&a) {
                None => push(
                    "SITE-02",
                    Severity::Error,
                    format!("{} sits in an area that does not exist", i.name),
                ),
                Some(area) => {
                    if let Some(o) = area.outline
                        && !o.contains(&i.footprint())
                    {
                        push(
                            "SITE-03",
                            Severity::Warning,
                            format!("{} reaches outside area {}", i.name, area.name),
                        );
                    }
                }
            }
        }
        if i.snapshot.stub {
            push(
                "SITE-04",
                Severity::Info,
                if i.snapshot.kit_id == "core" {
                    format!(
                        "{} is a simple stand-in machine, not a maker's product",
                        i.name
                    )
                } else {
                    format!(
                        "{} is a stand-in until the {} add-on is installed",
                        i.name, i.snapshot.kit_id
                    )
                },
            );
        }
    }
    let list: Vec<_> = site.instances.values().collect();
    for (n, a) in list.iter().enumerate() {
        for b in &list[n + 1..] {
            if a.area == b.area && a.footprint().overlaps(&b.footprint()) {
                push(
                    "SITE-05",
                    Severity::Error,
                    format!("{} and {} overlap on the plan", a.name, b.name),
                );
            }
        }
    }
    for l in site.links.values() {
        let (Ok((_, fp)), Ok((_, tp))) = (site.port(&l.from), site.port(&l.to)) else {
            push(
                "SITE-06",
                Severity::Error,
                format!("Link {} uses a port that does not exist", l.id),
            );
            continue;
        };
        if fp.kind.link_kind() != l.kind || tp.kind.link_kind() != l.kind {
            push(
                "SITE-07",
                Severity::Error,
                format!("Link {} no longer matches its port kinds", l.id),
            );
        }
    }
    // Every power, signal or process input is fed at most once is enforced on edit; here we
    // report inputs nobody feeds, since a generated machine will not run without them.
    let main_board = site
        .instances
        .values()
        .find(|i| i.fed_by_mains)
        .map(|i| i.id);
    for i in site.instances.values() {
        for p in &i.snapshot.ports {
            if matches!(p.kind, PortKind::PowerIn)
                && !site
                    .links
                    .values()
                    .any(|l| l.to.instance == i.id && l.to.port == p.id)
            {
                // Only the one board where the mains comes in may go without a feeder.
                if main_board == Some(i.id) {
                    push(
                        "SITE-08",
                        Severity::Info,
                        format!(
                            "{}: {} takes its supply from the site's mains",
                            i.name,
                            p.shown()
                        ),
                    );
                } else {
                    push(
                        "SITE-08",
                        Severity::Warning,
                        format!("{}: {} has no feeder", i.name, p.shown()),
                    );
                }
            }
        }
    }
    out
}
