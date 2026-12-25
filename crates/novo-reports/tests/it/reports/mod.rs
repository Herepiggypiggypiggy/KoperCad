//! The built-in reports against the Gate 1 motor starter fixture (split by topic).

use std::io::Cursor;

use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
use novo_core::{
    Device, DeviceTag, Document, Endpoint, MountingPlate, Page, PageFormat, PaperSize, Pin,
    Placement, Point, RailKind, SymbolRole, Terminal, Wire,
};
use novo_reports::{
    Cell, CsvOptions, CutList, LabelLayout, LiveReports, PageSetup, ReportOutput, generate_all,
    labels_csv, layout_page, paginate, tag_cmp, to_csv, xlsx_bytes,
};
use novo_tests::{MotorStarter, motor_starter};

fn starter() -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let handles = motor_starter(&mut doc).expect("fixture builds");
    (doc, handles)
}

fn report(doc: &Document, id: &str) -> ReportOutput {
    LiveReports::standard()
        .get(doc.project(), id)
        .expect("built-in report")
        .clone()
}

fn rows(output: &ReportOutput, section: &str) -> Vec<Vec<String>> {
    output.section(section).expect("section").text_rows()
}

fn strings(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|r| r.iter().map(|s| (*s).to_owned()).collect())
        .collect()
}

mod bom_devices;
mod paging_export;
mod wire_lengths;
mod wire_list;
mod workshop;
