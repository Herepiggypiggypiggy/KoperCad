use novo_core::{BlockDefinitionId, Document, Point, Project, Record, Value};
use novo_parts::{Imported, MacroLibrary, starter_macros};
use novo_symbols::Library;

#[test]
fn starters_use_real_symbols_with_matching_pins() {
    let lib = Library::builtin().unwrap();
    for (_, file) in starter_macros() {
        let mut symbols = 0;
        for member in &file.definition.members {
            let Record::Symbol(s) = member else { continue };
            symbols += 1;
            let sym = lib
                .get(s.symbol.0.as_str())
                .unwrap_or_else(|| panic!("{}: unknown symbol {}", file.name, s.symbol.0));
            assert_eq!(
                s.pins.len(),
                sym.connections.len(),
                "{} {}",
                file.name,
                s.symbol.0
            );
            for (pin, c) in s.pins.iter().zip(&sym.connections) {
                // A device's second contact is numbered 23-24, 33-34, ...:
                // the function digit stays, the sequence digit changes.
                let renumbered = s.symbol.0.as_str().starts_with("iec/contacts/")
                    && pin.name.len() == c.id.len()
                    && pin.name.ends_with(c.id.chars().last().unwrap());
                assert!(
                    pin.name == c.id || renumbered,
                    "{} {}: pin {} for {}",
                    file.name,
                    s.symbol.0,
                    pin.name,
                    c.id
                );
                assert_eq!(
                    (pin.offset.x, pin.offset.y),
                    (c.at[0], c.at[1]),
                    "{} {} {}",
                    file.name,
                    s.symbol.0,
                    c.id
                );
            }
        }
        assert!(symbols >= 3, "{} has {symbols} symbols", file.name);
    }
}

#[test]
fn every_starter_places_with_new_tags_and_filled_parameters() {
    for (_, file) in starter_macros() {
        let mut doc = Document::new(Project::new(""));
        doc.transact("place twice", |tx| {
            let page = tx.add_page("1")?;
            let mut definition = file.definition.clone();
            definition.id = BlockDefinitionId(9_000_000);
            let def = definition.id;
            tx.insert_record(Record::BlockDefinition(definition))?;
            tx.place_block(def, page, Point::new(0.0, 0.0), vec![])?;
            tx.place_block(def, page, Point::new(300.0, 0.0), vec![])?;
            Ok(())
        })
        .unwrap_or_else(|e| panic!("{}: {e}", file.name));
        let tags: Vec<String> = doc.project().devices().map(|d| d.tag.to_string()).collect();
        let unique: std::collections::BTreeSet<_> = tags.iter().collect();
        assert_eq!(
            unique.len(),
            tags.len(),
            "{}: tags repeat: {tags:?}",
            file.name
        );
    }
}

#[test]
fn motor_power_parameter_fills_the_description() {
    let (_, file) = starter_macros()
        .into_iter()
        .find(|(_, f)| f.name == "Motor starter DOL")
        .unwrap();
    assert_eq!(file.definition.parameters[0].default, Value::Float(2.2));
    assert!(
        file.definition
            .members
            .iter()
            .any(|m| matches!(m, Record::Device(d) if d.description == "Motor {power} kW"))
    );
}

#[test]
fn installing_starters_is_idempotent_and_keeps_user_edits() {
    let dir = tempfile::tempdir().unwrap();
    let lib = MacroLibrary::new(dir.path().join("Macros"), "user");
    let first = lib.install_starters().unwrap();
    assert!(first.iter().all(|r| matches!(r, Imported::Added(_))));
    assert_eq!(first.len(), 20);
    let p = "Starter/E-stop chain.kcmacro";
    let mut edited = lib.load(p).unwrap();
    edited.description = "mine".into();
    lib.replace(p, &edited).unwrap();
    let second = lib.install_starters().unwrap();
    assert!(second.iter().all(|r| matches!(r, Imported::Skipped(_))));
    assert_eq!(lib.load(p).unwrap().description, "mine");
    assert_eq!(lib.search("star delta").len(), 1, "words match apart");
    assert_eq!(lib.search("star-delta").len(), 1);
    assert!(lib.search("24 V").len() >= 2);
}

fn starter(name: &str) -> novo_parts::MacroFile {
    starter_macros()
        .into_iter()
        .map(|(_, f)| f)
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no starter {name}"))
}

fn count(file: &novo_parts::MacroFile, key: &str) -> usize {
    file.definition
        .members
        .iter()
        .filter(|m| matches!(m, Record::Symbol(s) if s.symbol.0.as_str() == key))
        .count()
}

