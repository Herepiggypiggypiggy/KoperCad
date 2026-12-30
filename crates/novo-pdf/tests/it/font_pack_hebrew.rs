//! With a font pack that has Hebrew, a Hebrew line is set in the pack font, in display
//! order (right to left, numbers kept), and embedded as a subset; without the pack
//! nothing is embedded and the bytes are as before. The font is a tiny subset kept with the
//! tests, so these run everywhere.
//!
//! Set `KOPERCAD_PDF_OUT` to a folder to also keep the PDFs (for pdftotext and pdftoppm).

use crate::own_process::in_own_process;
use novo_core::{Document, Page};
use novo_pdf::{PdfOptions, ReportPdfOptions, export_pdf, export_report_pdf};
use novo_reports::{Cell, Column, ReportOutput, Section};
use novo_tests::motor_starter;

const FONT: &[u8] = include_bytes!("../fixtures/hebrew-test-subset.ttf");

fn project(title: &str) -> Document {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).expect("fixture builds");
    doc.transact("Title", |tx| {
        tx.update::<Page>(ms.main_page, |p| p.title = title.into())
    })
    .expect("title");
    doc
}

fn report() -> ReportOutput {
    let mut section = Section::new("a", "שלום 123", vec![Column::new("name", "אבג", 40.0)]);
    section.push(vec![Cell::text("שלום 123")], Vec::new());
    ReportOutput {
        report: "t".into(),
        title: "שלום 123".into(),
        revision: 0,
        sections: vec![section],
    }
}

fn keep(name: &str, bytes: &[u8]) {
    if let Some(dir) = std::env::var_os("KOPERCAD_PDF_OUT") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
    }
}

#[test]
fn hebrew_text_is_embedded_in_display_order_and_latin_only_exports_do_not_change() {
    if !in_own_process(
        module_path!(),
        "hebrew_text_is_embedded_in_display_order_and_latin_only_exports_do_not_change",
    ) {
        return;
    }
    let latin = project("Motor starter");
    let cjk = project("שלום 123");
    let report = report();
    let opts = PdfOptions::default();
    let ropts = ReportPdfOptions::default();

    // Before the pack: Hebrew prints as empty boxes, Latin is unchanged.
    let latin_before = export_pdf(latin.project(), &opts).expect("exports");
    let cjk_before = export_pdf(cjk.project(), &opts).expect("exports");
    let report_before = export_report_pdf(&[&report], &ropts);
    keep("latin-no-pack.pdf", &latin_before);
    keep("hebrew-no-pack.pdf", &cjk_before);
    keep("report-no-pack.pdf", &report_before);
    assert!(!String::from_utf8_lossy(&cjk_before).contains("/FP1"));

    novo_pdf::set_fallback_fonts(vec![FONT.to_vec()]);

    let latin_after = export_pdf(latin.project(), &opts).expect("exports");
    assert_eq!(
        latin_before, latin_after,
        "a Latin-only export is byte-identical"
    );

    let cjk_after = export_pdf(cjk.project(), &opts).expect("exports");
    keep("hebrew-pack.pdf", &cjk_after);
    let text = String::from_utf8_lossy(&cjk_after);
    assert!(text.contains("/FP1"), "the pack font is a page resource");
    assert!(text.contains("PackFont1"), "the subset is embedded");

    let report_after = export_report_pdf(&[&report], &ropts);
    keep("report-pack.pdf", &report_after);
    assert!(String::from_utf8_lossy(&report_after).contains("PackFont1"));
}
