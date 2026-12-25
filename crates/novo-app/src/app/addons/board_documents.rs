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
        let report = format!(
            "Board documents\n{} circuits and {groups} group device(s), {:.1} kW connected.\nWritten to {}\n\
Sheets: Circuit schedule, Schedule per room, Group devices, User card. The values are read from the drawing, so \
a hand edit shows; a blank cell means the drawing gives none.",
            circuits.len(),
            watts / 1000.0,
            path.display()
        );
        self.wb.addons.sizing_title = Some("Board documents");
        self.wb.addons.sizing_report = Some(report);
    }
}
