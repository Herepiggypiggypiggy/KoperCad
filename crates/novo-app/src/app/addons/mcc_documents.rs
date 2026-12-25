//! The MCC kit's lineup documents: the feeder schedule, the section schedule and the nameplate
//! sheet of the open lineup, written as one Excel workbook next to the project (or in the chosen
//! output folder) and summarised in the result card.

use novo_reports::lineup_docs::{self, Starter};

use super::super::sheets::{hash, ours_or_free};
use super::super::{Level, NovoApp};

impl NovoApp {
    pub(super) fn run_mcc_lineup_documents(&mut self) {
        let Some(doc) = self.backend.document() else {
            self.message(
                Level::Info,
                "The lineup documents need an open lineup project.",
            );
            return;
        };
        let feeders = lineup_docs::feeders(doc.project());
        if feeders.is_empty() {
            self.message(
                Level::Info,
                "The open project has no motor feeders to list. The documents read the motor protection \
-Q<n> of each feeder, as the MCC lineup configurator names them.",
            );
            return;
        }
        let outputs = lineup_docs::lineup_documents(doc.project());
        let Some(path) = self.write_documents(&outputs, "lineup documents") else {
            return;
        };
        let count = |st| feeders.iter().filter(|f| f.starter == st).count();
        let kw: f64 = feeders.iter().filter_map(|f| f.motor_kw).sum();
        let mut sections: Vec<&str> = feeders.iter().map(|f| f.section.as_str()).collect();
        sections.dedup();
        let report = format!(
            "Lineup documents\n{} feeders in {} section(s): {} direct on line, {} star-delta, {} on frequency drives, \
{kw:.1} kW of motors.\nWritten to {}\nSheets: Feeder schedule, Section schedule, Nameplates. \
The articles are those of the project; values come from the parts, a blank cell means the part gives none.",
            feeders.len(),
            sections.len(),
            count(Starter::DirectOnLine),
            count(Starter::StarDelta),
            count(Starter::Drive),
            path.display()
        );
        self.wb.addons.sizing_title = Some("Lineup documents");
        self.wb.addons.sizing_report = Some(report);
    }

    /// Writes report tables as one Excel workbook next to the project (or in the chosen output
    /// folder), `<project> <what>.xlsx`, and says so. `None` when it could not be written.
    pub(in crate::app) fn write_documents(
        &mut self,
        outputs: &[novo_reports::ReportOutput],
        what: &str,
    ) -> Option<std::path::PathBuf> {
        let refs: Vec<&novo_reports::ReportOutput> = outputs.iter().collect();
        let (dir, stem) = self.export_base()?;
        let path = ours_or_free(
            &dir,
            &format!("{stem} {what}"),
            "xlsx",
            &self.wb.exports.sheets,
        );
        let written = novo_reports::xlsx_bytes(&refs)
            .map_err(|e| format!("Could not build the {what}: {e}"))
            .and_then(|bytes| {
                super::super::pdf::write_replacing(&path, &bytes)
                    .map(|()| hash(&bytes))
                    .map_err(|e| format!("Could not write the {what}: {e}"))
            });
        match written {
            Ok(h) => {
                self.wb.exports.sheets.insert(path.clone(), h);
                self.message_file(format!("Exported {}", path.display()), &path);
                self.wb.exports.last = Some(path.clone());
                Some(path)
            }
            Err(why) => {
                self.message(Level::Error, why);
                None
            }
        }
    }

    /// The way back from Excel: a feeder schedule file becomes a new lineup through the same path
    /// as the configurator's table. A file that cannot be read or drawn is refused in words.
    pub(super) fn run_mcc_lineup_import(&mut self, get: &dyn Fn(&str) -> serde_json::Value) {
        use novo_examples::lineup::{SupplyInput, feeder_rows_from_table};
        let path = get("file")
            .as_str()
            .unwrap_or("")
            .trim()
            .trim_matches('"')
            .to_owned();
        if path.is_empty() {
            self.message(
                Level::Info,
                "Type the path of the feeder schedule file first.",
            );
            return;
        }
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                self.message(Level::Error, format!("Could not read {path}: {e}"));
                return;
            }
        };
        let rows = novo_reports::lineup_docs::read_table(&bytes)
            .and_then(|t| feeder_rows_from_table(&t).map_err(|e| e.0));
        let rows = match rows {
            Ok(r) => r,
            Err(why) => {
                self.message(
                    Level::Error,
                    format!("The feeder schedule could not be used: {why}"),
                );
                return;
            }
        };
        let supply = SupplyInput {
            id: "mcc-lineup".into(),
            name: "Motor control centre (imported)".into(),
            plant: "=MCC".into(),
            short_circuit_ka: get("short_circuit_ka").as_f64().unwrap_or(25.0),
            diversity: get("diversity").as_f64().unwrap_or(0.7),
        };
        self.new_mcc_lineup(&rows, &supply);
    }
}
