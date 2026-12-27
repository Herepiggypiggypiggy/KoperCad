//! What the calculation-path lessons (`calc-load-from-power`, `calc-long-run`) say the program
//! gives for the pump breaker -Q1: the motor current worked out from its power, the Overload
//! row at each stage, the Voltage drop row at 25 m and at 200 m, and the section the window names.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_core::{Document, Value, Wire};

fn pump_station() -> (Document, novo_core::DeviceId, Vec<novo_core::WireId>) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = novo_examples::all_examples(&root)
        .into_iter()
        .find(|s| s.id == "pump-station")
        .expect("the pump station example");
    let mut doc = Document::default();
    (spec.build)(&mut doc).unwrap();
    // As a lesson opens it: without the planning values.
    novo_examples::calc_inputs::strip(&mut doc).unwrap();
    let q1 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-Q1"))
        .unwrap()
        .id;
    let wires: Vec<_> = {
        let p = doc.project();
        p.symbols()
            .flat_map(|s| (0..s.pins.len()).map(move |i| novo_core::PinRef::new(s.id, i as u16)))
            .filter(|r| p.pin_designation(*r).is_some_and(|d| d.ends_with("-Q1:2")))
            .flat_map(|r| p.wires_at(r))
            .collect()
    };
    assert!(!wires.is_empty(), "a wire ends at pin 2 of -Q1");
    (doc, q1, wires)
}

/// Gives -Q1 the catalog part, as the Inspector's Part button does.
pub(super) fn fit(doc: &mut Document, device: novo_core::DeviceId, order_number: &str) {
    let part = novo_parts::Catalog::starter()
        .find("Siemens", order_number)
        .expect("a catalog part")
        .clone();
    let command = novo_parts::assign_part(
        doc.project(),
        &[device],
        &part,
        novo_parts::AssignMode::Replace,
    )
    .expect("a change");
    doc.execute(command).expect("assigned");
}

fn set(
    doc: &mut Document,
    q1: novo_core::DeviceId,
    wires: &[novo_core::WireId],
    rated: f64,
    length: f64,
    section: f64,
    load: f64,
) {
    doc.transact("inputs", |tx| {
        tx.set_property(q1, "rated_current_a", Some(Value::Float(rated)))?;
        for w in wires {
            tx.update::<Wire>(*w, |w| {
                w.properties.insert("length_m".into(), Value::Float(length));
                w.properties
                    .insert("load_current_a".into(), Value::Float(load));
                w.cross_section_mm2 = Some(section);
            })?;
        }
        Ok(())
    })
    .unwrap();
}

