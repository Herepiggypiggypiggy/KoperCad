//! No cell of a drawn terminal strip sheet is wider than its column, so the PDF never cuts a
//! destination off with "..." (walk B, PW-B-223). Every shipped and kit example is checked.

use novo_core::{DeviceKind, Document, PageFormat};
use novo_reports::{PageSetup, strip_diagram};

#[test]
fn every_terminal_strip_sheet_has_room_for_its_texts() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let setup = PageSetup::for_format(PageFormat::default());
    let (mut strips, mut cut) = (0, Vec::new());
    for spec in novo_examples::all_examples(&root) {
        let mut doc = Document::default();
        (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        let project = doc.project();
        for strip in project
            .devices()
            .filter(|d| d.kind == DeviceKind::TerminalStrip)
        {
            strips += 1;
            for sheet in strip_diagram(project, strip.id, &setup) {
                for t in sheet.texts {
                    // The same width estimate the report pages are laid out with.
                    let need = t.text.chars().count() as f64 * t.text_mm * 0.6;
                    if need > t.width + 1e-6 {
                        cut.push(format!("{} {}: {}", spec.id, strip.tag, t.text));
                    }
                }
            }
        }
    }
    assert!(strips > 0);
    assert_eq!(cut, Vec::<String>::new());
}
