//! Wrong part proposals reported by test users running "Assign parts to
//! all devices" (handoff/qa-weird, 20 runs): overload relays for float,
//! proximity, pressure and limit switches, a frequency converter for a
//! transformer, a power supply for a generator or battery, a pilot lamp for
//! a meter, a 14 A motor breaker for a main breaker, and a 7-10 A overload
//! relay for 30 kW motors, all called "Certain".

use novo_core::{DeviceId, DeviceTag, Document, Pin, Placement, Point, SymbolRole, Value};
use novo_parts::{
    Catalog, CatalogPart, Confidence, auto_assign_parts, propose_parts, propose_parts_for,
    rating::Sizing,
};
use novo_tests::{MotorStarter, motor_starter};

fn add(doc: &mut Document, page: novo_core::PageId, tag: &str, symbol: &str) -> DeviceId {
    let (id, _) = doc
        .transact("Add device", |tx| {
            let id = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
            tx.place_symbol(
                page,
                symbol,
                Placement::at(Point::new(200.0, 40.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Device {
                    device: id,
                    main: true,
                },
            )?;
            Ok(id)
        })
        .unwrap();
    id
}

fn set(doc: &mut Document, device: DeviceId, key: &str, value: Value) {
    doc.execute(novo_core::Command::SetProperty {
        target: device.into(),
        key: key.into(),
        value: Some(value),
    })
    .unwrap();
}

fn project() -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let gate = motor_starter(&mut doc).unwrap();
    (doc, gate)
}

fn orders(catalog: &Catalog, doc: &Document, device: DeviceId) -> Vec<(String, Confidence)> {
    propose_parts(catalog, doc.project(), Some(&[device]))
        .first()
        .map(|p| {
            p.candidates
                .iter()
                .map(|c| (c.part.order_number.clone(), c.confidence))
                .collect()
        })
        .unwrap_or_default()
}

fn overload(order: &str, min: f64, max: f64) -> CatalogPart {
    let mut p = CatalogPart::new("Acme", order);
    p.description = format!("Thermal overload relay, {min} to {max} A");
    p.keywords = vec!["overload".into()];
    p.letter_codes = vec!["F".into(), "B".into()];
    p.data.insert("setting_min_a".into(), Value::Float(min));
    p.data.insert("setting_max_a".into(), Value::Float(max));
    p
}

#[test]
fn field_switches_and_sensors_get_no_overload_relay() {
    let (mut doc, gate) = project();
    let page = gate.main_page;
    let catalog = Catalog::starter();
    // The overload relay carries the letter B in the starter catalog, which
    // is how it reached every sensor on the laptops.
    let lrd = catalog.find("Schneider Electric", "LRD14").unwrap();
    assert!(lrd.letter_codes.iter().any(|c| c == "B"));
    let mut tried = 0;
    for (tag, symbol) in [
        ("-B1", "iec/sensors/float_no"),
        ("-B2", "iec/sensors/proximity_no"),
        ("-B3", "iec/sensors/photoelectric_pnp"),
        ("-B4", "iec/sensors/pressure_no"),
        ("-B5", "iec/contacts/position_no"),
        ("-F9", "iec/sensors/float_nc"),
    ] {
        if catalog_symbol_missing(symbol) {
            continue;
        }
        tried += 1;
        let d = add(&mut doc, page, tag, symbol);
        let found = orders(&catalog, &doc, d);
        assert!(
            found.iter().all(|(o, _)| o != "LRD14"),
            "{tag} {symbol}: {found:?}"
        );
    }
    assert!(tried >= 4, "the library has the sensor symbols");
    // Nothing is taken on the user's behalf for any of them.
    assert!(auto_assign_parts(&catalog, doc.project()).is_none());
}

fn catalog_symbol_missing(key: &str) -> bool {
    novo_symbols::Library::shared(novo_symbols::Pack::Iec)
        .get(key)
        .is_none()
}

#[test]
fn a_transformer_meter_generator_and_battery_get_nothing_of_another_family() {
    let (mut doc, gate) = project();
    let page = gate.main_page;
    let catalog = Catalog::starter();
    let t = add(&mut doc, page, "-T9", "iec/transformers/transformer_3ph");
    let p = add(&mut doc, page, "-P1", "iec/measuring/energy_meter");
    let g2 = add(&mut doc, page, "-G2", "iec/motors/generator_3ph");
    let g1 = add(&mut doc, page, "-G1", "iec/sources/battery");
    // Transformer: only transformers, no frequency converter (T carries the
    // drive and supply).
    let found = orders(&catalog, &doc, t);
    assert!(
        found
            .iter()
            .all(|(o, _)| o.starts_with("GEN-ISOTR") || o.starts_with("GEN-TR-")),
        "transformer {found:?}"
    );
    // Meter: no pilot lamp.
    assert!(orders(&catalog, &doc, p).is_empty(), "meter");
    // Generator and battery: no power supply.
    assert!(orders(&catalog, &doc, g2).is_empty(), "generator");
    assert!(orders(&catalog, &doc, g1).is_empty(), "battery");
    assert!(auto_assign_parts(&catalog, doc.project()).is_none());
}

#[test]
fn a_part_of_the_right_kind_for_a_meter_or_transformer_is_found() {
    let (mut doc, gate) = project();
    let page = gate.main_page;
    let mut catalog = Catalog::new();
    let mut meter = CatalogPart::new("Acme", "EM-1");
    meter.description = "Energy meter, 3 phase".into();
    meter.letter_codes = vec!["P".into()];
    catalog.upsert(meter);
    let p = add(&mut doc, page, "-P1", "iec/measuring/energy_meter");
    let found = orders(&catalog, &doc, p);
    assert_eq!(found, vec![("EM-1".to_owned(), Confidence::Certain)]);
}

#[test]
fn thirty_kw_motors_are_not_given_a_seven_to_ten_amp_overload_relay() {
    let (mut doc, gate) = project();
    let f2 = add(
        &mut doc,
        gate.main_page,
        "-F2",
        "iec/protection/overload_relay",
    );
    set(&mut doc, f2, "power_kw", Value::Float(30.0));
    let mut catalog = Catalog::starter();
    // Only the 7-10 A relay: nothing fits, so nothing is proposed.
    assert!(
        orders(&catalog, &doc, f2).iter().all(|(o, _)| o != "LRD14"),
        "LRD14 is far too small for 30 kW"
    );
    // A relay that sets 48 to 65 A (30 kW draws about 54 A) is the answer.
    catalog.upsert(overload("LRD-65", 48.0, 65.0));
    catalog.upsert(overload("LRD-40", 30.0, 40.0));
    let found = orders(&catalog, &doc, f2);
    assert_eq!(found, vec![("LRD-65".to_owned(), Confidence::Certain)]);
    let proposals = propose_parts(&catalog, doc.project(), Some(&[f2]));
    let best = proposals[0].default_choice().expect("sized, so clear");
    assert_eq!(best.part.order_number, "LRD-65");
    assert!(best.reason.contains("draws about"), "{}", best.reason);
}

#[test]
fn a_motor_current_inside_the_range_fits() {
    let (mut doc, gate) = project();
    let f2 = add(
        &mut doc,
        gate.main_page,
        "-F2",
        "iec/protection/overload_relay",
    );
    set(&mut doc, f2, "power_kw", Value::Float(2.2));
    let mut catalog = Catalog::new();
    catalog.upsert(overload("LRD08", 2.5, 4.0));
    catalog.upsert(overload("LRD10", 4.0, 6.0));
    catalog.upsert(overload("LRD14", 7.0, 10.0));
    let found = orders(&catalog, &doc, f2);
    assert_eq!(found, vec![("LRD10".to_owned(), Confidence::Certain)]);
}

#[test]
fn a_rated_part_for_a_device_with_no_size_is_never_certain_or_taken() {
    let (mut doc, gate) = project();
    // The hub's main breaker: a 3-pole breaker with no current stated.
    let q1 = add(&mut doc, gate.main_page, "-Q1", "iec/protection/mcb_3p");
    let catalog = Catalog::starter();
    let proposals = propose_parts(&catalog, doc.project(), Some(&[q1]));
    let p = &proposals[0];
    assert!(!p.candidates.is_empty());
    for c in &p.candidates {
        assert_ne!(c.confidence, Confidence::Certain, "{}", c.part);
        assert!(c.size_unchecked, "{}", c.part);
        assert!(c.reason.contains("not checked"), "{}", c.reason);
    }
    assert!(p.default_choice().is_none());
    assert!(auto_assign_parts(&catalog, doc.project()).is_none());
}

#[test]
fn a_breaker_too_small_for_the_stated_current_is_ruled_out() {
    let (mut doc, gate) = project();
    let q1 = add(&mut doc, gate.main_page, "-Q1", "iec/protection/mcb_3p");
    set(&mut doc, q1, "current_a", Value::Float(63.0));
    let catalog = Catalog::starter();
    // Every starter breaker is 6 or 16 A.
    assert!(orders(&catalog, &doc, q1).is_empty());
}

#[test]
fn sizing_reports_what_it_compared() {
    let (mut doc, gate) = project();
    let f2 = add(
        &mut doc,
        gate.main_page,
        "-F2",
        "iec/protection/overload_relay",
    );
    set(&mut doc, f2, "power_kw", Value::Float(30.0));
    let device = doc.project().device(f2).unwrap();
    let small = overload("S", 7.0, 10.0);
    assert!(matches!(
        novo_parts::rating::sizing(&small, device, Some(novo_parts::Role::Overload)),
        Sizing::TooSmall(_)
    ));
}

fn bare(order: &str, description: &str, code: &str) -> CatalogPart {
    let mut p = CatalogPart::new("Acme", order);
    p.description = description.into();
    p.letter_codes = vec![code.into()];
    p
}

#[test]
fn a_heater_gets_no_fan_and_a_thermistor_no_ethernet_switch() {
    let (mut doc, gate) = project();
    let mut catalog = Catalog::new();
    catalog.upsert(bare("FAN-1", "Axial fan 230 V AC", "E"));
    catalog.upsert(bare("SW-1", "Ethernet switch, 5 ports", "R"));
    catalog.upsert(bare("HT-1", "Cabinet heater 100 W", "E"));
    let h = add(&mut doc, gate.main_page, "-E1", "iec/passive/heater");
    let r = add(
        &mut doc,
        gate.main_page,
        "-R1",
        "iec/passive/thermistor_ptc",
    );
    let found = orders(&catalog, &doc, h);
    assert_eq!(found, vec![("HT-1".to_owned(), Confidence::Certain)]);
    assert!(
        orders(&catalog, &doc, r)
            .iter()
            .all(|(o, _)| o != "SW-1" && o != "FAN-1")
    );
    let mut only_wrong = Catalog::new();
    only_wrong.upsert(bare("FAN-1", "Axial fan 230 V AC", "E"));
    assert!(orders(&only_wrong, &doc, h).is_empty());
    assert!(auto_assign_parts(&only_wrong, doc.project()).is_none());
}

#[test]
fn six_amp_breakers_are_not_certain_for_sixteen_amp_channels() {
    let (mut doc, gate) = project();
    let mut ids = Vec::new();
    for n in 1..=4 {
        let q = add(
            &mut doc,
            gate.main_page,
            &format!("-Q{}", 10 + n),
            "iec/protection/mcb_1p",
        );
        set(&mut doc, q, "load_current_a", Value::Float(16.0));
        ids.push(q);
    }
    let mut catalog = Catalog::new();
    for (order, amps) in [("B6", 6.0), ("B16", 16.0), ("B20", 20.0)] {
        let mut p = bare(order, "Miniature circuit breaker 1P", "Q");
        p.keywords = vec!["mcb".into()];
        p.data.insert("rated_current_a".into(), Value::Float(amps));
        p.data.insert("poles".into(), Value::Int(1));
        catalog.upsert(p);
    }
    for q in ids {
        let found = orders(&catalog, &doc, q);
        assert!(found.iter().all(|(o, _)| o != "B6"), "{found:?}");
        assert!(
            found
                .iter()
                .any(|(o, c)| o == "B16" && *c == Confidence::Certain)
        );
    }
}

fn breaker(order: &str, amps: f64, volts: &str, breaking: Option<f64>) -> CatalogPart {
    let mut p = CatalogPart::new("Acme", order);
    p.description = format!("Miniature circuit breaker 3P C{amps}");
    p.keywords = vec!["mcb".into()];
    p.letter_codes = vec!["Q".into()];
    p.data.insert("rated_current_a".into(), Value::Float(amps));
    p.data
        .insert("rated_voltage".into(), Value::Text(volts.into()));
    if let Some(ka) = breaking {
        p.data.insert("breaking_ka".into(), Value::Float(ka));
    }
    p
}

#[test]
fn a_breaker_rated_below_the_circuit_voltage_is_ruled_out() {
    let (mut doc, gate) = project();
    let q = add(&mut doc, gate.main_page, "-Q1", "iec/protection/mcb_3p");
    set(&mut doc, q, "current_a", Value::Float(16.0));
    set(&mut doc, q, "voltage_v", Value::Float(400.0));
    let mut catalog = Catalog::new();
    catalog.upsert(breaker("LOW", 16.0, "230 V", None));
    catalog.upsert(breaker("OK", 16.0, "230/400 V", None));
    let found = orders(&catalog, &doc, q);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "OK");
}

