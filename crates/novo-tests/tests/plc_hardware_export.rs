//! A project with only a CPU: the PLC hardware list is in the Excel, CSV and PDF export.

use novo_core::{DeviceKind, DeviceTag, Document, Pin, Placement, Point, SymbolRole};
use novo_reports::{CsvOptions, PlcHardware, generate_all, to_csv, xlsx_bytes};

#[test]
fn a_cpu_alone_is_exported_with_the_hardware_list() {
    let mut doc = Document::default();
    doc.transact("cpu", |tx| {
        let page = tx.add_page("1")?;
        let cpu = tx.add_device_of_kind(DeviceTag::parse("-A1")?, "", DeviceKind::Plc)?;
        let part = tx.add_part("Acme", "CPU-9")?;
        tx.assign_part(cpu, part)?;
        tx.place_symbol(
            page,
            "iec/plc/cpu",
            Placement::at(Point::new(40.0, 50.0)),
            vec![Pin::new("L+", 0.0, 0.0)],
            SymbolRole::Device {
                device: cpu,
                main: true,
            },
        )?;
        Ok(())
    })
    .expect("cpu");
    let all = generate_all(doc.project());
    let list = all
        .iter()
        .find(|r| r.report == PlcHardware::ID)
        .expect("the list is in the export");
    let csv = to_csv(list, &CsvOptions::default());
    assert!(csv.contains("CPU-9"), "{csv}");
    let xlsx = xlsx_bytes(&[list]).expect("xlsx");
    assert!(!xlsx.is_empty());
    let pdf = novo_pdf::export_report_pdf(&[list], &novo_pdf::ReportPdfOptions::default());
    assert!(pdf.starts_with(b"%PDF"));
}
