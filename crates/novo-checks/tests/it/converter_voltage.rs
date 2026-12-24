//! A power supply or transformer with no output voltage (`PowerConverterVoltage`).

use novo_checks::{Problem, ProblemKind, Severity, check};
use novo_core::*;

/// One device `tag` with a symbol `key`; the voltage is typed on the device
/// (`typed`) or stated by an assigned part (`part`) under `voltage_key`.
fn build(
    key: &str,
    tag: &str,
    voltage_key: &str,
    typed: Option<f64>,
    part: Option<f64>,
) -> Project {
    let mut project = Project::default();
    project
        .transact("build", |tx| {
            let page = tx.add_page("1")?;
            let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
            tx.place_symbol(
                page,
                key,
                Placement::at(Point::new(10.0, 10.0)),
                vec![Pin::new("L+", 0.0, 0.0)],
                SymbolRole::Device { device, main: true },
            )?;
            if let Some(v) = typed {
                tx.set_property(device, voltage_key, Some(Value::Float(v)))?;
            }
            if let Some(v) = part {
                let p = tx.add_part("Acme", "P1")?;
                tx.set_property(p, voltage_key, Some(Value::Float(v)))?;
                tx.assign_part(device, p)?;
            }
            Ok(())
        })
        .unwrap();
    project
}

fn found(project: &Project) -> Vec<Problem> {
    check(project)
        .into_iter()
        .filter(|p| p.kind == ProblemKind::PowerConverterVoltage)
        .collect()
}

const PSU: &str = "iec/supplies/power_supply_dc";
const DUAL: &str = "iec/supplies/power_supply_dual";
const TRAFO: &str = "iec/transformers/transformer_1ph";
const TRAFO_CT: &str = "iec/transformers/transformer_1ph_ct";

#[test]
fn a_supply_with_no_voltage_gets_an_information_finding() {
    let f = found(&build(PSU, "+MCC-T1", "output_voltage_v", None, None));
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].severity, Severity::Info);
    assert_eq!(
        f[0].message,
        "Power converter +MCC-T1 has no output voltage assigned"
    );
}

#[test]
fn a_voltage_typed_on_the_device_is_enough() {
    assert!(found(&build(PSU, "-T1", "output_voltage_v", Some(24.0), None)).is_empty());
}

#[test]
fn a_voltage_stated_by_the_part_is_enough() {
    assert!(found(&build(PSU, "-T1", "output_voltage_v", None, Some(24.0))).is_empty());
}

#[test]
fn transformers_and_dual_rails_are_judged_the_same_way() {
    assert_eq!(
        found(&build(TRAFO, "-T2", "secondary_voltage_v", None, None)).len(),
        1
    );
    assert!(
        found(&build(
            TRAFO,
            "-T2",
            "secondary_voltage_v",
            None,
            Some(24.0)
        ))
        .is_empty()
    );
    assert_eq!(
        found(&build(DUAL, "-T3", "output_voltage_v", None, None)).len(),
        1
    );
    assert_eq!(
        found(&build(TRAFO_CT, "-T4", "secondary_voltage_v", None, None)).len(),
        1
    );
    assert!(
        found(&build(
            TRAFO_CT,
            "-T4",
            "secondary_voltage_v",
            Some(48.0),
            None
        ))
        .is_empty()
    );
}

#[test]
fn a_frequency_drive_is_not_a_power_supply() {
    assert!(
        found(&build(
            "iec/drives/frequency_converter",
            "-T5",
            "output_voltage_v",
            None,
            None
        ))
        .is_empty()
    );
}
