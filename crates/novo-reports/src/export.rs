//! Excel (`.xlsx`) and CSV export of report output.
//!
//! Export is never blocked: whatever the reports hold is written. Numbers
//! are written as numbers, so quantities can be summed in the spreadsheet.

use std::path::Path;

use rust_xlsxwriter::{DocProperties, ExcelDateTime, Format, Workbook, XlsxError};

use crate::table::{Cell, ReportOutput, Section};

/// Why an export failed (only writing can fail).
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("Excel export failed: {0}")]
    Xlsx(#[from] XlsxError),
    #[error("could not write the export: {0}")]
    Io(#[from] std::io::Error),
}

/// A sheet name Excel accepts: at most 31 characters, none of `[]:*?/\`,
/// unique within the workbook (`Wire list (2)`).
fn sheet_name(title: &str, taken: &[String]) -> String {
    let chars: Vec<char> = title.chars().collect();
    let mut clean = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !"[]:*?/\\".contains(c) {
            clean.push(c);
        } else if c == '/'
            && i > 0
            && chars[i - 1].is_alphanumeric()
            && chars.get(i + 1).is_some_and(|n| n.is_alphanumeric())
        {
            // "I/O list" reads as "IO list", not "I_O list".
        } else {
            clean.push('_');
        }
    }
    // Excel rejects a leading or trailing apostrophe (also after cutting to
    // 31 characters) and the reserved name `History`.
    let tidy = |s: &str| s.trim().trim_matches('\'').trim().to_owned();
    let clean = tidy(&clean.chars().take(31).collect::<String>());
    let base: String = if clean.is_empty() || clean.eq_ignore_ascii_case("history") {
        format!(
            "{} report",
            if clean.is_empty() { "Untitled" } else { &clean }
        )
    } else {
        clean
    };
    let mut name = base.clone();
    let mut n = 2;
    while taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
        let suffix = format!(" ({n})");
        let keep = 31 - suffix.chars().count();
        name = tidy(&base.chars().take(keep).collect::<String>()) + &suffix;
        n += 1;
    }
    name
}

/// Writes reports as one workbook, one sheet per report in the given order.
/// A sheet holds its sections one below the other: section title (when the
/// report has several), bold header row, rows, a blank row. With one
/// section the header row is frozen.
///
/// Output is deterministic: the workbook's creation date is fixed instead
/// of the current time, so the same reports always give the same bytes
/// (exports can be compared, cached and diffed).
pub fn xlsx_bytes(reports: &[&ReportOutput]) -> Result<Vec<u8>, ExportError> {
    let mut workbook = Workbook::new();
    let created = ExcelDateTime::from_ymd(2000, 1, 1)?;
    workbook.set_properties(&DocProperties::new().set_creation_datetime(&created));
    let bold = Format::new().set_bold();
    let mut taken: Vec<String> = Vec::new();
    for report in reports {
        // The production workbook: each table is a sheet of its own, so it
        // can be sorted and filtered, instead of tables stacked on one sheet.
        if report.report == crate::WireCut::ID && report.sections.len() > 1 {
            for section in &report.sections {
                let short = section_sheet_title(section);
                let name = sheet_name(&short, &taken);
                let sheet = workbook.add_worksheet();
                sheet.set_name(&name)?;
                taken.push(name);
                write_sheet(sheet, report, &[section], &bold)?;
            }
            continue;
        }
        let name = sheet_name(&report.title, &taken);
        let sheet = workbook.add_worksheet();
        sheet.set_name(&name)?;
        taken.push(name);
        let all: Vec<&crate::Section> = report.sections.iter().collect();
        write_sheet(sheet, report, &all, &bold)?;
    }
    if reports.is_empty() {
        workbook.add_worksheet();
    }
    Ok(workbook.save_to_buffer()?)
}

/// The first part of a section title, for a sheet name.
fn section_sheet_title(section: &crate::Section) -> String {
    let t = section.title.split(" · ").next().unwrap_or(&section.title);
    let t = if t.is_empty() { &section.key } else { t };
    t.to_owned()
}

