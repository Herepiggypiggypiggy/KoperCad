//! With a font pack that has Arabic, Arabic words are joined (initial, medial, final forms and the
//! lam-alef ligature) and read right to left; without the pack nothing is embedded and the
//! bytes are as before. The font is a tiny subset kept with the tests, so this runs everywhere.
//!
//! Set `KOPERCAD_PDF_OUT` to a folder to also keep the PDFs (for pdftotext and pdftoppm).

use crate::own_process::in_own_process;
use novo_core::{Document, Page};
use novo_pdf::{PdfOptions, ReportPdfOptions, export_pdf, export_report_pdf};
use novo_reports::{Cell, Column, ReportOutput, Section};
use novo_tests::motor_starter;

const FONT: &[u8] = include_bytes!("../fixtures/arabic-test-subset.ttf");

/// "بيت 12" (beh, yeh, teh: a joined word) and "سلام" is not in the subset, so use "بلا"
/// (beh, lam, alef: ends in the lam-alef ligature).
const WORD: &str = "\u{0628}\u{064A}\u{062A} 12";
const LIGATURE: &str = "\u{0628}\u{0644}\u{0627}";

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
    let mut section = Section::new("a", WORD, vec![Column::new("name", LIGATURE, 40.0)]);
    section.push(vec![Cell::text(WORD)], Vec::new());
    section.push(vec![Cell::text(LIGATURE)], Vec::new());
    ReportOutput {
        report: "t".into(),
        title: WORD.into(),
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
fn arabic_is_joined_from_the_font_pack_and_latin_only_exports_do_not_change() {
    if !in_own_process(
        module_path!(),
        "arabic_is_joined_from_the_font_pack_and_latin_only_exports_do_not_change",
    ) {
        return;
    }
    let latin = project("Motor starter");
    let arabic = project(WORD);
    let report = report();
    let opts = PdfOptions::default();
    let ropts = ReportPdfOptions::default();

    let latin_before = export_pdf(latin.project(), &opts).expect("exports");
    keep("report-no-pack.pdf", &export_report_pdf(&[&report], &ropts));

    novo_pdf::set_fallback_fonts(vec![FONT.to_vec()]);

    let latin_after = export_pdf(latin.project(), &opts).expect("exports");
    assert_eq!(
        latin_before, latin_after,
        "a Latin-only export is byte-identical"
    );

    let arabic_after = export_pdf(arabic.project(), &opts).expect("exports");
    keep("arabic-pack.pdf", &arabic_after);
    assert!(String::from_utf8_lossy(&arabic_after).contains("PackFont1"));

    let report_after = export_report_pdf(&[&report], &ropts);
    keep("report-pack.pdf", &report_after);
    assert!(String::from_utf8_lossy(&report_after).contains("PackFont1"));
}
