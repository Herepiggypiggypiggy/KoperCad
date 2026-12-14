//! Closed-loop winches of a project, built from the `cw_*` motor properties, for runs that need
//! the drive behind a circuit (walk-throughs, validation pre-tests).
//!
//! The same builders the walk-through tests use: a single winch per motor with `cw_mass_kg`, a
//! pair where the first motor names a partner. A motor whose numbers do not build is left out.

use novo_core::{Project, Value};
use novo_machine::cl_pair_loop::ClPairLoop;
use novo_machine::cl_winch_loop::ClWinchLoop;
use novo_machine::cl_winch_spec;
use novo_machine::cosim::StepConfig;
use novo_machine::hoist_loop::HoistLoop;
use novo_machine::spec;

fn text(d: &novo_core::Device) -> impl Fn(&str) -> Option<String> + '_ {
    move |k: &str| d.properties.get(k).map(|v: &Value| v.to_string())
}

/// Tags of the motors that are the first or second winch of a pair.
fn pair_members(project: &Project) -> Vec<String> {
    project
        .devices()
        .filter_map(|d| cl_winch_spec::pair_partner(&text(d)).map(|p| (d.tag.to_string(), p)))
        .flat_map(|(a, b)| [a, b])
        .collect()
}

/// The single closed-loop winches of the project.
pub fn winch_loop(project: &Project) -> ClWinchLoop {
    let mut cw = ClWinchLoop::new(StepConfig::default()).expect("the default step is valid");
    let members = pair_members(project);
    for d in project.devices() {
        let tag = d.tag.to_string();
        if members.contains(&tag) {
            continue;
        }
        if let Ok(Some((m, _))) = cl_winch_spec::closed_winch_from_properties(&tag, &text(d)) {
            cw.modules.push(m);
        }
    }
    cw
}

/// The pairs of closed-loop winches of the project.
pub fn pair_loop(project: &Project) -> ClPairLoop {
    let mut cp = ClPairLoop::new(StepConfig::default()).expect("the default step is valid");
    for a in project.devices() {
        let Some(partner) = cl_winch_spec::pair_partner(&text(a)) else {
            continue;
        };
        let Some(b) = project.devices().find(|d| d.tag.to_string() == partner) else {
            continue;
        };
        if let Ok(Some((m, _))) = cl_winch_spec::closed_pair_from_properties(
            &a.tag.to_string(),
            &text(a),
            &partner,
            &text(b),
        ) {
            cp.modules.push(m);
        }
    }
    cp
}

/// The ids (motor tags) of the closed-loop winches of the project, singles and pair members.
pub fn winch_ids(project: &Project) -> Vec<String> {
    let mut ids: Vec<String> = winch_loop(project)
        .modules
        .iter()
        .map(|m| m.id.clone())
        .collect();
    for m in &pair_loop(project).modules {
        ids.extend(m.names.iter().cloned());
    }
    ids.sort();
    ids
}

/// The open-loop (two-speed, contactor) hoists of the project, from the `mech_*` properties.
pub fn hoist_loop(project: &Project) -> HoistLoop {
    let mut lp = HoistLoop::new(StepConfig::default()).expect("the default step is valid");
    for d in project.devices() {
        if !d.properties.contains_key(spec::HOIST_KEY) {
            continue;
        }
        let tag = d.tag.to_string();
        if let Ok(Some(m)) = spec::hoist_from_properties(&tag, &tag, &text(d)) {
            lp.hoists.push(m);
        }
    }
    lp
}

/// The ids (motor tags) of the open-loop hoists of the project.
pub fn hoist_ids(project: &Project) -> Vec<String> {
    let mut ids: Vec<String> = hoist_loop(project)
        .hoists
        .iter()
        .map(|m| m.id.clone())
        .collect();
    ids.sort();
    ids
}