/// Writes `sections` one below the other on `sheet`.
fn write_sheet(
    sheet: &mut rust_xlsxwriter::Worksheet,
    report: &ReportOutput,
    sections: &[&crate::Section],
    bold: &Format,
) -> Result<(), ExportError> {
    let titled = sections.len() > 1;
    let mut widths: Vec<usize> = Vec::new();
    let mut row: u32 = 0;
    for section in sections {
        if titled {
            let title = if section.title.is_empty() {
                report.title.clone()
            } else {
                data_title(&section.title)
            };
            sheet.write_string_with_format(row, 0, excel_text(&title), bold)?;
            row += 1;
        }
        for (c, column) in section.columns.iter().enumerate() {
            let c16 = col(c)?;
            sheet.write_string_with_format(row, c16, excel_text(&column.header), bold)?;
            widen(&mut widths, c, column.header.chars().count());
        }
        if !titled {
            sheet.set_freeze_panes(row + 1, 0)?;
        }
        row += 1;
        for data in &section.rows {
            for (c, cell) in data.cells.iter().enumerate() {
                let c16 = col(c)?;
                match cell {
                    Cell::Empty => continue,
                    Cell::Text(text) => {
                        sheet.write_string(row, c16, excel_text(text))?;
                    }
                    Cell::Int(value) => {
                        sheet.write_number(row, c16, *value as f64)?;
                    }
                    Cell::Number(value) => {
                        sheet.write_number(row, c16, *value)?;
                    }
                }
                widen(&mut widths, c, cell.to_string().chars().count());
            }
            row += 1;
        }
        row += 1;
    }
    if let Some(note) = trailing_note(report) {
        sheet.write_string(row, 0, excel_text(&note))?;
    }
    for (c, chars) in widths.into_iter().enumerate() {
        sheet.set_column_width(col(c)?, (chars + 2).clamp(6, 60) as f64)?;
    }
    Ok(())
}

