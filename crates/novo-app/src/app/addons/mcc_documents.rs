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
        let outputs = novo_examples::lineup::documents(doc.project());
        let refs: Vec<&novo_reports::ReportOutput> = outputs.iter().collect();
        let Some((dir, stem)) = self.export_base() else {
            return;
        };
        let path = ours_or_free(
            &dir,
            &format!("{stem} lineup documents"),
            "xlsx",
            &self.wb.exports.sheets,
        );
        match novo_reports::xlsx_bytes(&refs) {
            Ok(bytes) => match super::super::pdf::write_replacing(&path, &bytes) {
                Ok(()) => {
                    self.wb.exports.sheets.insert(path.clone(), hash(&bytes));
                    self.message_file(format!("Exported {}", path.display()), &path);
                    self.wb.exports.last = Some(path.clone());
                }
                Err(e) => {
                    self.message(
                        Level::Error,
                        format!("Could not write the lineup documents: {e}"),
                    );
                    return;
                }
            },
            Err(e) => {
                self.message(
                    Level::Error,
                    format!("Could not build the lineup documents: {e}"),
                );
                return;
            }
        }
        let count = |st| feeders.iter().filter(|f| f.starter == st).count();
        let kw: f64 = feeders.iter().filter_map(|f| f.motor_kw).sum();
        let mut sections: Vec<&str> = feeders.iter().map(|f| f.section.as_str()).collect();
        sections.dedup();
        let report = format!(
            "Lineup documents\n{} feeders in {} section(s): {} direct on line, {} star-delta, {} on frequency drives, \
{kw:.1} kW of motors.\nWritten to {}\nSheets: Feeder schedule, Section schedule, Nameplates, Routine test records, Busbar schedule (when the configurator kept its answers). \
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
