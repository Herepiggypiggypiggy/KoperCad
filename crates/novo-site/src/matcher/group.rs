//! Matching of several ports at once: one output to many inputs, many to one, a bus with its devices.
//!
//! Every pair is checked with [`connect`]; the group adds the rules that only show with all members: summed
//! loads, how many may meet, how signals are combined.

use super::pair::{connect, source_current};
use super::proposal::*;
use crate::interface::*;

const UTILISATION_WARN: f64 = 0.80;

/// `a` and `b` are the two sides of the connection. At most one side may hold more than one port, except that
/// nothing is checked about order: outputs and inputs are told apart by direction.
pub fn connect_group(a: &[&Port], b: &[&Port]) -> GroupProposal {
    let mut g = GroupProposal {
        verdict: Verdict::Direct,
        kind: None,
        combine: None,
        pairs: Vec::new(),
        findings: Vec::new(),
    };
    let all: Vec<&Port> = a.iter().chain(b.iter()).copied().collect();
    let Some(first) = all.first() else {
        g.findings
            .push(Finding::error(Code::NoMembers, "no ports given"));
        g.verdict = Verdict::Mismatch;
        return g;
    };
    if a.is_empty() || b.is_empty() {
        g.findings.push(Finding::error(
            Code::NoMembers,
            "a connection needs ports on both sides",
        ));
        g.verdict = Verdict::Mismatch;
        return g;
    }
    g.kind = Some(first.kind());
    if all.iter().any(|p| p.kind() != first.kind()) {
        g.findings.push(Finding::error(
            Code::MixedKinds,
            "all ports of a group must be of one kind",
        ));
        g.verdict = Verdict::Mismatch;
        return g;
    }
    if a.len() > 1 && b.len() > 1 {
        g.findings.push(Finding::error(
            Code::ManyToMany,
            "many-to-many is not a connection; join one side first",
        ));
        g.verdict = Verdict::Mismatch;
        return g;
    }
    for (i, pa) in a.iter().enumerate() {
        for (j, pb) in b.iter().enumerate() {
            g.pairs.push((PairIndex { a: i, b: j }, connect(pa, pb)));
        }
    }
    let outs: Vec<&Port> = all
        .iter()
        .copied()
        .filter(|p| p.direction == Direction::Out)
        .collect();
    let ins: Vec<&Port> = all
        .iter()
        .copied()
        .filter(|p| p.direction == Direction::In)
        .collect();
    let fan_out = outs.len() == 1 && ins.len() > 1;
    let fan_in = outs.len() > 1 && ins.len() == 1;
    let mut f = Vec::new();
    match first.kind() {
        PortKind::Power => power_group(&outs, &ins, fan_in, &mut f),
        PortKind::Signal => {
            g.combine = signal_group(&outs, &ins, fan_out, fan_in, &mut f);
        }
        PortKind::Interlock => {
            if fan_in {
                let and = outs.iter().all(|p| matches!(&p.spec, PortSpec::Interlock(s) if s.role == InterlockRole::PermitRun));
                g.combine = Some(if and { Combine::And } else { Combine::Or });
            }
        }
        PortKind::Safety => {
            if fan_in {
                g.combine = Some(Combine::And);
            }
        }
        PortKind::Bus => bus_group(&all, &mut f),
        PortKind::Fluid | PortKind::Air => {
            if fan_in {
                g.combine = Some(Combine::Sum);
            }
            if fan_out {
                g.combine = Some(Combine::Sum);
                let (supply, demand) = flows(&outs, &ins);
                if let (Some(s), d) = (supply, demand) {
                    if d > s {
                        f.push(Finding::warn(
                            Code::Flow,
                            format!(
                                "outlets want {d:.1} m3/h in total, the source delivers {s:.1} m3/h"
                            ),
                        ));
                    }
                }
            }
        }
        PortKind::Product => product_group(&outs, &ins, fan_out, fan_in, &mut f),
        PortKind::LiftZone => {}
        PortKind::Heat => {
            if fan_in {
                g.combine = Some(Combine::Sum);
                let heat: f64 = outs
                    .iter()
                    .filter_map(|p| {
                        if let PortSpec::Heat(h) = &p.spec {
                            Some(h.power_w)
                        } else {
                            None
                        }
                    })
                    .sum();
                if let Some(PortSpec::Heat(h)) = ins.first().map(|p| &p.spec) {
                    if heat > h.power_w {
                        f.push(Finding::warn(
                            Code::HeatLoad,
                            format!("{heat} W of heat into a sink that removes {} W", h.power_w),
                        ));
                    }
                }
            }
        }
    }
    g.findings = f;
    let any_err = g.findings.iter().any(|x| x.severity == Severity::Error)
        || g.pairs.iter().any(|(_, p)| p.verdict == Verdict::Mismatch);
    g.verdict = if any_err {
        Verdict::Mismatch
    } else if g.pairs.iter().any(|(_, p)| p.verdict == Verdict::Converter) {
        Verdict::Converter
    } else {
        Verdict::Direct
    };
    g
}