/// [`xlsx_bytes`] written to a file. The workbook is written next to the
/// target first and then renamed over it, so a failed export never leaves a
/// truncated file in place of the previous one.
pub fn save_xlsx(reports: &[&ReportOutput], path: impl AsRef<Path>) -> Result<(), ExportError> {
    let path = path.as_ref();
    let bytes = xlsx_bytes(reports)?;
    let mut temp = path.as_os_str().to_owned();
    temp.push(".partial");
    let temp = std::path::PathBuf::from(temp);
    let written = std::fs::write(&temp, bytes).and_then(|()| std::fs::rename(&temp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    Ok(written?)
}

/// The sentence a one-section report keeps under its table in a file
/// export. Several sections carry their titles above each table; a single
/// table starts with its header row (spreadsheets and import filters want
/// that), so a title that says something the columns do not, such as the
/// wire list's "supply and PE leads: see Wire production", goes below it.
fn trailing_note(report: &ReportOutput) -> Option<String> {
    match report.sections.as_slice() {
        [only] if !only.title.is_empty() && only.title != report.title => {
            Some(data_title(&only.title))
        }
        _ => None,
    }
}

/// A section title as a data file takes it: without the advice about door wire lengths, which
/// depends on the cabinet and is for the person reading the screen or the print. The sentence
/// starts with the same words in every report language, and holds no full stop.
fn data_title(title: &str) -> String {
    match title.find(crate::wires::DOOR_NOTE_START) {
        Some(at) => {
            let after = at + crate::wires::DOOR_NOTE_START.len();
            let end = title[after..].find(". ").map_or(title.len(), |n| after + n);
            format!("{}{}", &title[..at], &title[end..])
        }
        None => title.to_owned(),
    }
}

/// Excel's limit on the characters in one cell.
const EXCEL_CELL_CHARS: usize = 32_767;

/// Text as Excel takes it: cut to the cell limit so an oversized cell never
/// blocks the export, and the cut says so at its end, with how much is
/// missing (the CSV export keeps everything).
fn excel_text(text: &str) -> String {
    let total = text.chars().count();
    if total <= EXCEL_CELL_CHARS {
        return text.to_owned();
    }
    // The notice counts the missing characters, which depend on its own
    // length: reserve room for the longest form (a ten digit count).
    let reserve = cut_notice(usize::MAX).chars().count();
    let keep = EXCEL_CELL_CHARS - reserve;
    let mut cut: String = text.chars().take(keep).collect();
    cut.push_str(&cut_notice(total - keep));
    cut
}

fn cut_notice(missing: usize) -> String {
    format!(
        "… [cut: {missing} more characters, Excel cells hold {EXCEL_CELL_CHARS}; export CSV for all]"
    )
}

fn col(index: usize) -> Result<u16, XlsxError> {
    u16::try_from(index).map_err(|_| XlsxError::RowColumnLimitError)
}

fn widen(widths: &mut Vec<usize>, column: usize, chars: usize) {
    if widths.len() <= column {
        widths.resize(column + 1, 0);
    }
    widths[column] = widths[column].max(chars);
}

/// How to write CSV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CsvOptions {
    /// `,` by default; `;` is what Excel expects in locales with a decimal
    /// comma (German, Dutch).
    pub delimiter: char,
    /// Start with a UTF-8 byte order mark so Excel reads `mm²` correctly.
    pub bom: bool,
    /// Keep spreadsheets from evaluating text as a formula. Text starting
    /// with `=`, `+`, `-`, `@`, tab or CR (every device tag: `-K1`,
    /// `=A1+CAB-K1`) is written as the text formula `="-K1"`, which Excel
    /// shows as plain `-K1`; with `text_formula` off it gets a leading `'`
    /// instead, which Excel shows. Programs other than a spreadsheet see the
    /// wrapper (or the apostrophe): turn this off for CSV they read. Numbers
    /// are never changed. Not yet verified in real Excel on Windows.
    pub excel_safe: bool,
    /// With `excel_safe`: write guarded text as `="..."` (clean in Excel);
    /// off, with a leading apostrophe.
    pub text_formula: bool,
}

impl Default for CsvOptions {
    fn default() -> Self {
        CsvOptions {
            delimiter: ',',
            bom: true,
            excel_safe: true,
            text_formula: true,
        }
    }
}

/// A text field as written, neutralised when `excel_safe` asks for it.
fn csv_text(text: &str, options: &CsvOptions) -> String {
    if options.excel_safe && novo_util::csv::needs_guard(text) {
        novo_util::csv::guard(text, options.text_formula)
    } else {
        text.to_owned()
    }
}

fn csv_line(fields: impl IntoIterator<Item = String>, options: &CsvOptions, out: &mut String) {
    let line: Vec<String> = fields
        .into_iter()
        .map(|f| novo_util::csv::field(&f, options.delimiter))
        .collect();
    out.push_str(&line.join(&options.delimiter.to_string()));
    out.push_str("\r\n");
}

fn csv_section(section: &Section, options: &CsvOptions, out: &mut String) {
    csv_line(
        section.columns.iter().map(|c| csv_text(&c.header, options)),
        options,
        out,
    );
    for row in &section.rows {
        let fields = row
            .cells
            .iter()
            .map(|cell| match (cell, options.delimiter) {
                // With `;` as the delimiter the locale writes decimals with a comma.
                (Cell::Number(value), ';') if section.decimal == '.' => {
                    value.to_string().replace('.', ",")
                }
                (Cell::Text(text), _) => csv_text(text, options),
                _ => section.cell_text(cell),
            });
        csv_line(fields, options, out);
    }
}

/// One report as CSV (RFC 4180, CRLF line ends). With several sections each
/// starts with its title on a line of its own, after a blank line. A single
/// table with an explanatory title gets it on a line after the table.
pub fn to_csv(report: &ReportOutput, options: &CsvOptions) -> String {
    let mut out = String::new();
    if options.bom {
        out.push('\u{feff}');
    }
    let titled = report.sections.len() > 1;
    for (i, section) in report.sections.iter().enumerate() {
        if titled {
            if i > 0 {
                out.push_str("\r\n");
            }
            let title = if section.title.is_empty() {
                report.title.clone()
            } else {
                data_title(&section.title)
            };
            csv_line([csv_text(&title, options)], options, &mut out);
        }
        csv_section(section, options, &mut out);
    }
    if let Some(note) = trailing_note(report) {
        out.push_str("\r\n");
        csv_line([csv_text(&note, options)], options, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{EXCEL_CELL_CHARS, excel_text, sheet_name};

    #[test]
    fn an_oversized_cell_is_cut_and_says_how_much_is_missing() {
        let fits = "a".repeat(EXCEL_CELL_CHARS);
        assert_eq!(excel_text(&fits), fits);

        let long = "b".repeat(EXCEL_CELL_CHARS + 1000);
        let cut = excel_text(&long);
        assert!(cut.chars().count() <= EXCEL_CELL_CHARS);
        let tail = cut.trim_start_matches('b');
        assert!(tail.starts_with("… [cut: "), "{tail}");
        let kept = cut.len() - tail.len();
        let missing: usize = tail["… [cut: ".len()..]
            .split(' ')
            .next()
            .and_then(|n| n.parse().ok())
            .expect("a count");
        assert_eq!(kept + missing, long.len());
        assert!(tail.contains("export CSV for all"));
    }

    #[test]
    fn sheet_names_excel_accepts() {
        assert_eq!(sheet_name("I/O list", &[]), "IO list");
        assert_eq!(sheet_name("a / b: c?", &[]), "a _ b_ c_");
        assert_eq!(
            sheet_name("Wire list", &["Wire list".into()]),
            "Wire list (2)"
        );
    }
}
