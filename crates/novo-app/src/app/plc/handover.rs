//! The PLC handover workbook, written next to the project from the workbench's Deliver step.

use crate::app::{Level, NovoApp};

impl NovoApp {
    pub(super) fn write_plc_handover(&mut self) {
        let Some(doc) = self.backend.document() else {
            return;
        };
        let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
        let outputs = novo_reports::plc_handover::plc_handover(doc.project(), library);
        if outputs.is_empty() {
            self.message(Level::Info, "The project has no PLC cards to list.");
            return;
        }
        self.write_documents(&outputs, "PLC I-O check");
    }
}