#[test]
fn there_are_twenty_distinct_starters_and_each_one_is_wired() {
    let all = starter_macros();
    assert_eq!(all.len(), 20);
    let names: std::collections::BTreeSet<_> = all.iter().map(|(_, f)| f.name.clone()).collect();
    assert_eq!(names.len(), 20, "names repeat");
    for (_, f) in &all {
        let wires = f
            .definition
            .members
            .iter()
            .filter(|m| matches!(m, Record::Wire(_)))
            .count();
        assert!(wires >= 2, "{} has {wires} wires", f.name);
        assert!(
            !f.description.is_empty() && !f.tags.is_empty(),
            "{}",
            f.name
        );
    }
}

#[test]
fn reversing_starter_swaps_two_phases_and_interlocks_both_ways() {
    let f = starter("Motor starter reversing");
    assert_eq!(count(&f, "iec/contactors/main_3p"), 2);
    assert_eq!(count(&f, "iec/coils/contactor"), 2);
    assert_eq!(count(&f, "iec/contacts/nc"), 2, "one interlock each way");
    assert_eq!(count(&f, "iec/contacts/no"), 2, "one self-hold each");
}

#[test]
fn crane_hoist_has_limits_brake_and_estop() {
    let f = starter("Crane hoist up/down");
    assert_eq!(count(&f, "iec/contacts/position_nc"), 2);
    assert_eq!(count(&f, "iec/coils/brake"), 1);
    assert_eq!(count(&f, "iec/operators/emergency_stop"), 1);
    assert_eq!(count(&f, "iec/contacts/no"), 2, "brake released by either");
}

#[test]
fn drives_and_circuits_are_found_by_their_everyday_words() {
    let dir = tempfile::tempdir().unwrap();
    let lib = MacroLibrary::new(dir.path().join("Macros"), "user");
    lib.install_starters().unwrap();
    for (word, name) in [
        ("reversing", "Motor starter reversing"),
        ("vfd", "Frequency converter drive"),
        ("soft starter", "Soft starter with bypass"),
        ("brake", "Motor with brake"),
        ("hoist", "Crane hoist up/down"),
        ("float", "Pump with float switch"),
        ("thermostat", "Heater with thermostat"),
        ("plc", "PLC input card"),
        ("latch", "Start/stop latch"),
        ("rcbo", "Single-phase supply with 24 V"),
        ("indication", "Contactor with indication"),
        ("safety relay", "Emergency stop with safety relay"),
        ("ethernet", "PLC network with switch"),
    ] {
        let hits = lib.search(word);
        assert!(
            hits.iter().any(|h| h.name == name),
            "{word} does not find {name}"
        );
    }
}

#[test]
fn no_starter_has_a_diagonal_wire_even_after_placing() {
    for (_, file) in starter_macros() {
        let mut doc = Document::new(Project::new(""));
        doc.transact("place", |tx| {
            let page = tx.add_page("1")?;
            let mut definition = file.definition.clone();
            definition.id = BlockDefinitionId(9_000_000);
            let def = definition.id;
            tx.insert_record(Record::BlockDefinition(definition))?;
            tx.place_block(def, page, Point::new(50.0, 70.0), vec![])?;
            Ok(())
        })
        .unwrap();
        let p = doc.project();
        let mut wires = 0;
        for w in p.wires() {
            wires += 1;
            let mut pts = vec![p.endpoint_position(w.from).expect("end")];
            pts.extend(w.route.iter().copied());
            pts.push(p.endpoint_position(w.to).expect("end"));
            for pair in pts.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!(
                    (a.x - b.x).abs() < 1e-6 || (a.y - b.y).abs() < 1e-6,
                    "{}: diagonal wire from ({}, {}) to ({}, {})",
                    file.name,
                    a.x,
                    a.y,
                    b.x,
                    b.y
                );
            }
        }
        assert!(wires >= 2, "{} placed {wires} wires", file.name);
    }
}

