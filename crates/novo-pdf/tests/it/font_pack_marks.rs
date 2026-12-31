//! A combining mark (here the Arabic fatha and shadda) is centred over its letter: the line is
//! written with moves out to the letter and back, and the total width is the letters' alone.
//! The font is a tiny subset kept with the tests, so this runs everywhere.
//!
//! Set `KOPERCAD_PDF_OUT` to a folder to also keep the PDFs (for pdftotext and pdftoppm).

use crate::own_process::in_own_process;
use novo_core::{Document, Page};
use novo_pdf::{PdfOptions, export_pdf};
use novo_tests::motor_starter;

const FONT: &[u8] = include_bytes!("../fixtures/arabic-test-subset.ttf");

/// beh with a fatha, yeh with a shadda, teh.
const MARKED: &str = "\u{0628}\u{064E}\u{064A}\u{0651}\u{062A}";
const BARE: &str = "\u{0628}\u{064A}\u{062A}";

fn page_content(title: &str) -> (Vec<u8>, String) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).expect("fixture builds");
    doc.transact("Title", |tx| {
        tx.update::<Page>(ms.main_page, |p| p.title = title.into())
    })
    .expect("title");
    let bytes = export_pdf(doc.project(), &PdfOptions::default()).expect("exports");
    let pdf = lopdf::Document::load_mem(&bytes).expect("parses");
    let page = *pdf.get_pages().get(&1).expect("page 1");
    let content = String::from_utf8_lossy(&pdf.get_page_content(page)).into_owned();
    (bytes, content)
}

#[test]
fn marks_are_centred_over_their_letters() {
    if !in_own_process(module_path!(), "marks_are_centred_over_their_letters") {
        return;
    }
    novo_pdf::set_fallback_fonts(vec![FONT.to_vec()]);
    let (marked_pdf, marked) = page_content(MARKED);
    let (_, bare) = page_content(BARE);
    if let Some(dir) = std::env::var_os("KOPERCAD_PDF_OUT") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(std::path::Path::new(&dir).join("marks.pdf"), &marked_pdf).unwrap();
    }
    assert!(marked.contains(" TJ"), "the marks are placed with moves");
    assert!(!bare.contains(" TJ"), "a line without marks is one string");
    // The text matrix of the title line is the same: the marks add no width.
    let tm = |s: &str| {
        s.lines()
            .rfind(|l| l.ends_with(" Tm"))
            .map(str::to_string)
            .unwrap_or_default()
    };
    assert_eq!(
        tm(&marked),
        tm(&bare),
        "marks do not change the line's width"
    );
}
