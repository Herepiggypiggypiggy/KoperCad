//! With a font pack installed, a line Inter cannot carry (CJK) is set in the
//! pack font and embedded as a subset; without the pack it prints as before.
//! The test is skipped on a machine with no CJK font.

use novo_core::{Document, Page};
use novo_pdf::{PdfOptions, export_pdf};
use novo_tests::motor_starter;

fn cjk_font() -> Option<Vec<u8>> {
    [
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        "C:\\Windows\\Fonts\\msyh.ttc",
    ]
    .iter()
    .find_map(|p| std::fs::read(p).ok())
}

#[test]
fn a_cjk_title_is_embedded_from_the_font_pack() {
    let Some(font) = cjk_font() else {
        return;
    };
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).expect("fixture builds");
    doc.transact("Title", |tx| {
        tx.update::<Page>(ms.main_page, |p| p.title = "电机".into())
    })
    .expect("title");
    novo_pdf::set_fallback_fonts(vec![font]);
    let bytes = export_pdf(doc.project(), &PdfOptions::default()).expect("exports");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("/FP1"), "the pack font is a page resource");
    assert!(text.contains("PackFont1"), "the subset is embedded");
}