#[test]
fn safety_macro_wires_both_channels_and_both_contactors() {
    let f = starter("Emergency stop with safety relay");
    assert_eq!(count(&f, "iec/safety/relay"), 1);
    assert_eq!(count(&f, "iec/safety/emergency_stop_2ch"), 1);
    assert_eq!(count(&f, "iec/coils/contactor"), 2, "redundant contactors");
    let wires = f
        .definition
        .members
        .iter()
        .filter(|m| matches!(m, Record::Wire(_)))
        .count();
    // Reset, two channels out and back, two coil feeds, three main poles in
    // series, 13-14 in series, and the two wires of the feedback loop.
    assert_eq!(wires, 13);
    // Pin level: reset on S34, channel 1 on S11/S12, channel 2 on S21/S22,
    // coils on the 14 and 24 safety contacts.
    let mut pair = Vec::new();
    let project_pin = |id: novo_core::SymbolId, pin: u16| -> (String, String) {
        let sym = f
            .definition
            .members
            .iter()
            .find_map(|m| match m {
                Record::Symbol(s) if s.id == id => Some(s),
                _ => None,
            })
            .expect("wire ends on a symbol of the macro");
        (
            sym.symbol.0.to_string(),
            sym.pins[pin as usize].name.clone(),
        )
    };
    for m in &f.definition.members {
        let Record::Wire(w) = m else { continue };
        let (Some(a), Some(b)) = (w.from.as_pin(), w.to.as_pin()) else {
            continue;
        };
        let (ka, pa) = project_pin(a.symbol, a.pin);
        let (kb, pb) = project_pin(b.symbol, b.pin);
        // The direction a wire was drawn in does not matter.
        let (x, y) = (format!("{ka}:{pa}"), format!("{kb}:{pb}"));
        pair.push(if x <= y {
            format!("{x}-{y}")
        } else {
            format!("{y}-{x}")
        });
    }
    pair.sort();
    for expected in [
        "iec/operators/pushbutton_no:14-iec/safety/relay:S34",
        "iec/coils/contactor:A1-iec/safety/relay:14",
        "iec/coils/contactor:A1-iec/safety/relay:24",
        "iec/safety/emergency_stop_2ch:11-iec/safety/relay:S11",
        "iec/safety/emergency_stop_2ch:21-iec/safety/relay:S21",
        "iec/safety/emergency_stop_2ch:12-iec/safety/relay:S12",
        "iec/safety/emergency_stop_2ch:22-iec/safety/relay:S22",
    ] {
        assert!(
            pair.contains(&expected.to_string()),
            "{expected} not in {pair:#?}"
        );
    }
}

#[test]
fn network_macro_connects_cpu_switch_and_devices() {
    let f = starter("PLC network with switch");
    assert_eq!(count(&f, "iec/plc/cpu"), 1);
    assert_eq!(count(&f, "iec/network/ethernet_switch_5"), 1);
    assert_eq!(count(&f, "iec/network/port_ethernet_2p"), 1);
    assert_eq!(count(&f, "iec/network/port_ethernet"), 1);
}

#[test]
fn a_starter_the_user_deleted_or_renamed_is_not_installed_again() {
    let dir = tempfile::tempdir().unwrap();
    let lib = MacroLibrary::new(dir.path().join("Macros"), "user");
    lib.install_starters().unwrap();
    lib.trash("Starter/E-stop chain.kcmacro").unwrap();
    lib.rename("Starter/Star-delta starter.kcmacro", "My star delta")
        .unwrap();
    let again = lib.install_starters().unwrap();
    assert!(again.iter().all(|r| matches!(r, Imported::Skipped(_))));
    let names: Vec<String> = lib.list().0.into_iter().map(|e| e.name).collect();
    assert!(!names.contains(&"E-stop chain".to_string()), "{names:?}");
    assert!(
        !names.contains(&"Star-delta starter".to_string()),
        "{names:?}"
    );
    assert!(names.contains(&"My star delta".to_string()), "{names:?}");
}

/// A library installed by an earlier build holds the emergency stop macro
/// that draws coils only. An untouched copy gets the complete circuit; a copy
/// the user changed is theirs.
#[test]
fn an_untouched_coils_only_emergency_stop_macro_is_brought_up_to_date() {
    let path = "Starter/Emergency stop with safety relay.kcmacro";
    let dir = tempfile::tempdir().unwrap();
    let lib = MacroLibrary::new(dir.path().join("Macros"), "user");
    lib.install_starters().unwrap();
    let old = novo_parts::estop_relay_lesson_drawing().unwrap();
    lib.replace(path, &old).unwrap();
    lib.install_starters().unwrap();
    let now = lib.load(path).unwrap();
    assert_eq!(
        count(&now, "iec/contactors/main_3p"),
        2,
        "{}",
        now.description
    );

    let mut edited = old.clone();
    edited.definition.members.pop();
    lib.replace(path, &edited).unwrap();
    lib.install_starters().unwrap();
    assert_eq!(lib.load(path).unwrap().definition, edited.definition);
}

