//! A fault for practice: one defect picked from those the drawing offers, and only one that
//! changes what the plant does, so there is something to find.

use std::collections::BTreeSet;

use novo_core::{Netlist, Project, SymbolId};

use crate::explain::is_pushbutton_key;
use crate::inject::{Defect, DefectSet};
use crate::loads::loads_on;
use crate::{Clock, Faults, PoleState, is_coil, rest_state, settle_faulted};

/// The coils and loads that are on at rest, then with each push button held and let go again.
pub fn behaviour(project: &Project, netlist: &Netlist, faults: &Faults) -> Vec<BTreeSet<SymbolId>> {
    let rest = rest_state(project);
    let forced = BTreeSet::new();
    let mut clock = Clock::new();
    let mut held = BTreeSet::new();
    let mut out = Vec::new();
    let mut step = |poles: &PoleState, held: &mut BTreeSet<SymbolId>| {
        let settled = settle_faulted(project, netlist, poles, &forced, held, &mut clock, faults);
        let mut on = settled.energized.clone();
        on.extend(loads_on(project, netlist, &settled.solution));
        *held = settled.energized;
        out.push(on);
    };
    step(&rest, &mut held);
    for button in project.symbols().filter(|s| is_pushbutton_key(&s.symbol.0)) {
        let mut pressed = rest.clone();
        for group in 0..button.pass_through.len() {
            pressed.set(button.id, group, !rest.is_closed(button.id, group));
        }
        step(&pressed, &mut held);
        step(&rest, &mut held);
    }
    out
}

/// Every defect of the kinds a fault finder meets most: an open coil, a contact that will not
/// close or is welded, a broken wire.
pub fn candidates(project: &Project) -> Vec<Defect> {
    let mut coils = BTreeSet::new();
    let mut contacts = BTreeSet::new();
    for symbol in project.symbols() {
        let Some(device) = symbol.device().and_then(|d| project.device(d)) else {
            continue;
        };
        if is_coil(symbol) {
            coils.insert(device.tag.to_string());
        } else if !symbol.pass_through.is_empty() {
            contacts.insert(device.tag.to_string());
        }
    }
    let wires: BTreeSet<&str> = project
        .wires()
        .filter_map(|w| w.number.as_deref().map(str::trim))
        .filter(|n| !n.is_empty())
        .collect();
    coils
        .into_iter()
        .map(|device| Defect::CoilOpen { device })
        .chain(contacts.iter().map(|device| Defect::ContactStuckOpen {
            device: device.clone(),
            pin: None,
        }))
        .chain(contacts.iter().map(|device| Defect::ContactWelded {
            device: device.clone(),
            pin: None,
            mirror: false,
        }))
        .chain(wires.into_iter().map(|n| Defect::WireBroken {
            number: n.to_owned(),
        }))
        .collect()
}

/// One candidate that changes the plant's behaviour, chosen by `seed`. `None` when no defect
/// makes a difference (nothing powered, nothing to press).
pub fn pick(project: &Project, seed: u64) -> Option<Defect> {
    let netlist = project.netlist();
    let healthy = behaviour(project, &netlist, &Faults::default());
    let mut pool = candidates(project);
    let mut state = seed;
    while !pool.is_empty() {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let defect = pool.swap_remove((state >> 33) as usize % pool.len());
        let mut set = DefectSet::default();
        set.inject(defect.clone());
        let prepared = set.prepare(project);
        if prepared.problems.is_empty()
            && behaviour(
                prepared.project(project),
                prepared.netlist(),
                prepared.faults(),
            ) != healthy
        {
            return Some(defect);
        }
    }
    None
}
