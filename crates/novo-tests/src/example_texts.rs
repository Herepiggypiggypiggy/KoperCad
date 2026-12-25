//! What a shipped example draws over something else: text over text, wires, symbols and the frame,
//! and supply arrows on the frame line. `examples/example_texts.rs` prints it, the suite holds it
//! to a ratchet.

use novo_canvas::model::{SymbolArt, item_id};
use novo_core::{Document, SymbolRole};
use novo_editor::art::LibraryArt;

use crate::text_conflicts::{Conflict, Hit, collect, conflicts};

/// A supply arrow that starts above this height stands on or against the frame line (mm).
const FRAME_CLEAR: f32 = 14.0;

/// What [`check`] found.
#[derive(Default)]
pub struct Findings {
    pub conflicts: Vec<Conflict>,
    /// Supply arrows against the top frame line.
    pub feeds: usize,
    /// One line per finding, with its page and place.
    pub lines: Vec<String>,
}

/// Looks at every drawn page of `doc`.
pub fn check(doc: &Document) -> Findings {
    let catalog = novo_editor::catalog::Catalog::builtin();
    let art = LibraryArt::new(catalog.library(), novo_canvas::Stroke::default());
    let art_ref: &dyn SymbolArt = &art;
    let art_labels = |id: &str| -> Vec<String> {
        catalog.get(id).map_or_else(Vec::new, |s| {
            novo_editor::art::labels(s)
                .into_iter()
                .map(|l| l.text)
                .collect()
        })
    };
    let project = doc.project();
    let xref = novo_xref::XrefIndex::build(project, catalog.library());
    let mut out = Findings::default();
    for page in project.pages_in_order() {
        let (ps, boxes, strokes) = collect(project, page.id, art_ref, &art_labels, Some(&xref));
        let sheet = ps.scene().sheet().map(|s| (s.rect.min, s.rect.max));
        let found = conflicts(page.id, &boxes, &strokes, sheet);
        for c in &found {
            let other = match &c.hit {
                Hit::Text(o) => format!("'{}'", o.text),
                Hit::Line(l) => format!("({:.0},{:.0})-({:.0},{:.0})", l.a.x, l.a.y, l.b.x, l.b.y),
                Hit::OutsideSheet => "outside".into(),
            };
            let at = c.text.label.bounds().center();
            out.lines.push(format!(
                "p{} ({:.0},{:.0}) {}: '{}' {other} {:.1}",
                page.name,
                at.x,
                at.y,
                c.cause(),
                c.text.text.replace('\n', "/"),
                c.depth
            ));
        }
        for s in project.symbols().filter(|s| s.page == page.id) {
            if !matches!(s.role, SymbolRole::PotentialFeed { .. }) {
                continue;
            }
            if let Some(b) = ps.scene().item_bounds(item_id(s.id))
                && b.min.y < FRAME_CLEAR
            {
                out.feeds += 1;
                out.lines
                    .push(format!("p{} supply arrow at top {:.1}", page.name, b.min.y));
            }
        }
        out.conflicts.extend(found);
    }
    out
}
