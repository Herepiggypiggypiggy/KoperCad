//! The names of the interruption points on the Overhead crane template's pages can be read
//! (walk row CHW-212b): none prints over another, and each stays inside the sheet.

use novo_canvas::model::{ModelStyle, PageScene, item_id};
use novo_core::{AnyId, Document, Project, SymbolRole};
use novo_editor::art::LibraryArt;
use novo_examples::gallery::template::crane::{CraneOptions, build_crane_template_on};
use novo_symbols::Library;

#[test]
fn the_names_of_the_interruption_points_do_not_print_over_each_other() {
    let mut doc = Document::new(Project::new(""));
    build_crane_template_on(&mut doc, "2026-12-26", CraneOptions::default()).unwrap();
    let project = doc.project();
    let library = Library::builtin().unwrap();
    let style = ModelStyle::default();
    let art = LibraryArt::new(&library, style.symbol);
    let mut wrong = Vec::new();
    for page in project.pages_in_order() {
        let scene = PageScene::new(project, page.id, &art);
        let mut names = Vec::new();
        for sym in project.symbols().filter(|s| s.page == page.id) {
            if !matches!(sym.role, SymbolRole::Interruption { .. }) {
                continue;
            }
            let item = scene.scene().get(item_id(AnyId::Symbol(sym.id))).unwrap();
            names.extend(
                item.labels
                    .iter()
                    .map(|l| (sym.id, l.text.clone(), l.bounds())),
            );
        }
        // The exported drawing writes a name at its point, so points side by side need room.
        let points: Vec<_> = project
            .symbols()
            .filter(|s| s.page == page.id)
            .filter_map(|s| match &s.role {
                SymbolRole::Interruption { name } => Some((name, s.placement.origin)),
                _ => None,
            })
            .collect();
        for (i, (name, at)) in points.iter().enumerate() {
            for (other, to) in &points[i + 1..] {
                if (at.y - to.y).abs() < 6.0 && (at.x - to.x).abs() < 20.0 {
                    wrong.push(format!("page {}: {name} crowds {other}", page.name));
                }
            }
        }
        for (i, (a, text, bounds)) in names.iter().enumerate() {
            for (b, other, theirs) in &names[i + 1..] {
                if a != b && bounds.intersects(theirs) {
                    wrong.push(format!("page {}: {text} over {other}", page.name));
                }
            }
            // The A3 sheet is 420 mm wide, with its frame inside that.
            if bounds.max.x > 410.0 {
                wrong.push(format!(
                    "page {}: {text} ends at {}",
                    page.name, bounds.max.x
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
