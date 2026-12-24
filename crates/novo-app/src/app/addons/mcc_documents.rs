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
        let Some(path) = self.write_documents(&outputs, "lineup documents") else {
            return;
        };
        let count = |st| feeders.iter().filter(|f| f.starter == st).count();
        let kw: f64 = feeders.iter().filter_map(|f| f.motor_kw).sum();
        let mut sections: Vec<&str> = feeders.iter().map(|f| f.section.as_str()).collect();
        sections.dedup();
        let report = format!(
            "Lineup documents\n{} feeders in {} section(s): {} direct on line, {} star-delta, {} on frequency drives, \
{kw:.1} kW of motors.\nWritten to {}\nSheets: Feeder schedule, Section schedule, Nameplates, Unit data sheets, Routine test records, Busbar schedule (when the configurator kept its answers). \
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
    pub(super) fn write_documents(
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

    /// Rebalancing: the feeders of the open lineup spread evenly over its sections by connected
    /// kW. Shows the before and after and writes a feeder schedule workbook that the schedule
    /// import turns into the rebalanced lineup. The open project is not changed.
    pub(super) fn run_mcc_lineup_rebalance(&mut self) {
        use novo_examples::lineup::{feeder_rows_from_table, rebalance};
        use novo_reports::lineup_docs::{self, Starter};
        use novo_reports::{Cell, Column, ReportOutput, Section};
        let Some(doc) = self.backend.document() else {
            self.message(Level::Info, "Rebalancing needs an open lineup project.");
            return;
        };
        let feeders = lineup_docs::feeders(doc.project());
        let sheet = lineup_docs::feeder_schedule(&feeders);
        let mut table = vec![
            sheet.sections[0]
                .columns
                .iter()
                .map(|c| c.header.clone())
                .collect(),
        ];
        table.extend(sheet.sections[0].text_rows());
        let rows = match feeder_rows_from_table(&table) {
            Ok(rows) => rows,
            Err(e) => {
                self.message(Level::Info, format!("Nothing to rebalance: {}", e.0));
                return;
            }
        };
        let result = match rebalance(&rows) {
            Ok(r) => r,
            Err(e) => {
                self.message(Level::Info, format!("Nothing to rebalance: {}", e.0));
                return;
            }
        };
        let mut s = Section::new(
            "feeders",
            "Feeder schedule",
            vec![
                Column::new("section", "Section", 18.0),
                Column::new("feeder", "Feeder", 28.0),
                Column::new("starter", "Starter", 16.0),
                Column::new("kw", "Motor kW", 10.0).right(),
                Column::new("cable", "Cable m", 9.0).right(),
            ],
        );
        for r in &result.rows {
            let starter = match r.starter.as_str() {
                "drive" => Starter::Drive,
                "star-delta" => Starter::StarDelta,
                _ => Starter::DirectOnLine,
            };
            s.push(
                vec![
                    Cell::text(r.section.clone()),
                    Cell::text(r.name.clone()),
                    Cell::text(starter.text()),
                    Cell::Number(r.power_kw),
                    Cell::Number(r.length_m),
                ],
                vec![],
            );
        }
        let out = ReportOutput {
            report: "lineup-rebalanced".into(),
            title: "Rebalanced feeder schedule".into(),
            revision: 0,
            sections: vec![s],
        };
        let Some((dir, stem)) = self.export_base() else {
            return;
        };
        let path = ours_or_free(
            &dir,
            &format!("{stem} rebalanced feeders"),
            "xlsx",
            &self.wb.exports.sheets,
        );
        let written = novo_reports::xlsx_bytes(&[&out])
            .map_err(|e| e.to_string())
            .and_then(|b| {
                super::super::pdf::write_replacing(&path, &b).map_err(|e| e.to_string())?;
                Ok(hash(&b))
            });
        let mut report = String::from("Rebalanced lineup (connected kW, planning values)\n");
        for (b, a) in result.before.iter().zip(&result.after) {
            report.push_str(&format!(
                "{}: {} feeders {:.1} kW -> {} feeders {:.1} kW\n",
                b.title, b.feeders, b.kw, a.feeders, a.kw
            ));
        }
        match written {
            Ok(h) => {
                self.wb.exports.sheets.insert(path.clone(), h);
                self.message_file(format!("Exported {}", path.display()), &path);
                report.push_str(&format!(
                    "Written to {}\nCreate the rebalanced lineup from it with \"MCC lineup from a feeder schedule\". The open project is unchanged. Heat is checked in the heat window afterwards.",
                    path.display()
                ));
            }
            Err(e) => report.push_str(&format!("The workbook could not be written: {e}")),
        }
        self.wb.addons.sizing_title = Some("Lineup rebalancing");
        self.wb.addons.sizing_report = Some(report);
    }
}
