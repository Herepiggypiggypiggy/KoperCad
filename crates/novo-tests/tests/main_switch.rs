//! Switching the main switch off de-energises the plant (walk row B7-12).

use std::collections::BTreeSet;

use novo_core::{Document, Project};
use novo_sim::{rest_state, settle};

/// Examples with a `-Q0` switch that are quick to build. The gantry crane is not listed: its
/// control transformer is drawn on a supply arrow from in front of the main switch.
const PLANTS: [&str; 9] = [
    "roller-door",
    "hoist-basic",
    "pump-station",
    "conveyor-line",
    "bottle-filling-line",
    "ventilation-unit",
    "booster-set",
    "oil-transfer-vfd",
    "sump-pit-duplex",
];

/// With the main switch open, no coil stays in and no 24 V rail is live.
#[test]
fn opening_q0_leaves_no_coil_in() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut failed = Vec::new();
    let mut checked = 0;
    for spec in novo_examples::all_examples(&root)
        .into_iter()
        .filter(|s| PLANTS.contains(&s.id))
    {
        let mut doc = Document::new(Project::new(""));
        (spec.build)(&mut doc).unwrap();
        let p = doc.project();
        let q0: Vec<_> = p
            .symbols()
            .filter(|s| !s.pass_through.is_empty())
            .filter(|s| {
                s.device()
                    .and_then(|d| p.device(d))
                    .is_some_and(|d| d.tag.to_string().ends_with("-Q0"))
            })
            .map(|s| (s.id, s.pass_through.len()))
            .collect();
        assert!(!q0.is_empty(), "{} has no -Q0", spec.id);
        checked += 1;
        let net = p.netlist();
        let mut state = rest_state(p);
        for &(id, groups) in &q0 {
            for g in 0..groups {
                state.set(id, g, false);
            }
        }
        let none = BTreeSet::new();
        let off = settle(p, &net, &state, &none, &none);
        let dc_live = net.nets().iter().any(|n| {
            off.solution
                .net(n.id)
                .potential()
                .is_some_and(|i| p.potential(i).is_some_and(|q| q.name.starts_with("+24")))
        });
        if !off.energized.is_empty() || dc_live {
            failed.push(format!(
                "{}: {} coil(s) still in, 24 V {}",
                spec.id,
                off.energized.len(),
                if dc_live { "live" } else { "dead" }
            ));
        }
    }
    assert_eq!(checked, PLANTS.len());
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The same rule behind a contact: the roller door's upper limit switch feeds the rail named
/// for it, so opening it stops the door going up.
#[test]
fn the_roller_door_limit_switch_stops_the_door() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = novo_examples::all_examples(&root)
        .into_iter()
        .find(|s| s.id == "roller-door")
        .unwrap();
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).unwrap();
    let p = doc.project();
    let net = p.netlist();
    let of = |tag: &str| -> Vec<_> {
        p.symbols()
            .filter(|s| !s.pass_through.is_empty())
            .filter(|s| {
                s.device()
                    .and_then(|d| p.device(d))
                    .is_some_and(|d| d.tag.to_string().ends_with(tag))
            })
            .map(|s| (s.id, s.pass_through.len()))
            .collect()
    };
    let rest = rest_state(p);
    let flip = |tag: &str| {
        let mut st = rest.clone();
        for (id, groups) in of(tag) {
            for g in 0..groups {
                st.set(id, g, !rest.is_closed(id, g));
            }
        }
        st
    };
    let none = BTreeSet::new();
    let pressed = settle(p, &net, &flip("-S1"), &none, &none);
    let up = settle(p, &net, &rest, &none, &pressed.energized);
    let at_limit = settle(p, &net, &flip("-B1"), &none, &up.energized);
    assert_eq!(up.energized.len(), at_limit.energized.len() + 1);
}

/// The crane cabinets' phase monitors sit behind the main switch, so switching off leaves no
/// live conductor on them.
#[test]
fn opening_q0_leaves_the_crane_phase_monitors_dead() {
    const CRANES: [&str; 7] = [
        "crane-cabinet",
        "crane-cabinet-vfd-hoist",
        "crane-simulation",
        "gantry-crane",
        "jib-crane",
        "monorail-hoist",
        "two-crane-runway",
    ];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut checked = 0;
    for spec in novo_examples::all_examples(&root)
        .into_iter()
        .filter(|s| CRANES.contains(&s.id))
    {
        let mut doc = Document::new(Project::new(""));
        (spec.build)(&mut doc).unwrap();
        let p = doc.project();
        let net = p.netlist();
        let none = BTreeSet::new();
        let monitors: Vec<_> = p
            .symbols()
            .filter(|s| s.symbol.0.ends_with("/phase_monitor_relay"))
            .collect();
        assert!(!monitors.is_empty(), "{} has no phase monitor", spec.id);
        checked += 1;
        let live_phases = |state: &novo_sim::PoleState| {
            let solved = settle(p, &net, state, &none, &none).solution;
            monitors
                .iter()
                .flat_map(|m| (0..3u16).map(move |pin| novo_core::Endpoint::pin(m.id, pin)))
                .filter(|&e| {
                    net.net_of(e)
                        .is_some_and(|n| solved.net(n).potential().is_some())
                })
                .count()
        };
        let mut state = rest_state(p);
        assert_eq!(
            live_phases(&state),
            3 * monitors.len(),
            "{}: phases dead with the main switch on",
            spec.id
        );
        for s in p.symbols().filter(|s| {
            s.device()
                .and_then(|d| p.device(d))
                .is_some_and(|d| d.tag.to_string().ends_with("-Q0"))
        }) {
            for g in 0..s.pass_through.len() {
                state.set(s.id, g, false);
            }
        }
        assert_eq!(
            live_phases(&state),
            0,
            "{}: phase monitor stays live",
            spec.id
        );
    }
    assert_eq!(checked, CRANES.len());
}