/// The same for the autotransformer starter that was drawn without its star-point contactor.
#[test]
fn an_untouched_autotransformer_starter_without_a_star_point_is_brought_up_to_date() {
    let path = "Starter/Autotransformer starter.kcmacro";
    let dir = tempfile::tempdir().unwrap();
    let lib = MacroLibrary::new(dir.path().join("Macros"), "user");
    lib.install_starters().unwrap();
    let old = novo_parts::autotransformer_two_winding_drawing().unwrap();
    assert_eq!(count(&old, "iec/contactors/main_3p"), 3);
    lib.replace(path, &old).unwrap();
    lib.install_starters().unwrap();
    let now = lib.load(path).unwrap();
    assert_eq!(
        count(&now, "iec/contactors/main_3p"),
        4,
        "{}",
        now.description
    );

    let mut edited = old.clone();
    edited.definition.members.pop();
    lib.replace(path, &edited).unwrap();
    lib.install_starters().unwrap();
    assert_eq!(lib.load(path).unwrap().definition, edited.definition);
}

/// The control thermostat of the heater circuit opens when it is hot. Earlier builds drew one that
/// closed when hot, which switches a heater on when it is warm. An untouched old copy is renewed
/// and a copy the user changed stays.
#[test]
fn the_heater_control_thermostat_opens_when_hot_and_an_untouched_old_copy_is_renewed() {
    let path = "Starter/Heater with thermostat.kcmacro";
    let dir = tempfile::tempdir().unwrap();
    let lib = MacroLibrary::new(dir.path().join("Macros"), "user");
    lib.install_starters().unwrap();
    let now = lib.load(path).unwrap();
    assert_eq!(count(&now, "iec/sensors/temperature_nc"), 2);
    assert_eq!(count(&now, "iec/sensors/temperature_no"), 0);

    let old = novo_parts::heater_thermostat_closing_when_hot().unwrap();
    assert_eq!(count(&old, "iec/sensors/temperature_no"), 1);
    lib.replace(path, &old).unwrap();
    lib.install_starters().unwrap();
    assert_eq!(
        count(&lib.load(path).unwrap(), "iec/sensors/temperature_no"),
        0
    );

    let mut edited = old.clone();
    edited.definition.members.pop();
    lib.replace(path, &edited).unwrap();
    lib.install_starters().unwrap();
    assert_eq!(lib.load(path).unwrap().definition, edited.definition);
}

/// No wire of the autotransformer starter runs through a symbol it does not connect to: through
/// an interlock contact it reads as feeding the coil behind it past the interlock.
#[test]
fn no_wire_of_the_autotransformer_starter_crosses_a_symbol() {
    let (_, file) = starter_macros()
        .into_iter()
        .find(|(_, f)| f.name.starts_with("Autotransformer"))
        .expect("the autotransformer starter");
    let mut doc = Document::new(Project::new(""));
    doc.transact("place", |tx| {
        let page = tx.add_page("1")?;
        let mut definition = file.definition.clone();
        definition.id = BlockDefinitionId(9_000_000);
        let def = definition.id;
        tx.insert_record(Record::BlockDefinition(definition))?;
        tx.place_block(def, page, Point::new(0.0, 0.0), vec![])?;
        Ok(())
    })
    .unwrap();
    let project = doc.project();
    let mut crossings = Vec::new();
    for wire in project.wires() {
        let mut points = vec![project.endpoint_position(wire.from).unwrap()];
        points.extend(wire.route.iter().copied());
        points.push(project.endpoint_position(wire.to).unwrap());
        for symbol in project.symbols() {
            let connected = [wire.from, wire.to].into_iter().any(
                |end| matches!(end, novo_core::Endpoint::Pin { symbol: s, .. } if s == symbol.id),
            );
            if connected {
                continue;
            }
            let pins: Vec<Point> = (0..symbol.pins.len())
                .filter_map(|i| symbol.pin_position(u16::try_from(i).ok()?))
                .collect();
            if pins.len() < 2 {
                continue;
            }
            let low = |v: fn(&Point) -> f64| pins.iter().map(v).fold(f64::MAX, f64::min);
            let high = |v: fn(&Point) -> f64| pins.iter().map(v).fold(f64::MIN, f64::max);
            let (x0, x1) = (low(|p| p.x), high(|p| p.x));
            let (y0, y1) = (low(|p| p.y), high(|p| p.y));
            for leg in points.windows(2) {
                let (a, b) = (leg[0], leg[1]);
                let across = a.y == b.y
                    && a.y > y0
                    && a.y < y1
                    && a.x.min(b.x) < x1 + 1e-6
                    && a.x.max(b.x) > x0 - 1e-6;
                if across {
                    crossings.push(format!(
                        "{} at y {} through {}",
                        wire.id.raw(),
                        a.y,
                        symbol.symbol.0
                    ));
                }
            }
        }
    }
    assert!(crossings.is_empty(), "{crossings:#?}");
}