fn power_group(outs: &[&Port], ins: &[&Port], fan_in: bool, f: &mut Vec<Finding>) {
    if fan_in {
        f.push(Finding::error(
            Code::ParallelSources,
            "a load cannot be fed from several sources at once",
        ));
        return;
    }
    let (Some(PortSpec::Power(src)), true) = (outs.first().map(|p| &p.spec), ins.len() > 1) else {
        return;
    };
    let loads: Vec<&PowerSpec> = ins
        .iter()
        .filter_map(|p| {
            if let PortSpec::Power(s) = &p.spec {
                Some(s)
            } else {
                None
            }
        })
        .collect();
    let running: Vec<f64> = loads
        .iter()
        .map(|l| source_current(src, l, l.rated_current_a * l.simultaneity))
        .collect();
    let total: f64 = running.iter().sum();
    if total > src.rated_current_a {
        f.push(Finding::error(
            Code::Capacity,
            format!(
                "loads add up to {total:.1} A (with simultaneity), the source carries {:.1} A",
                src.rated_current_a
            ),
        ));
    } else if total > UTILISATION_WARN * src.rated_current_a {
        f.push(Finding::warn(
            Code::HighUtilisation,
            format!(
                "loads take {:.0} % of the source rating",
                100.0 * total / src.rated_current_a
            ),
        ));
    }
    if let Some(limit) = src.peak_current_a {
        let worst = loads
            .iter()
            .zip(&running)
            .filter_map(|(l, run)| {
                l.peak_current_a
                    .map(|p| total - run + source_current(src, l, p))
            })
            .fold(0.0f64, f64::max);
        if worst > limit {
            f.push(Finding::warn(
                Code::PeakCurrent,
                format!(
                    "the worst start gives {worst:.1} A, above the source overload {limit:.1} A"
                ),
            ));
        }
    }
}

/// Role rules for hard-wired signals meeting at one point. Returns how fan-in signals combine.
fn signal_group(
    outs: &[&Port],
    ins: &[&Port],
    fan_out: bool,
    fan_in: bool,
    f: &mut Vec<Finding>,
) -> Option<Combine> {
    let spec = |p: &&Port| {
        if let PortSpec::Signal(s) = &p.spec {
            Some(s.clone())
        } else {
            None
        }
    };
    if fan_out {
        let s = spec(&outs[0])?;
        let ok = s.form == SignalForm::Digital
            && matches!(
                s.role,
                SignalRole::RemoteSelect | SignalRole::ProductPresent | SignalRole::ZoneFull
            );
        if !ok {
            f.push(Finding::error(
                Code::FanOut,
                format!("one {:?} output may not feed several inputs", s.role),
            ));
        }
        None
    } else if fan_in {
        let specs: Vec<SignalSpec> = outs.iter().filter_map(spec).collect();
        let role = specs.first()?.role;
        let combine = match role {
            SignalRole::Fault
            | SignalRole::LevelHi
            | SignalRole::LevelLo
            | SignalRole::ProductPresent => Some(Combine::Or),
            SignalRole::Ready => Some(Combine::And),
            _ => None,
        };
        if specs.iter().any(|s| s.form != SignalForm::Digital)
            || combine.is_none()
            || specs.iter().any(|s| s.role != role)
        {
            f.push(Finding::error(
                Code::FanIn,
                format!("several {role:?} outputs cannot share one input"),
            ));
            return None;
        }
        let _ = ins;
        combine
    } else {
        None
    }
}

