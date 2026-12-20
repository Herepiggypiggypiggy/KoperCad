//! Link from the mechanical sizing to the electrical design: the sized motor power picks a
//! motor row of the catalogue; the design takes its currents from that row. A motor is never
//! guessed: a power without a catalogue row is reported and gets no motor data.

use novo_drive::sizing::crane_config::CraneSizing;
use novo_drive::sizing::drive_design::{MotorData, Rotor};
use std::collections::BTreeMap;

/// One motor row of the parts catalogue.
#[derive(Debug, Clone, PartialEq)]
pub struct MotorRow {
    pub name: String,
    pub power_kw: f64,
    pub current_fast_a: f64,
    pub current_slow_a: Option<f64>,
    pub rotor: Rotor,
}

/// The sizing line that gives the motor power of each motion.
const LINES: [(&str, &str); 3] = [
    ("bridge", "bridge.motor_kw"),
    ("crab", "trolley.motor_kw"),
    ("hoist", "hoist.motor_kw"),
];

/// A proposal: the chosen row per motion and the points to look at.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Proposal {
    pub motors: BTreeMap<String, MotorData>,
    pub names: BTreeMap<String, String>,
    pub problems: Vec<String>,
}

/// The smallest catalogue motor of at least the sized power, per motion.
pub fn propose_motors(sizing: &CraneSizing, catalogue: &[MotorRow]) -> Proposal {
    let mut out = Proposal::default();
    for (motion, key) in LINES {
        let Some(kw) = sizing.value(key) else {
            out.problems
                .push(format!("{motion}: the sizing gives no motor power"));
            continue;
        };
        let pick = catalogue
            .iter()
            .filter(|r| r.power_kw + 1e-9 >= kw && r.current_fast_a > 0.0)
            .min_by(|a, b| a.power_kw.total_cmp(&b.power_kw));
        match pick {
            Some(r) => {
                out.motors.insert(
                    motion.to_owned(),
                    MotorData {
                        current_fast_a: r.current_fast_a,
                        current_slow_a: r.current_slow_a,
                        rotor: r.rotor,
                    },
                );
                out.names.insert(motion.to_owned(), r.name.clone());
            }
            None => out.problems.push(format!(
                "{motion}: no catalogue motor of {kw} kW or more, choose one"
            )),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_drive::sizing::crane_config::{CraneInputs, size_crane_default};

    fn row(name: &str, kw: f64, a: f64) -> MotorRow {
        MotorRow {
            name: name.into(),
            power_kw: kw,
            current_fast_a: a,
            current_slow_a: Some(a / 3.0),
            rotor: Rotor::Conical,
        }
    }

    #[test]
    fn the_smallest_motor_that_is_big_enough_is_picked() {
        let s = size_crane_default(&CraneInputs::default()).unwrap();
        let hoist_kw = s.value("hoist.motor_kw").unwrap();
        let cat = vec![
            row("big", 55.0, 100.0),
            row("fit", hoist_kw, 20.0),
            row("small", 0.1, 1.0),
        ];
        let p = propose_motors(&s, &cat);
        assert_eq!(p.names.get("hoist").map(String::as_str), Some("fit"));
        assert_eq!(p.motors["hoist"].current_fast_a, 20.0);
    }

    #[test]
    fn a_power_without_a_row_is_reported_not_guessed() {
        let s = size_crane_default(&CraneInputs::default()).unwrap();
        let p = propose_motors(&s, &[row("tiny", 0.1, 1.0)]);
        assert!(p.motors.is_empty());
        assert_eq!(p.problems.len(), 3);
    }
}
