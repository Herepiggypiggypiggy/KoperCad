//! A strip length in Dutch is not a terminal strip, and two entries at one place are said to be.
use novo_core::{DeviceTag, Document, MountingPlate, Value};
use novo_layout::{enclosure::Enclosure, model::set_enclosure};
use novo_reports::i18n::{ProjectTable, Translator, translate_output};
use novo_reports::{Report, TERMINATION_A_KEY, WireCut};
use novo_tests::motor_starter;

/// "Strip 10" in Wire production is a length to strip, not terminal strip 10.
#[test]
fn a_strip_length_is_not_a_terminal_strip_in_dutch() {
    let mut doc = Document::default();
    motor_starter(&mut doc).expect("fixture");
    let ids: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("bare", |tx| {
        for id in ids {
            tx.update::<novo_core::Wire>(id, |w| w.cross_section_mm2 = Some(1.5))?;
            tx.set_property(id, TERMINATION_A_KEY, Some(Value::Text("bare".into())))?;
        }
        Ok(())
    })
    .unwrap();
    let out = WireCut.generate(doc.project());
    let english: Vec<String> = out
        .sections
        .iter()
        .flat_map(|s| s.text_rows())
        .flatten()
        .collect();
    assert!(
        english.iter().any(|t| t.starts_with("Strip ")),
        "no bare end in the fixture"
    );
    let nl = translate_output(&out, &Translator::new("nl", &ProjectTable::default()));
    let wrong: Vec<String> = nl
        .sections
        .iter()
        .flat_map(|s| s.text_rows())
        .flatten()
        .filter(|t| t.starts_with("Klemmenstrook"))
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// One hole states depth 150, the other none in a cabinet 300 deep: one place, two entries.
#[test]
fn a_stated_and_an_assumed_middle_are_the_same_place() {
    let mut doc = Document::default();
    doc.transact("cabinet", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "", true)?;
        tx.set_plate(
            cab,
            Some(MountingPlate {
                width: 900.0,
                height: 1300.0,
                margin: 0.0,
            }),
        )?;
        set_enclosure(
            tx,
            cab,
            &Enclosure {
                width: 1000.0,
                height: 1400.0,
                depth: 300.0,
                plate_setback: 0.0,
                door: None,
                front_clearance: None,
                hinge_side_clearance: None,
            },
        )?;
        for (k, t) in [
            ("entry.a", "bottom 200 1300 M20 depth 150"),
            ("entry.b", "bottom 200 1300 M20"),
        ] {
            tx.set_property(cab, k, Some(Value::Text(t.into())))?;
        }
        Ok(())
    })
    .unwrap();
    let rows = novo_reports::entry_schedule::EntrySchedule
        .generate(doc.project())
        .sections[0]
        .text_rows();
    assert!(rows[0][8].contains("same place as entry b"), "{rows:?}");
}

/// What a user wrote about a strip stays as written; only the program's own row is translated.
#[test]
fn a_description_that_starts_with_terminal_strip_is_not_translated() {
    let nl = Translator::new("nl", &ProjectTable::default());
    assert_eq!(nl.translate("Terminal strip field side"), None);
    assert_eq!(
        nl.translate("Terminal strip -X1").as_deref(),
        Some("Klemmenstrook -X1")
    );
}