/// (status, text) of the row with this title for -Q1, and the smallest passing section if named.
fn row(doc: &Document, title: &str) -> (String, String, Option<f64>) {
    let p = doc.project();
    let sheet = calc_sheet(
        p,
        &p.netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    let c = sheet
        .circuits
        .iter()
        .find(|c| c.tag.ends_with("-Q1"))
        .expect("-Q1 circuit");
    let r = c
        .report
        .as_ref()
        .expect("judged")
        .rows
        .iter()
        .find(|r| r.title == title)
        .unwrap_or_else(|| panic!("row {title}"));
    (
        format!("{:?}", r.status),
        r.text.clone(),
        c.smallest_section_mm2.flatten(),
    )
}

#[test]
fn calc_load_from_power_quotes_the_motor_current_and_the_overload_row() {
    // Step "predict": 2.2 kW on 400 V is about 4.7 A; step "bigger": 5.5 kW is about 11.7 A.
    let amps = |kw| novo_parts::rating::motor_current(kw, 400.0);
    assert_eq!(format!("{:.1}", amps(2.2)), "4.7");
    assert_eq!(format!("{:.1}", amps(5.5)), "11.7");
    let (mut doc, q1, wires) = pump_station();
    // Steps "rated", "wire", "read": set to 5 A, 25 m of 1.5 mm², 4.7 A.
    set(&mut doc, q1, &wires, 5.0, 25.0, 1.5, 4.7);
    let (status, text, _) = row(&doc, "Overload");
    assert_eq!(status, "Pass");
    assert!(text.contains("Ib 4.7 A ≤ In 5 A ≤ Iz 17.5 A"), "{text}");
    // Step "bigger": the 11.7 A load on the breaker set to 5 A fails.
    set(&mut doc, q1, &wires, 5.0, 25.0, 1.5, 11.7);
    assert_eq!(row(&doc, "Overload").0, "Fail");
    // The fitted part stops at 5 A, so typing 12.5 on it does not make the check pass.
    set(&mut doc, q1, &wires, 12.5, 25.0, 1.5, 11.7);
    let (status, text, _) = row(&doc, "Overload");
    assert_eq!(status, "Fail");
    assert!(text.contains("can only be set from 3.5 to 5 A"), "{text}");
    // Steps "choose", "part" and "fit": the 9 to 12.5 A part, set to 12.5 A.
    fit(&mut doc, q1, "3RV2011-1KA10");
    set(&mut doc, q1, &wires, 12.5, 25.0, 1.5, 11.7);
    let (status, text, _) = row(&doc, "Overload");
    assert_eq!(status, "Pass");
    assert!(text.contains("Ib 11.7 A ≤ In 12.5 A ≤ Iz 17.5 A"), "{text}");
    // The two wrong choices of step "choose": 10 A is under the load, 20 A over the cable.
    fit(&mut doc, q1, "3RV2011-1JA10");
    set(&mut doc, q1, &wires, 10.0, 25.0, 1.5, 11.7);
    assert_eq!(row(&doc, "Overload").0, "Fail");
    set(&mut doc, q1, &wires, 20.0, 25.0, 1.5, 11.7);
    assert_eq!(row(&doc, "Overload").0, "Fail");
}

#[test]
fn calc_long_run_quotes_the_voltage_drop_and_the_section_the_window_names() {
    let (mut doc, q1, wires) = pump_station();
    // Step "predict-drop": the drop at 25 m is 0.7 %.
    set(&mut doc, q1, &wires, 5.0, 25.0, 1.5, 4.7);
    let (status, text, _) = row(&doc, "Voltage drop");
    assert_eq!(status, "Pass");
    assert!(text.starts_with("0.7 %"), "{text}");
    // Steps "wire" and "read": 200 m fails at 5.6 % of the 5 % limit, Overload passes, 2.50 mm² named.
    set(&mut doc, q1, &wires, 5.0, 200.0, 1.5, 4.7);
    let (status, text, smallest) = row(&doc, "Voltage drop");
    assert_eq!(status, "Fail");
    assert!(
        text.starts_with("5.6 %") && text.contains("limit 5 %"),
        "{text}"
    );
    assert_eq!(row(&doc, "Overload").0, "Pass");
    assert_eq!(smallest, Some(2.5));
    // Steps "bigger-part" and "try": a 12.5 A breaker leaves the drop at 5.6 %.
    fit(&mut doc, q1, "3RV2011-1KA10");
    set(&mut doc, q1, &wires, 12.5, 200.0, 1.5, 4.7);
    let (status, text, _) = row(&doc, "Voltage drop");
    assert_eq!(status, "Fail");
    assert!(text.starts_with("5.6 %"), "{text}");
    // Steps "fix" and "done": the first part at 5 A and 2.5 mm² pass the drop at 3.36 %.
    fit(&mut doc, q1, "3RV2011-1FA10");
    set(&mut doc, q1, &wires, 5.0, 200.0, 2.5, 4.7);
    let (status, text, _) = row(&doc, "Voltage drop");
    assert_eq!(status, "Pass");
    assert!(text.starts_with("3.36 %"), "{text}");
    assert_eq!(row(&doc, "Overload").0, "Pass");
}