#[test]
fn a_breaker_that_cannot_break_the_fault_is_ruled_out_and_a_silent_one_is_not_certain() {
    let (mut doc, gate) = project();
    let q = add(&mut doc, gate.main_page, "-Q1", "iec/protection/mcb_3p");
    set(&mut doc, q, "current_a", Value::Float(16.0));
    set(&mut doc, q, "ik_ka", Value::Float(10.0));
    let mut catalog = Catalog::new();
    catalog.upsert(breaker("SMALL", 16.0, "400 V", Some(6.0)));
    catalog.upsert(breaker("BIG", 16.0, "400 V", Some(10.0)));
    catalog.upsert(breaker("SILENT", 16.0, "400 V", None));
    let found = orders(&catalog, &doc, q);
    let get = |o: &str| found.iter().find(|(n, _)| n == o).map(|(_, c)| *c);
    assert_eq!(get("SMALL"), None);
    assert_eq!(get("BIG"), Some(Confidence::Certain));
    assert_ne!(get("SILENT"), Some(Confidence::Certain));
}

#[test]
fn an_estimated_rating_says_estimate_in_the_reason() {
    let (mut doc, gate) = project();
    let q = add(&mut doc, gate.main_page, "-Q1", "iec/protection/mcb_3p");
    set(&mut doc, q, "current_a", Value::Float(16.0));
    set(&mut doc, q, "voltage_v", Value::Float(400.0));
    set(&mut doc, q, "ik_ka", Value::Float(6.0));
    let mut part = breaker("EST", 16.0, "400 V", Some(10.0));
    part.sources
        .insert("rated_voltage".into(), novo_parts::DataSource::Estimated);
    part.sources
        .insert("breaking_ka".into(), novo_parts::DataSource::Estimated);
    let device = doc.project().device(q).unwrap();
    match novo_parts::rating::sizing(&part, device, Some(novo_parts::Role::Mcb)) {
        Sizing::Fits(t) => assert!(
            t.contains("400 V (estimate)") && t.contains("10 kA (estimate)"),
            "{t}"
        ),
        other => panic!("{other:?}"),
    }
}

