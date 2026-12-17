//! The packs agree with each other: a symbol and its counterpart differ only
//! in artwork (docs/design/symbol-packs.md).

use std::path::Path;

use novo_symbols::{Library, Pack, validate};

fn pack(pack: Pack) -> Library {
    Library::builtin_pack(pack).unwrap_or_else(|e| panic!("{} failed to load: {e}", pack.id()))
}

#[test]
fn every_pack_loads_and_ids_carry_the_pack_name() {
    for p in Pack::ALL {
        let lib = pack(p);
        assert!(
            lib.len() >= 100,
            "{} has only {} symbols",
            p.id(),
            lib.len()
        );
        for symbol in lib.iter() {
            assert_eq!(Pack::of(&symbol.id), Some(p), "{}", symbol.id);
            assert_eq!(symbol.standard, p.standard(), "{}", symbol.id);
            assert_eq!(validate(symbol), vec![], "{}", symbol.id);
        }
    }
}

#[test]
fn builtin_is_the_iec_pack() {
    assert_eq!(Library::builtin().unwrap().len(), pack(Pack::Iec).len());
}

#[test]
fn counterpart_swaps_the_pack_name() {
    assert_eq!(
        Pack::counterpart("iec/contacts/no", Pack::Nfpa).as_deref(),
        Some("nfpa/contacts/no")
    );
    assert_eq!(
        Pack::counterpart("nfpa/contacts/no", Pack::Iec).as_deref(),
        Some("iec/contacts/no")
    );
    assert_eq!(Pack::counterpart("acme/contacts/no", Pack::Iec), None);
}

#[test]
fn counterparts_agree_on_everything_but_artwork() {
    let iec = pack(Pack::Iec);
    let nfpa = pack(Pack::Nfpa);
    for symbol in nfpa.iter() {
        let Some(other) = Pack::counterpart(&symbol.id, Pack::Iec).and_then(|id| iec.get(&id))
        else {
            continue;
        };
        let id = &symbol.id;
        assert_eq!(
            symbol.function.split('.').next(),
            other.function.split('.').next(),
            "{id}"
        );
        assert_eq!(symbol.category, other.category, "{id}");
        assert_eq!(symbol.behavior, other.behavior, "{id}");
        assert_eq!(symbol.bridges, other.bridges, "{id}");
        let pins = |s: &novo_symbols::Symbol| {
            s.connections
                .iter()
                .map(|c| (c.id.clone(), c.role.clone(), c.optional))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            pins(symbol),
            pins(other),
            "{id}: connection ids, order or roles differ"
        );
        assert_eq!(
            symbol.anchors.iter().map(|a| &a.role).collect::<Vec<_>>(),
            other.anchors.iter().map(|a| &a.role).collect::<Vec<_>>(),
            "{id}"
        );
    }
}

#[test]
fn nfpa_has_the_core_devices() {
    let nfpa = pack(Pack::Nfpa);
    for id in [
        "nfpa/contacts/no",
        "nfpa/contacts/nc",
        "nfpa/contacts/changeover",
        "nfpa/coils/relay",
        "nfpa/contactors/main_3p",
        "nfpa/operators/pushbutton_no",
        "nfpa/operators/pushbutton_nc",
        "nfpa/operators/emergency_stop",
        "nfpa/protection/fuse",
        "nfpa/protection/mcb_3p",
        "nfpa/protection/overload_relay",
        "nfpa/motors/motor_3ph",
        "nfpa/signalling/lamp",
        "nfpa/transformers/transformer_1ph",
        "nfpa/terminals/terminal",
        "nfpa/terminals/terminal_pe",
    ] {
        assert!(nfpa.get(id).is_some(), "{id} is missing");
    }
}

#[test]
fn aliases_work_in_both_packs() {
    for p in Pack::ALL {
        let lib = pack(p);
        for alias in ["no", "nc", "coil", "mcb3", "motor3", "ol"] {
            let symbol = lib
                .by_alias(alias)
                .unwrap_or_else(|| panic!("{alias} in {}", p.id()));
            assert_eq!(Pack::of(&symbol.id), Some(p));
        }
        assert!(lib.favorites().count() >= 15, "{}", p.id());
    }
}

#[test]
fn nfpa_contacts_are_bars_not_blades() {
    // Two bars across the conductor, 4 mm apart; the NC adds a slash.
    let nfpa = pack(Pack::Nfpa);
    let bars = |id: &str| {
        nfpa.get(id)
            .unwrap()
            .graphics
            .iter()
            .filter(|g| matches!(g, novo_symbols::Graphic::Line { from, to, .. } if from[1] == to[1] && (to[0] - from[0]).abs() > 5.0))
            .count()
    };
    assert_eq!(bars("nfpa/contacts/no"), 2);
    assert_eq!(bars("nfpa/contacts/nc"), 2);
    assert_eq!(nfpa.get("nfpa/contacts/nc").unwrap().graphics.len(), 5);
    assert_eq!(nfpa.get("nfpa/contacts/no").unwrap().graphics.len(), 4);
}

#[test]
fn directory_loader_reads_one_pack() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("symbols");
    for p in Pack::ALL {
        let from_dir = Library::load_dir_pack(&dir, p).unwrap();
        let builtin = pack(p);
        assert_eq!(from_dir.len(), builtin.len(), "{}", p.id());
        for symbol in builtin.iter() {
            assert_eq!(from_dir.get(&symbol.id), Some(symbol));
        }
    }
}

