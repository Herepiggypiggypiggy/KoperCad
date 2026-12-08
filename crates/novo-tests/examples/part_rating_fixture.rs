//! Builds the "Part too small" QA fixture: an overload relay -F1 on a 30 kW
//! motor feeder with the 7 to 10 A starter part assigned, so Check > Issues
//! lists one "Part too small" row.
//!
//!   cargo run -p novo-tests --example part_rating_fixture -- qa/fixtures

use novo_core::{DeviceTag, Document, Rotation, Value};
use novo_editor::catalog::Catalog;
use novo_editor::edit::PlaceOptions;
use novo_parts::{AssignMode, assign_part};
use novo_storage::Session;
use novo_tests::text_stress::Builder;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let catalog = Catalog::builtin();
    let mut doc = Document::default();
    doc.transact("Part rating", |tx| {
        let mut b = Builder {
            tx,
            catalog: &catalog,
        };
        let opts = PlaceOptions {
            parent: DeviceTag::parse("-F1").ok(),
            ..PlaceOptions::new()
        };
        let page = b.page("1")?;
        b.put(
            page,
            "iec/protection/overload_relay",
            (100.0, 60.0),
            (Rotation::R0, false),
            &opts,
        );
        Ok(())
    })
    .expect("fixture builds");
    let f1 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string() == "-F1")
        .expect("-F1")
        .id;
    doc.execute(novo_core::Command::SetProperty {
        target: f1.into(),
        key: "power_kw".into(),
        value: Some(Value::Float(30.0)),
    })
    .unwrap();
    let starter = novo_parts::Catalog::starter();
    let lrd = starter.find("Schneider Electric", "LRD14").expect("LRD14");
    let command = assign_part(doc.project(), &[f1], lrd, AssignMode::Replace).expect("assign");
    doc.execute(command).unwrap();
    let path = out.join("part-too-small.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());

    // A 3-pole breaker on a 690 V circuit with a 230/400 V part: the voltage
    // rating rules it out (Check > Issues, "Part too small").
    let mut doc = Document::default();
    doc.transact("Breaker voltage", |tx| {
        let mut b = Builder {
            tx,
            catalog: &catalog,
        };
        let opts = PlaceOptions {
            parent: DeviceTag::parse("-Q1").ok(),
            ..PlaceOptions::new()
        };
        let page = b.page("1")?;
        b.put(
            page,
            "iec/protection/mcb_3p",
            (100.0, 60.0),
            (Rotation::R0, false),
            &opts,
        );
        Ok(())
    })
    .expect("fixture builds");
    let q1 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string() == "-Q1")
        .expect("-Q1")
        .id;
    for (key, value) in [("current_a", 6.0), ("voltage_v", 690.0)] {
        doc.execute(novo_core::Command::SetProperty {
            target: q1.into(),
            key: key.into(),
            value: Some(Value::Float(value)),
        })
        .unwrap();
    }
    let mcb = starter.find("Siemens", "5SY6106-7").expect("5SY6106-7");
    let command = assign_part(doc.project(), &[q1], mcb, AssignMode::Replace).expect("assign");
    doc.execute(command).unwrap();
    let path = out.join("breaker-voltage-too-low.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());

    // A 230 V motor circuit with a 400 V motor part: the supply voltage does
    // not fit (Check > Issues, "Part too small").
    let mut doc = Document::default();
    doc.transact("Motor voltage", |tx| {
        let mut b = Builder {
            tx,
            catalog: &catalog,
        };
        let opts = PlaceOptions {
            parent: DeviceTag::parse("-M1").ok(),
            ..PlaceOptions::new()
        };
        let page = b.page("1")?;
        b.put(
            page,
            "iec/motors/motor_3ph",
            (100.0, 60.0),
            (Rotation::R0, false),
            &opts,
        );
        Ok(())
    })
    .expect("fixture builds");
    let m1 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string() == "-M1")
        .expect("-M1")
        .id;
    doc.execute(novo_core::Command::SetProperty {
        target: m1.into(),
        key: "voltage_v".into(),
        value: Some(Value::Float(230.0)),
    })
    .unwrap();
    let motor = starter.find("Generic", "GEN-MOT-4K0").expect("GEN-MOT-4K0");
    let command = assign_part(doc.project(), &[m1], motor, AssignMode::Replace).expect("assign");
    doc.execute(command).unwrap();
    let path = out.join("motor-voltage-too-low.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());

    // A 230 V feed on a drive part made for 3 x 400 V: the input voltage
    // does not fit (Check > Issues, "Part too small").
    let mut doc = Document::default();
    doc.transact("Drive input", |tx| {
        let mut b = Builder {
            tx,
            catalog: &catalog,
        };
        let opts = PlaceOptions {
            parent: DeviceTag::parse("-T1").ok(),
            ..PlaceOptions::new()
        };
        let page = b.page("1")?;
        b.put(
            page,
            "iec/drives/frequency_converter",
            (100.0, 60.0),
            (Rotation::R0, false),
            &opts,
        );
        Ok(())
    })
    .expect("fixture builds");
    let t1 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string() == "-T1")
        .expect("-T1")
        .id;
    doc.execute(novo_core::Command::SetProperty {
        target: t1.into(),
        key: "input_voltage_v".into(),
        value: Some(Value::Float(230.0)),
    })
    .unwrap();
    let drive = starter.find("Generic", "GEN-VFD-1K5").expect("GEN-VFD-1K5");
    let command = assign_part(doc.project(), &[t1], drive, AssignMode::Replace).expect("assign");
    doc.execute(command).unwrap();
    let path = out.join("drive-input-voltage-too-low.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