fn motor(order: &str, kw: f64, volts: &str) -> CatalogPart {
    let mut p = CatalogPart::new("Acme", order);
    p.description = format!("Three-phase induction motor {kw} kW");
    p.keywords = vec!["motor".into()];
    p.letter_codes = vec!["M".into()];
    p.data.insert("rated_power_kw".into(), Value::Float(kw));
    p.data
        .insert("rated_voltage".into(), Value::Text(volts.into()));
    p
}

#[test]
fn a_motor_for_another_supply_voltage_is_ruled_out_and_a_silent_device_is_not_certain() {
    let (mut doc, gate) = project();
    let m = add(&mut doc, gate.main_page, "-M9", "iec/motors/motor_3ph");
    let mut catalog = Catalog::new();
    catalog.upsert(motor("M400", 4.0, "400 V"));
    catalog.upsert(motor("M230", 4.0, "230 V"));
    catalog.upsert(motor("MDUAL", 4.0, "230/400 V"));
    // Nothing stated: nothing can be compared, so nothing is certain.
    for (_, c) in orders(&catalog, &doc, m) {
        assert_ne!(c, Confidence::Certain);
    }
    set(&mut doc, m, "voltage_v", Value::Float(400.0));
    set(&mut doc, m, "power_kw", Value::Float(4.0));
    let found = orders(&catalog, &doc, m);
    let get = |o: &str| found.iter().find(|(n, _)| n == o).map(|(_, c)| *c);
    assert_eq!(get("M230"), None, "{found:?}");
    assert_eq!(get("M400"), Some(Confidence::Certain));
    assert_eq!(get("MDUAL"), Some(Confidence::Certain));
}

