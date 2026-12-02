//! `export bom | devices | wires | ... | reports | wirecut | labels`: the report exports.
use std::io::Write;
use std::path::{Path, PathBuf};

use novo_py::ReportFormat;
use novo_reports::CsvOptions;

use crate::cli::{LabelArgs, ReportArgs};
use crate::commands::{print, read_machine, write_output};
use crate::{Failure, exit};

/// Writes reports (`ids`; every report when empty) to `output` as .xlsx or
/// .csv, or one report as CSV to `out` when there is no output path.
pub(crate) fn export_reports(
    file: &Path,
    ids: &[&str],
    args: &ReportArgs,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let project = read_machine(file)?;
    let usage = |e: novo_py::ScriptError| Failure::new(exit::USAGE, e.to_string());
    let csv = CsvOptions {
        delimiter: args.delimiter.unwrap_or(','),
        excel_safe: !args.plain_text,
        text_formula: !args.apostrophe,
        ..CsvOptions::default()
    };
    match &args.output {
        Some(path) => {
            if novo_py::is_project_path(path) {
                // Say why before complaining about the file type.
                return write_output(file, path, &[], out).map(|()| exit::OK);
            }
            let format = match ReportFormat::from_path(path).map_err(usage)? {
                ReportFormat::Csv(_) => ReportFormat::Csv(csv),
                xlsx => xlsx,
            };
            let bytes = novo_py::report_bytes_in(&project, ids, format, args.language.as_deref())
                .map_err(usage)?;
            write_output(file, path, &bytes, out)?;
            // A CSV of nothing is only the byte order mark: say so, so an
            // empty file is not taken for a failed export.
            if matches!(format, ReportFormat::Csv(_)) && bytes.len() <= 3 {
                print(out, "Nothing to list in this project: the file has no rows")?;
            }
        }
        None => {
            // On a terminal or in a pipe a byte order mark is only noise.
            let format = ReportFormat::Csv(CsvOptions { bom: false, ..csv });
            let bytes = novo_py::report_bytes_in(&project, ids, format, args.language.as_deref())
                .map_err(usage)?;
            out.write_all(&bytes)
                .map_err(|e| Failure::new(exit::WRITE, format!("cannot write output: {e}")))?;
        }
    }
    Ok(exit::OK)
}

/// The wire production export: the plain job file as CSV (to a `.csv` path
/// or standard output), the whole report as a workbook for `.xlsx`.
pub(crate) fn export_wirecut(args: &ReportArgs, out: &mut dyn Write) -> Result<i32, Failure> {
    let csv_path = args
        .output
        .as_ref()
        .is_none_or(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")));
    if !csv_path {
        return export_reports(&args.file, &["wirecut"], args, out);
    }
    let project = read_machine(&args.file)?;
    let jobs = novo_reports::wire_cut_jobs(&project);
    // The same job file as the app writes: `;` and a byte order mark in a
    // file, nothing but the plain header and rows on standard output. Like
    // the app, no file is written when there is nothing to cut.
    if jobs.is_empty() && args.output.is_some() {
        print(out, "No wires to cut yet: connect two device pins")?;
        return Ok(exit::OK);
    }
    let options = CsvOptions {
        delimiter: args
            .delimiter
            .unwrap_or(if args.output.is_some() { ';' } else { ',' }),
        bom: args.output.is_some(),
        ..CsvOptions::default()
    };
    let text = novo_reports::wire_cut_csv(&jobs, &options);
    match &args.output {
        Some(path) => write_output(&args.file, path, text.as_bytes(), out)?,
        None => out
            .write_all(text.as_bytes())
            .map_err(|e| Failure::new(exit::WRITE, format!("cannot write output: {e}")))?,
    }
    Ok(exit::OK)
}

pub(crate) fn export_labels(args: &LabelArgs, out: &mut dyn Write) -> Result<i32, Failure> {
    let usage = |m: String| Failure::new(exit::USAGE, m);
    let layout = novo_reports::LabelLayout::parse(&args.layout).ok_or_else(|| {
        usage(format!(
            "unknown label layout `{}` (generic or brother)",
            args.layout
        ))
    })?;
    for kind in &args.kinds {
        if !novo_reports::Labels::KINDS.contains(&kind.as_str()) {
            return Err(usage(format!(
                "unknown label kind `{kind}` ({})",
                novo_reports::Labels::KINDS.join(", ")
            )));
        }
    }
    if layout == novo_reports::LabelLayout::Brother && args.kinds.len() != 1 {
        return Err(usage(format!(
            "the brother layout holds one kind of label per file: pick one with -k ({})",
            novo_reports::Labels::KINDS.join(", ")
        )));
    }
    let project = read_machine(&args.file)?;
    let labels = novo_reports::Report::generate(&novo_reports::Labels, &project);
    let kinds: Vec<&str> = args.kinds.iter().map(String::as_str).collect();
    let mut text = novo_reports::labels_csv(&labels, &kinds, layout);
    match &args.output {
        Some(path) => {
            if novo_py::is_project_path(path) {
                return write_output(&args.file, path, &[], out).map(|()| exit::OK);
            }
            // The file is a CSV job file; a workbook or PDF name would hold
            // CSV bytes under the wrong type.
            if path.extension().is_some_and(|e| {
                ["xlsx", "xlsm", "xls", "pdf"]
                    .iter()
                    .any(|x| e.eq_ignore_ascii_case(x))
            }) {
                return Err(usage(format!(
                    "labels are written as CSV: give an output ending in .csv, not {}",
                    path.display()
                )));
            }
            write_output(&args.file, path, text.as_bytes(), out)?;
        }
        None => {
            // A byte order mark is only noise on a terminal or in a pipe.
            if let Some(stripped) = text.strip_prefix('\u{feff}') {
                text = stripped.to_owned();
            }
            out.write_all(text.as_bytes())
                .map_err(|e| Failure::new(exit::WRITE, format!("cannot write output: {e}")))?;
        }
    }
    Ok(exit::OK)
}

/// `export reports`: every report in one workbook.
pub(crate) fn workbook(
    file: PathBuf,
    output: PathBuf,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let args = ReportArgs {
        file,
        output: Some(output),
        delimiter: Some(','),
        plain_text: false,
        apostrophe: false,
        language: None,
    };
    if !matches!(
        args.output.as_deref().map(ReportFormat::from_path),
        Some(Ok(ReportFormat::Xlsx))
    ) {
        return Err(Failure::new(
            exit::USAGE,
            "`kopercad-cli export reports` writes one workbook: give an .xlsx output",
        ));
    }
    export_reports(&args.file, &[], &args, out)
}
