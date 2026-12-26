//! What a main switch leaves live. One helper for the kit and the built-in example checks.

use std::collections::BTreeSet;

use novo_core::{Document, Endpoint, PotentialKind, Project, SymbolId, SymbolInstance};
use novo_sim::{PoleState, rest_state, settle, solve};

/// One thing that the open main switch does not cut off.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Survivor {
    /// The device tag.
    pub tag: String,
    pub how: How,
    /// The device carries the property `excepted_circuit`.
    pub excepted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    /// Drawn on a line the switch is fed from, so the switch is not in its path.
    AheadOfSwitch,
    /// A motor that still has a phase in Live.
    Motor,
    /// A coil that is still energised in Live.
    Coil,
}

fn tag_of(p: &Project, s: &SymbolInstance) -> Option<String> {
    Some(p.device(s.device()?)?.tag.to_string())
}

/// The main switches: tag `-Q0`, or a description that says so.
pub fn main_switches(p: &Project) -> Vec<SymbolId> {
    p.symbols()
        .filter(|s| !s.pass_through.is_empty())
        .filter(|s| {
            s.device().and_then(|d| p.device(d)).is_some_and(|d| {
                let words = d.description.to_lowercase();
                d.tag.to_string().ends_with("-Q0")
                    || words.contains("main switch")
                    || words.contains("incoming")
            })
        })
        .map(|s| s.id)
        .collect()
}

/// Opens every main switch and lists what stays live.
pub fn live_with_mains_open(p: &Project) -> Vec<Survivor> {
    let mains: BTreeSet<SymbolId> = main_switches(p).into_iter().collect();
    let net = p.netlist();
    let pin = |s: &SymbolInstance, i: usize| Endpoint::Pin {
        symbol: s.id,
        pin: i as u16,
    };
    let mut found = BTreeSet::new();
    let mut add = |s: &SymbolInstance, how| {
        if let Some(tag) = tag_of(p, s) {
            let excepted = s
                .device()
                .and_then(|d| p.device(d))
                .is_some_and(|d| d.properties.contains_key("excepted_circuit"));
            found.insert(Survivor { tag, how, excepted });
        }
    };

    // The drawing: with every pole open only the named nets carry anything.
    let named = solve(p, &net, &PoleState::all_open());
    let line_name = |s: &SymbolInstance, i: usize| {
        named
            .of(&net, pin(s, i))
            .potential()
            .and_then(|q| p.potential(q))
            .filter(|q| q.kind == PotentialKind::Line)
            .map(|q| q.name.clone())
    };
    let mut lines = BTreeSet::new();
    for s in p.symbols().filter(|s| mains.contains(&s.id)) {
        for (i, x) in s.pins.iter().enumerate() {
            if ["1", "3", "5", "L"].contains(&x.name.as_str()) {
                lines.extend(line_name(s, i));
            }
        }
    }
    for s in p.symbols().filter(|s| !mains.contains(&s.id)) {
        if (0..s.pins.len()).any(|i| line_name(s, i).is_some_and(|n| lines.contains(&n))) {
            add(s, How::AheadOfSwitch);
        }
    }

    // Live, at rest.
    let mut state = rest_state(p);
    for s in p.symbols().filter(|s| mains.contains(&s.id)) {
        for group in 0..s.pass_through.len() {
            state.set(s.id, group, false);
        }
    }
    let none = BTreeSet::new();
    let off = settle(p, &net, &state, &none, &none);
    for s in p.symbols() {
        let phase = |i| {
            off.solution
                .of(&net, pin(s, i))
                .potential()
                .and_then(|q| p.potential(q))
                .is_some_and(|q| q.kind == PotentialKind::Line)
        };
        if novo_sim::is_motor(s) && (0..s.pins.len()).any(phase) {
            add(s, How::Motor);
        }
        if off.energized.contains(&s.id) {
            add(s, How::Coil);
        }
    }
    found.into_iter().collect()
}

/// The kit examples that are clean today stay clean.
#[test]
fn the_main_switch_cuts_off_the_clean_kit_examples() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let clean = [
        "apartment-board",
        "house-board-ev",
        "conveyor-incline-feed",
        "conveyor-line-three-belts",
        "conveyor-long-line-six",
        "ahu-electric-heater",
        "ahu-water-coil",
        "booster-set",
        "oil-transfer-vfd",
        "sump-pit-duplex",
        "treatment-skid",
    ];
    let mut checked = 0;
    for spec in novo_examples::all_examples(&root) {
        if !clean.contains(&spec.id) {
            continue;
        }
        let mut doc = Document::new(Project::new(""));
        (spec.build)(&mut doc).unwrap();
        assert!(!main_switches(doc.project()).is_empty(), "{}", spec.id);
        let left = live_with_mains_open(doc.project());
        assert!(left.is_empty(), "{}: {left:#?}", spec.id);
        checked += 1;
    }
    assert_eq!(checked, clean.len());
}