#[test]
fn a_frequency_in_the_rating_text_is_not_a_voltage() {
    let (mut doc, gate) = project();
    let m = add(&mut doc, gate.main_page, "-M8", "iec/motors/motor_3ph");
    set(&mut doc, m, "voltage_v", Value::Float(230.0));
    set(&mut doc, m, "power_kw", Value::Float(4.0));
    let mut catalog = Catalog::new();
    // "400 V 50 Hz" once read as 50 to 400 V and fitted a 230 V circuit.
    catalog.upsert(motor("HZ", 4.0, "400 V 50 Hz"));
    catalog.upsert(motor("OK", 4.0, "230 V AC, 50/60 Hz"));
    let found = orders(&catalog, &doc, m);
    let get = |o: &str| found.iter().find(|(n, _)| n == o).map(|(_, c)| *c);
    assert_eq!(get("HZ"), None, "{found:?}");
    assert_eq!(get("OK"), Some(Confidence::Certain));
}

fn supply(order: &str, input: &str) -> CatalogPart {
    let mut p = CatalogPart::new("Acme", order);
    p.description = "Power supply 24 V DC, 5 A".into();
    p.keywords = vec!["power supply".into()];
    p.letter_codes = vec!["T".into()];
    p.data.insert("output_voltage_v".into(), Value::Float(24.0));
    p.data.insert("input".into(), Value::Text(input.into()));
    p
}