fn bus_group(all: &[&Port], f: &mut Vec<Finding>) {
    let specs: Vec<&BusSpec> = all
        .iter()
        .filter_map(|p| {
            if let PortSpec::Bus(s) = &p.spec {
                Some(s)
            } else {
                None
            }
        })
        .collect();
    let masters: Vec<&&BusSpec> = specs.iter().filter(|s| s.role == BusRole::Master).collect();
    match masters.len() {
        0 => {
            f.push(Finding::error(
                Code::BusRoles,
                "the group has no bus master",
            ));
            return;
        }
        1 => {}
        _ => {
            f.push(Finding::error(
                Code::ParallelSources,
                "a bus segment has one master",
            ));
            return;
        }
    }
    let m = masters[0];
    let devices: Vec<&&BusSpec> = specs.iter().filter(|s| s.role != BusRole::Master).collect();
    if let Some(max) = m.max_nodes {
        if devices.len() as u32 > max {
            f.push(Finding::error(
                Code::TooManyNodes,
                format!("{} devices on a master that serves {max}", devices.len()),
            ));
        }
    }
    let mut ranges: Vec<(u32, u32)> = devices
        .iter()
        .filter_map(|d| d.address_start.map(|s| (s, s + d.address_count.max(1) - 1)))
        .collect();
    ranges.sort_unstable();
    if ranges.windows(2).any(|w| w[1].0 <= w[0].1) {
        f.push(Finding::error(
            Code::AddressOverlap,
            "two devices share an address",
        ));
    }
}

fn flows(outs: &[&Port], ins: &[&Port]) -> (Option<f64>, f64) {
    let get = |p: &&Port| match &p.spec {
        PortSpec::Fluid(s) | PortSpec::Air(s) => s.flow_m3h,
        _ => None,
    };
    (outs.first().and_then(get), ins.iter().filter_map(get).sum())
}

fn product_group(outs: &[&Port], ins: &[&Port], fan_out: bool, fan_in: bool, f: &mut Vec<Finding>) {
    let spec = |p: &&Port| {
        if let PortSpec::Product(s) = &p.spec {
            Some(s.clone())
        } else {
            None
        }
    };
    if fan_out {
        if outs.first().and_then(spec).is_some_and(|s| !s.split) {
            f.push(Finding::error(
                Code::FanOut,
                "the output does not declare that it can split the flow",
            ));
        }
        let offered = outs
            .first()
            .and_then(spec)
            .map(|s| s.rate_per_min)
            .unwrap_or(0.0);
        let cap: f64 = ins.iter().filter_map(spec).map(|s| s.rate_per_min).sum();
        if offered > cap {
            f.push(Finding::warn(
                Code::RateExceeded,
                format!("{offered} items/min offered, the receivers take {cap} items/min together"),
            ));
        }
    }
    if fan_in {
        if ins.first().and_then(spec).is_some_and(|s| !s.merge) {
            f.push(Finding::error(
                Code::FanIn,
                "the input does not declare that it accepts merging flows",
            ));
        }
        let offered: f64 = outs.iter().filter_map(spec).map(|s| s.rate_per_min).sum();
        let cap = ins
            .first()
            .and_then(spec)
            .map(|s| s.rate_per_min)
            .unwrap_or(0.0);
        if offered > cap {
            f.push(Finding::warn(
                Code::RateExceeded,
                format!("{offered} items/min arrive together, the input takes {cap} items/min"),
            ));
        }
    }
}
