//! With a one-colour symbol font in the font pack, symbols and emoji print in it, and the
//! characters that only shape an emoji sequence (variation selector, joiner, skin tone) do
//! not show as boxes. The font is a tiny subset kept with the tests, so this runs everywhere.
//!
//! Set `KOPERCAD_PDF_OUT` to a folder to also keep the PDFs (for pdftotext and pdftoppm).

use crate::own_process::in_own_process;
use novo_core::{Document, Page};
use novo_pdf::{PdfOptions, ReportPdfOptions, export_pdf, export_report_pdf};
use novo_reports::{Cell, Column, ReportOutput, Section};
use novo_tests::motor_starter;

const FONT: &[u8] = include_bytes!("../fixtures/symbols-test-subset.ttf");

fn project(title: &str) -> Document {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).expect("fixture builds");
    doc.transact("Title", |tx| {
        tx.update::<Page>(ms.main_page, |p| p.title = title.into())
    })
    .expect("title");
    doc
}

/// "⚡" with the emoji variation selector, and "😀" with a skin-tone modifier and a joiner.
const SEQUENCES: &str = "\u{26A1}\u{FE0F} \u{1F600}\u{1F3FD}\u{200D}";

fn report() -> ReportOutput {
    let mut section = Section::new("a", SEQUENCES, vec![Column::new("name", SEQUENCES, 40.0)]);
    section.push(vec![Cell::text(SEQUENCES)], Vec::new());
    ReportOutput {
        report: "t".into(),
        title: SEQUENCES.into(),
        revision: 0,
        sections: vec![section],
    }
}

/// The drawing commands of page 1 (the title strings elsewhere in the file differ).
fn page_content(bytes: &[u8]) -> Vec<u8> {
    let pdf = lopdf::Document::load_mem(bytes).expect("the export parses as a PDF");
    let page = *pdf.get_pages().get(&1).expect("page 1");
    pdf.get_page_content(page)
}

fn keep(name: &str, bytes: &[u8]) {
    if let Some(dir) = std::env::var_os("KOPERCAD_PDF_OUT") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
    }
}

#[test]
fn emoji_print_from_the_font_pack_without_sequence_marks_and_latin_exports_do_not_change() {
    if !in_own_process(
        module_path!(),
        "emoji_print_from_the_font_pack_without_sequence_marks_and_latin_exports_do_not_change",
    ) {
        return;
    }
    let latin = project("Motor starter");
    let emoji = project(SEQUENCES);
    let report = report();
    let opts = PdfOptions::default();
    let ropts = ReportPdfOptions::default();

    let latin_before = export_pdf(latin.project(), &opts).expect("exports");
    let report_before = export_report_pdf(&[&report], &ropts);
    keep("report-no-pack.pdf", &report_before);
    keep("latin-no-pack.pdf", &latin_before);

    novo_pdf::set_fallback_fonts(vec![FONT.to_vec()]);

    let latin_after = export_pdf(latin.project(), &opts).expect("exports");
    assert_eq!(
        latin_before, latin_after,
        "a Latin-only export is byte-identical"
    );

    let emoji_after = export_pdf(emoji.project(), &opts).expect("exports");
    keep("emoji-pack.pdf", &emoji_after);
    assert!(String::from_utf8_lossy(&emoji_after).contains("PackFont1"));

    // The sequence marks draw nothing: the same title without them gives the same page.
    let plain = project("\u{26A1} \u{1F600}");
    let plain_after = export_pdf(plain.project(), &opts).expect("exports");
    assert_eq!(
        page_content(&emoji_after),
        page_content(&plain_after),
        "marks add no glyphs, boxes or width"
    );

    let report_after = export_report_pdf(&[&report], &ropts);
    keep("report-pack.pdf", &report_after);
    assert!(String::from_utf8_lossy(&report_after).contains("PackFont1"));
}
