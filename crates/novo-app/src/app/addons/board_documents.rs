//! The Building kit's board documents: the circuit schedule, the schedule per room, the group
//! devices and the user card of the open board, written as one Excel workbook next to the project
//! and summarised in the result card.

use novo_reports::board_docs;

use super::super::{Level, NovoApp};

impl NovoApp {
    pub(super) fn run_board_documents(&mut self) {
        let Some(doc) = self.backend.document() else {
            self.message(
                Level::Info,
                "The board documents need an open distribution board project.",
            );
            return;
        };
        let circuits = board_docs::circuits(doc.project());
        if circuits.is_empty() {
            self.message(
                Level::Info,
                "The open project has no circuit breakers to list. The documents read the breakers -F<n> \
and their loads +FLD-E<n>, as the board wizard names them.",
            );
            return;
        }
        let outputs = board_docs::board_documents(doc.project());
        let groups = board_docs::groups(doc.project()).len();
        let watts: f64 = circuits.iter().filter_map(|c| c.load_w).sum();
        let Some(path) = self.write_documents(&outputs, "board documents") else {
            return;
        };
        // The start of the circuit schedule, as written: the circuit, its breaker and its residual
        // current device, with the group device a circuit is behind.
        let schedule: Vec<String> = circuits
            .iter()
            .take(12)
            .map(|c| {
                let amps = c
                    .in_a
                    .map(|a| format!("{a:.0} A {}", c.curve))
                    .unwrap_or_default();
                let rcd = if c.rcd.is_empty() {
                    "no residual current device".to_owned()
                } else {
                    c.rcd.clone()
                };
                format!("-F{}  {}: {amps}, {rcd}", c.n, c.name)
            })
            .collect();
        let more = if circuits.len() > schedule.len() {
            format!(
                "\n... and {} more in the file",
                circuits.len() - schedule.len()
            )
        } else {
            String::new()
        };
        let report = format!(
            "Board documents\n{} circuits and {groups} group device(s), {:.1} kW connected.\nWritten to {}\n\
Sheets: Circuit schedule, Schedule per room, Group devices, User card. The values are read from the drawing, so \
a hand edit shows; a blank cell means the drawing gives none.\n\nCircuit schedule:\n{}{more}",
            circuits.len(),
            watts / 1000.0,
            path.display(),
            schedule.join("\n")
        );
        self.wb.addons.sizing_title = Some("Board documents");
        self.wb.addons.sizing_report = Some(report);
    }
}

impl NovoApp {
    /// The inspection report: the measured values per way against the program's calculation, as
    /// one Excel workbook; the measured values are kept in the project for the next time.
    pub(super) fn run_board_inspection(&mut self, get: &dyn Fn(&str) -> serde_json::Value) {
        use novo_examples::board::inspection::{Limits, Measured, encode, inspect, report};
        let Some(doc) = self.backend.document() else {
            self.message(
                Level::Info,
                "The inspection report needs an open distribution board project.",
            );
            return;
        };
        // A value of 0 is a value not measured (or no limit entered).
        let some = |v: &serde_json::Value, key: &str| {
            v.get(key)
                .and_then(serde_json::Value::as_f64)
                .filter(|x| *x > 0.0)
        };
        let measured: Vec<Measured> = get("measured")
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| {
                        Some(Measured {
                            way: some(r, "way")? as u32,
                            insulation_mohm: some(r, "insulation_mohm"),
                            zs_ohm: some(r, "zs_ohm"),
                            rcd_trip_ma: some(r, "rcd_trip_ma"),
                            rcd_trip_ms: some(r, "rcd_trip_ms"),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        if measured.is_empty() {
            self.message(
                Level::Error,
                "Enter the measured values of at least one way (its number is the breaker -F<n>).",
            );
            return;
        }
        let limits = Limits {
            insulation_mohm_min: get("insulation_min_mohm").as_f64().filter(|x| *x > 0.0),
            rcd_trip_ms_max: get("rcd_max_ms").as_f64().filter(|x| *x > 0.0),
        };
        let lines = inspect(doc.project(), &measured, &limits);
        let unknown: Vec<String> = lines
            .iter()
            .filter(|l| l.name.is_empty())
            .map(|l| format!("F{}", l.way))
            .collect();
        if !unknown.is_empty() {
            // An error keeps the form open with the typed rows (PW-B-244).
            self.message(
                Level::Error,
                format!(
                    "No breaker {} in the open board; nothing was written.",
                    unknown.join(", ")
                ),
            );
            return;
        }
        let output = report(&lines, &limits);
        let Some(path) = self.write_documents(&[output], "inspection report") else {
            return;
        };
        let problems = lines.iter().filter(|l| l.problem).count();
        let text = encode(&measured);
        self.edit_project("Inspection values", |tx| {
            novo_checks::standards::set_info_property(
                tx,
                "board.inspection",
                Some(text.clone().into()),
            )
        });
        self.wb.addons.sizing_title = Some("Inspection report");
        self.wb.addons.sizing_report = Some(format!(
            "Inspection report\n{} way(s) measured, {problems} with a value worse than calculated or beyond an entered limit.\nWritten to {}\n\
Loop impedance is compared with the value the program calculated; insulation and residual current values are judged only against limits you enter (the standard's limits are not held).",
            lines.len(),
            path.display()
        ));
    }
}