#[test]
fn every_nfpa_function_has_a_letter_code_like_its_counterpart() {
    let iec = pack(Pack::Iec);
    for symbol in pack(Pack::Nfpa).iter() {
        let other = Pack::counterpart(&symbol.id, Pack::Iec).and_then(|id| iec.get(&id));
        if let Some(other) = other {
            assert_eq!(
                novo_symbols::letter_code(&symbol.function),
                novo_symbols::letter_code(&other.function),
                "{}",
                symbol.id
            );
        }
    }
}

#[test]
fn path_of_ignores_the_pack() {
    assert_eq!(Pack::path_of("iec/contacts/no"), "contacts/no");
    assert_eq!(Pack::path_of("nfpa/contacts/no"), "contacts/no");
    assert_eq!(Pack::path_of("acme/contacts/no"), "acme/contacts/no");
    assert_eq!(Pack::path_of("no"), "no");
    assert!(Pack::same_device("iec/coils/relay", "nfpa/coils/relay"));
    assert!(!Pack::same_device(
        "iec/coils/relay",
        "nfpa/coils/contactor"
    ));
}

#[test]
fn a_library_knows_its_pack() {
    for p in Pack::ALL {
        assert_eq!(pack(p).pack(), Some(p));
    }
    assert_eq!(Library::default().pack(), None);
}

#[test]
fn nfpa_has_controllers_network_and_safety_like_iec() {
    let nfpa = pack(Pack::Nfpa);
    for id in [
        "nfpa/plc/cpu",
        "nfpa/plc/remote_io",
        "nfpa/protection/motor_protection_breaker_1p",
        "nfpa/controllers/outputs_6",
        "nfpa/network/ethernet_switch_5",
        "nfpa/safety/relay",
    ] {
        assert!(nfpa.get(id).is_some(), "{id} is missing from the NFPA pack");
    }
    for category in ["controllers", "network", "safety"] {
        assert!(
            nfpa.iter().any(|s| s.category == category),
            "NFPA has no {category} category"
        );
    }
}

#[test]
fn every_iec_symbol_has_an_nfpa_counterpart_and_back() {
    // Switching the drawing standard re-keys instances to the counterpart, so
    // a device without one would be drawn as a placeholder (tracker AC-27).
    let iec = pack(Pack::Iec);
    let nfpa = pack(Pack::Nfpa);
    for symbol in iec.iter() {
        let id = Pack::counterpart(&symbol.id, Pack::Nfpa).unwrap();
        assert!(
            nfpa.get(&id).is_some(),
            "{id} is missing from the NFPA pack"
        );
    }
    for symbol in nfpa.iter() {
        let id = Pack::counterpart(&symbol.id, Pack::Iec).unwrap();
        assert!(iec.get(&id).is_some(), "{id} is missing from the IEC pack");
    }
    assert_eq!(iec.len(), nfpa.len());
}

#[test]
fn nfpa_draws_windings_cells_and_vibration_marks_not_iec_circles_or_boxes() {
    use novo_symbols::Graphic;
    let nfpa = pack(Pack::Nfpa);
    let count = |id: &str, f: fn(&Graphic) -> bool| {
        nfpa.get(id)
            .unwrap_or_else(|| panic!("{id}"))
            .graphics
            .iter()
            .filter(|g| f(g))
            .count()
    };
    let arc = |g: &Graphic| matches!(g, Graphic::Arc { .. });
    let circle = |g: &Graphic| matches!(g, Graphic::Circle { .. });
    let rect = |g: &Graphic| matches!(g, Graphic::Rect { .. });
    let bar = |g: &Graphic| {
        matches!(g, Graphic::Line { from, to, .. }
            if from[1] == to[1] && (to[0] - from[0]).abs() >= 3.0)
    };
    // Three continuous coil windings of 14 turns each, no IEC circle.
    assert_eq!(count("nfpa/transformers/autotransformer_3ph", arc), 42);
    assert_eq!(count("nfpa/transformers/autotransformer_3ph", circle), 0);
    // Isolation transformer: coil arcs and a dashed grounded screen.
    assert_eq!(count("nfpa/transformers/transformer_isolation", circle), 0);
    assert!(count("nfpa/transformers/transformer_isolation", arc) >= 4);
    let screen = |g: &Graphic| {
        matches!(
            g,
            Graphic::Line {
                stroke: novo_symbols::Stroke::Dashed,
                ..
            }
        )
    };
    assert!(count("nfpa/transformers/transformer_isolation", screen) >= 1);
    // Battery bank: three cells of a long and a short plate, no box.
    assert_eq!(count("nfpa/sources/battery_bank", bar), 6);
    assert_eq!(count("nfpa/sources/battery_bank", rect), 0);
    // Vibration switch: the NFPA contact bars plus the vibration mark.
    assert_eq!(count("nfpa/contacts/vibration_co", bar), 4);
}

#[test]
fn every_nfpa_symbol_says_it_is_unverified_against_the_norm() {
    // No NFPA 79 / ANSI Y32.2 / IEEE 315 text is held, so the pack must not
    // pass as checked artwork; the symbol info shows the description.
    for symbol in pack(Pack::Nfpa).iter() {
        assert!(
            symbol.description.contains("Unverified against NFPA 79"),
            "{}",
            symbol.id
        );
    }
}
