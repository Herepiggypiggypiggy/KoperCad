//! The study a project's first fault is stored into: the supply, the
//! protective devices with their curves, the cables between them and the
//! motors behind them, as the protection model of novo-checks reads the
//! drawing. What the drawing does not say is listed, never guessed silently.

use std::collections::BTreeSet;

use novo_checks::protection::model::{DeviceType, Study as Protection};
use novo_core::{Netlist, Project};
use novo_sim::protection::Band;
use novo_sim::study::{CurveSpec, DeviceSpec, NodeSpec, Study};

/// R/X of a low-voltage supply, used to split its impedance.
const SUPPLY_R_OVER_X: f64 = 0.3;

/// The study of the drawing and what had to be assumed for it. `None` when
/// the drawing has no protective device with a rated current to build from.
pub(super) fn study_from_project(
    project: &Project,
    netlist: &Netlist,
    name: &str,
) -> Option<(Study, Vec<String>)> {
    let protection = Protection::read(project, netlist);
    if protection.devices.is_empty() {
        return None;
    }
    let mut study = Study::empty(name);
    let mut notes = Vec::new();
    let c = study.source.c;
    match protection.supply_ka.filter(|k| *k > 0.0) {
        Some(ka) => {
            let z = c * protection.voltage_v / (3f64.sqrt() * ka * 1000.0);
            let x = z / (1.0 + SUPPLY_R_OVER_X * SUPPLY_R_OVER_X).sqrt();
            study.source.un = protection.voltage_v;
            study.source.r = x * SUPPLY_R_OVER_X;
            study.source.x = x;
        }
        None => notes.push(
            "the supply's short-circuit current is not stated, a typical one is assumed".to_owned(),
        ),
    }

    let key = |tag: &str| tag.trim_start_matches('-').to_owned();
    let mut placed = BTreeSet::new();
    let mut without_cable = BTreeSet::new();
    for path in protection.chains() {
        let mut parent = study.source.busbar.clone();
        for (pos, &i) in path.iter().enumerate() {
            let device = &protection.devices[i];
            let node = format!("{} load side", key(&device.tag));
            if placed.insert(i) {
                let segment = pos.checked_sub(1).and_then(|p| {
                    let up = &protection.devices[path[p]];
                    let k = up.downstream.iter().position(|&d| d == i)?;
                    up.feeds.get(k)?.cold
                });
                if pos > 0 && segment.is_none() {
                    without_cable.insert(device.tag.clone());
                }
                let z = segment.unwrap_or_default();
                study.nodes.push(NodeSpec {
                    name: node.clone(),
                    parent: parent.clone(),
                    r: z.r,
                    x: z.x,
                    loop_r: None,
                    loop_x: None,
                    device: Some(key(&device.tag)),
                });
                study.devices.push(curve_of(device));
                for motor in &device.motors {
                    let name = key(&motor.tag);
                    if study.nodes.iter().any(|n| n.name == name) {
                        continue;
                    }
                    without_cable.insert(motor.tag.clone());
                    study.nodes.push(NodeSpec {
                        name,
                        parent: node.clone(),
                        r: 0.0,
                        x: 0.0,
                        loop_r: None,
                        loop_x: None,
                        device: None,
                    });
                }
            }
            parent = node;
        }
    }
    if !without_cable.is_empty() {
        let list = without_cable.into_iter().collect::<Vec<_>>().join(", ");
        notes.push(format!(
            "no cable length is used up to {list}, so the current there is too high"
        ));
    }
    Some((study, notes))
}

fn curve_of(device: &novo_checks::protection::model::ProjectDevice) -> DeviceSpec {
    let curve = &device.device.curve;
    let mut multiples: Vec<f64> = curve
        .min_band()
        .points()
        .iter()
        .chain(curve.max_band().points())
        .map(|p| p.0)
        .collect();
    multiples.sort_by(f64::total_cmp);
    multiples.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let points = multiples
        .into_iter()
        .filter_map(|m| {
            let (lo, hi) = (curve.min_band().time_at(m), curve.max_band().time_at(m));
            (lo.is_finite() && hi.is_finite()).then_some((m, lo, hi))
        })
        .collect();
    let key = device.tag.trim_start_matches('-').to_owned();
    DeviceSpec {
        label: format!("{} {}", device.tag, curve.label),
        key,
        curve: CurveSpec::Table {
            rated_a: curve.rated_a,
            points,
        },
        band: Band::Typical,
        opening_time_s: 0.010,
        cool_tau_s: 600.0,
        initial_heat: 0.0,
        overload_only: device.kind == DeviceType::OverloadRelay,
    }
}

#[cfg(test)]
#[path = "from_drawing_tests.rs"]
mod tests;