#[test]
fn a_supply_is_checked_against_its_explicit_input_voltage_only() {
    let (mut doc, gate) = project();
    let t = add(
        &mut doc,
        gate.main_page,
        "-T7",
        "iec/drives/frequency_converter",
    );
    let _ = t;
    let psu = add(
        &mut doc,
        gate.main_page,
        "-T8",
        "iec/supplies/power_supply_dc",
    );
    let mut catalog = Catalog::new();
    catalog.upsert(supply("S230", "230 V AC"));
    catalog.upsert(supply("S400", "3 x 400 V AC"));
    catalog.upsert(supply("SWIDE", "100 to 240 V AC"));
    assert_eq!(
        novo_parts::device_role(doc.project(), psu),
        Some(novo_parts::Role::PowerSupply)
    );
    // voltage_v alone (the output side) is never read as the input.
    set(&mut doc, psu, "voltage_v", Value::Float(400.0));
    let found = orders(&catalog, &doc, psu);
    assert!(found.iter().any(|(n, _)| n == "S230"), "{found:?}");
    set(&mut doc, psu, "input_voltage_v", Value::Float(230.0));
    let found = orders(&catalog, &doc, psu);
    let get = |o: &str| found.iter().find(|(n, _)| n == o).map(|(_, c)| *c);
    assert_eq!(get("S400"), None, "{found:?}");
    assert!(get("S230").is_some() && get("SWIDE").is_some(), "{found:?}");
}

#[test]
fn a_capacitor_gets_capacitors_and_a_diode_gets_diodes_certain() {
    let (mut doc, gate) = project();
    let c = add(&mut doc, gate.main_page, "-C9", "iec/passive/capacitor");
    let d = add(&mut doc, gate.main_page, "-R9", "iec/passive/diode");
    let catalog = Catalog::starter();
    let caps = orders(&catalog, &doc, c);
    assert!(!caps.is_empty());
    assert!(
        caps.iter().all(|(o, _)| o.starts_with("GEN-CAP-")),
        "{caps:?}"
    );
    assert!(caps.iter().any(|(_, k)| *k == Confidence::Certain));
    let diodes = orders(&catalog, &doc, d);
    assert!(!diodes.is_empty());
    assert!(
        diodes.iter().all(|(o, _)| o.starts_with("GEN-DIODE-")),
        "{diodes:?}"
    );
}

/// A relay that states no current itself is sized for the motor behind it.
#[test]
fn a_feeder_load_from_the_drawing_rules_out_a_relay_that_cannot_be_set_to_it() {
    let (mut doc, gate) = project();
    let relay = add(
        &mut doc,
        gate.main_page,
        "-F9",
        "iec/protection/overload_relay",
    );
    let mut catalog = Catalog::new();
    catalog.upsert(overload("small", 7.0, 10.0));
    catalog.upsert(overload("big", 55.0, 80.0));
    let loads = std::collections::BTreeMap::from([(relay, 66.0)]);
    let offered: Vec<String> = propose_parts_for(&catalog, doc.project(), Some(&[relay]), &loads)
        .first()
        .map(|p| {
            p.candidates
                .iter()
                .map(|c| c.part.order_number.clone())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(offered, ["big"]);
}
