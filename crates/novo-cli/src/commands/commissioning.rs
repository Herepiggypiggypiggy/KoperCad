//! `kopercad-cli commissioning-report`.
use std::io::Write;
use std::path::Path;

use novo_reports::CsvOptions;
use novo_storage::ProjectFile;

use crate::commands::{read_failure, write_output};
use crate::{Failure, exit};

/// The commissioning report of `file`: its ticked checks from the
/// `commissioning` document, or an untouched list when nothing was ticked
/// yet.
pub(crate) fn commissioning_report(
    file: &Path,
    output: Option<&Path>,
    delimiter: char,
    language: Option<&str>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let handle = ProjectFile::read_only(file).map_err(|e| read_failure(file, &e))?;
    let project = handle.load().map_err(|e| read_failure(file, &e))?;
    let json = handle
        .sidecar("commissioning")
        .map_err(|e| read_failure(file, &e))?;
    let store = match json {
        None => novo_commissioning::CommissioningStore::new(),
        Some(json) => novo_commissioning::CommissioningStore::from_json(&json).map_err(|e| {
            Failure::new(
                exit::READ,
                format!(
                    "cannot read the commissioning data of {}: {e}",
                    file.display()
                ),
            )
        })?,
    };
    let input = novo_commissioning::to_report_input(
        &project,
        &store,
        novo_reports::commissioning::default_sign_offs(""),
    );
    let report = novo_reports::commissioning::commissioning_report(&input);
    let translator = novo_py::report_translator(&project, language)
        .map_err(|e| Failure::new(exit::USAGE, e.to_string()))?;
    let csv = CsvOptions {
        delimiter,
        ..CsvOptions::default()
    };
    let options = novo_pdf::ReportPdfOptions {
        title: format!("{}, commissioning", project.info().name),
        language: translator.clone(),
        ..Default::default()
    };
    match output {
        Some(path) => {
            let format = match novo_pdf::ReportFileFormat::from_path(path) {
                Some(novo_pdf::ReportFileFormat::Csv(_)) => novo_pdf::ReportFileFormat::Csv(csv),
                Some(format) => format,
                None => {
                    return Err(Failure::new(
                        exit::USAGE,
                        "give an output ending in .pdf, .csv or .xlsx",
                    ));
                }
            };
            let bytes = novo_pdf::report_bytes(&report, format, &options)
                .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
            write_output(file, path, &bytes, out)?;
        }
        None => {
            let csv = CsvOptions { bom: false, ..csv };
            let report = novo_reports::i18n::translate_output(&report, &translator);
            out.write_all(novo_reports::to_csv(&report, &csv).as_bytes())
                .map_err(|e| Failure::new(exit::WRITE, format!("cannot write output: {e}")))?;
        }
    }
    Ok(exit::OK)
}
