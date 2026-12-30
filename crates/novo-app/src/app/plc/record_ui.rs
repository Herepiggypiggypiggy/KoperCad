//! The "Record with the signals" section of the PLC program window: which program variables the
//! signal recorder draws next to the coils, contacts and motors, on the same time axis. The
//! recording itself is `novo_sim::recorder` (`sample_program`); this file picks the variables and
//! reads them while the program runs.

use std::collections::BTreeMap;

use eframe::egui;
use novo_sim::program::{Reading, Runtime, Value};
use novo_sim::recorder::ProgramValue;
use novo_theme::widgets;

/// Which variables the user turned on or off against the default (the ones at a direct address
/// are recorded, the rest are not).
#[derive(Default)]
pub(super) struct RecordSel {
    chosen: BTreeMap<String, bool>,
}

impl RecordSel {
    fn is_on(&self, r: &Reading) -> bool {
        self.chosen.get(&r.name).copied().unwrap_or(r.addressed)
    }

    /// The values to hand to the recorder this frame.
    pub(super) fn values(&self, rt: &Runtime) -> Vec<(String, ProgramValue)> {
        rt.readings()
            .into_iter()
            .filter(|r| self.is_on(r))
            .map(|r| {
                let v = match r.value {
                    Value::Bool(b) => ProgramValue::Bool(b),
                    other => ProgramValue::Number(other.as_real()),
                };
                (r.name, v)
            })
            .collect()
    }
}

pub(super) fn section(ui: &mut egui::Ui, st: &mut RecordSel, rt: Option<&Runtime>) {
    let readings = rt.map(Runtime::readings).unwrap_or_default();
    let on = readings.iter().filter(|r| st.is_on(r)).count();
    let summary = if rt.is_some() {
        format!("{on} of {} variables", readings.len())
    } else {
        "run the program first".to_owned()
    };
    widgets::collapsing_section(
        ui,
        "plc_record",
        "Record with the signals",
        &summary,
        false,
        |ui| {
            ui.weak(
            "Ticked variables are drawn in the signal recorder (Recorder button on the Live potentials card) as rows under \"PLC program\", on the same time axis as the coils, contacts and motors, so a program output and the coil it drives can be read against each other. Switches become digital rows, numbers analog traces. Variables at a direct address are on to begin with.",
        );
            if readings.is_empty() {
                ui.label("No variables yet: the program has to be running.");
                return;
            }
            ui.horizontal(|ui| {
                if ui.small_button("All").clicked() {
                    for r in &readings {
                        st.chosen.insert(r.name.clone(), true);
                    }
                }
                if ui.small_button("None").clicked() {
                    for r in &readings {
                        st.chosen.insert(r.name.clone(), false);
                    }
                }
                if ui.small_button("Addressed only").clicked() {
                    st.chosen.clear();
                }
            });
            for r in &readings {
                let mut is = st.is_on(r);
                let label = if r.addressed {
                    format!("{} (I/O)", r.name)
                } else {
                    r.name.clone()
                };
                if ui.checkbox(&mut is, label).changed() {
                    st.chosen.insert(r.name.clone(), is);
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_sim::program::Program;

    fn runtime() -> Runtime {
        let p = Program::parse(
            "PROGRAM P\nVAR a AT %IX0.0 : BOOL; q AT %QX0.0 : BOOL; n : INT; t : REAL; s : STRING; END_VAR\nn := n + 1;\nq := a;\nEND_PROGRAM",
        )
        .unwrap();
        let mut rt = Runtime::new(p);
        rt.scan(10_000).unwrap();
        rt
    }

    #[test]
    fn addressed_variables_are_on_by_default_and_text_is_never_offered() {
        let rt = runtime();
        let st = RecordSel::default();
        let names: Vec<String> = st.values(&rt).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["a", "q"]);
        assert!(rt.readings().iter().all(|r| r.name != "s"));
    }

    #[test]
    fn a_choice_overrides_the_default_and_numbers_are_numbers() {
        let rt = runtime();
        let mut st = RecordSel::default();
        st.chosen.insert("n".into(), true);
        st.chosen.insert("a".into(), false);
        let v = st.values(&rt);
        assert_eq!(v.len(), 2);
        assert!(v.contains(&("n".to_owned(), ProgramValue::Number(1.0))));
        assert!(
            v.iter()
                .any(|(n, v)| n == "q" && *v == ProgramValue::Bool(false))
        );
    }
}
