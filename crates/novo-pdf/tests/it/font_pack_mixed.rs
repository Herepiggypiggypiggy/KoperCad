//! A line that mixes scripts is drawn in runs, each in the face that has its characters, on one
//! baseline: Latin in Inter, a symbol from the symbol font, Chinese from the CJK font. The fonts
//! are tiny subsets kept with the tests, so this runs everywhere.
//!
//! Set `KOPERCAD_PDF_OUT` to a folder to also keep the PDF (for pdftotext and pdftoppm).

use crate::own_process::in_own_process;
use novo_core::{Document, Page};
use novo_pdf::{PdfOptions, export_pdf};
use novo_tests::motor_starter;

const SYMBOLS: &[u8] = include_bytes!("../fixtures/symbols-test-subset.ttf");
const CJK: &[u8] = include_bytes!("../fixtures/cjk-test-subset.ttf");

const TITLE: &str = "Motor \u{26A1} 电机 5 kW";

#[test]
fn a_mixed_line_is_drawn_in_runs_on_one_baseline() {
    if !in_own_process(
        module_path!(),
        "a_mixed_line_is_drawn_in_runs_on_one_baseline",
    ) {
        return;
    }
    novo_pdf::set_fallback_fonts(vec![SYMBOLS.to_vec(), CJK.to_vec()]);
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).expect("fixture builds");
    doc.transact("Title", |tx| {
        tx.update::<Page>(ms.main_page, |p| p.title = TITLE.into())
    })
    .expect("title");
    let bytes = export_pdf(doc.project(), &PdfOptions::default()).expect("exports");
    if let Some(dir) = std::env::var_os("KOPERCAD_PDF_OUT") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(std::path::Path::new(&dir).join("mixed-line.pdf"), &bytes).unwrap();
    }
    let pdf = lopdf::Document::load_mem(&bytes).expect("parses");
    let page = *pdf.get_pages().get(&1).expect("page 1");
    let content = String::from_utf8_lossy(&pdf.get_page_content(page)).into_owned();
    // One text object holds the faces in turn: Inter, the symbol font, the CJK font, Inter
    // again (a space stays with the run before it; no second text matrix between them).
    let object = content
        .split("BT")
        .find(|t| t.contains("/FP1") && t.contains("/FP2"))
        .expect("one text object uses both pack fonts");
    assert_eq!(object.matches(" Tm").count(), 1, "one baseline: {object}");
    let order: Vec<&str> = object
        .lines()
        .filter(|l| l.ends_with(" Tf"))
        .map(|l| l.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(order, ["/F2", "/FP1", "/FP2", "/F2"]);
}
