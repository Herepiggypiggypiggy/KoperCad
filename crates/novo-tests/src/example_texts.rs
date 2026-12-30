//! What a shipped example or lesson project draws over something else: text over text, wires, symbols and the frame,
//! and supply arrows on the frame line. `examples/example_texts.rs` prints it, the suite holds it
//! to a ratchet.

use novo_canvas::model::{SymbolArt, item_id};
use novo_canvas::{Aabb, vec2};
use novo_core::{Document, Project, SymbolRole};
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
    /// Part numbers that stand nearer to another device than to their own, one line each.
    pub astray: Vec<String>,
    /// Part numbers left off a page because no place was free.
    pub left_off: usize,
    /// One line per finding, with its page and place.
    pub lines: Vec<String>,
}

/// The projects that lessons ship: `(lesson/file, project)` for each `project.json` (the start) and
/// `finished.json` (the drawing when the lesson is done), sorted.
pub fn lesson_projects(repo: &std::path::Path) -> Vec<(String, Project)> {
    let mut out = Vec::new();
    for dir in std::fs::read_dir(repo.join("assets/lessons")).expect("the lessons folder") {
        let dir = dir.expect("a lesson folder");
        for file in ["project.json", "finished.json"] {
            let Ok(text) = std::fs::read_to_string(dir.path().join(file)) else {
                continue;
            };
            let name = format!("{}/{file}", dir.file_name().to_string_lossy());
            let project = Project::from_json(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            out.push((name, project));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Looks at every drawn page of `doc`.
pub fn check(doc: &Document) -> Findings {
    check_project(doc.project())
}

/// Looks at every drawn page of `project`.
pub fn check_project(project: &Project) -> Findings {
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
    let xref = novo_xref::XrefIndex::build(project, catalog.library());
    let open_pins = project.unconnected_pins();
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
        out.left_off += ps.parts_left_off();
        let tag = |id| {
            let device = project.symbol(id).and_then(|s| s.device());
            device
                .and_then(|d| project.device(d))
                .map(|d| d.tag.to_string())
                .unwrap_or_default()
        };
        for (own, text, other) in ps.parts_astray() {
            let line = format!(
                "p{} part '{}' of {} reads as that of {}",
                page.name,
                text.replace('\n', "/"),
                tag(own),
                tag(other)
            );
            out.lines.push(line.clone());
            out.astray.push(line);
        }
        // The way out of an open pin, where its wire will run and its warning sign stands.
        for pin in &open_pins {
            let Some(symbol) = project.symbol(pin.symbol).filter(|s| s.page == page.id) else {
                continue;
            };
            let (Some(at), Some(item)) = (
                symbol.pin_position(pin.pin),
                ps.scene().get(item_id(symbol.id)),
            ) else {
                continue;
            };
            let ink = item
                .primitives
                .iter()
                .fold(Aabb::EMPTY, |b, p| b.union(&p.shape.bounds()));
            let at = vec2(at.x as f32, at.y as f32);
            let out_of = at - ink.center();
            let way = match out_of.y.abs() >= out_of.x.abs() {
                true => vec2(0.0, 3.0 * out_of.y.signum()),
                false => vec2(3.0 * out_of.x.signum(), 0.0),
            };
            let lane = Aabb::from_corners(at + way * 0.1, at + way);
            for t in boxes.iter().filter(|t| t.label.bounds().intersects(&lane)) {
                out.lines.push(format!(
                    "p{} ({:.0},{:.0}) text on an open pin: '{}'",
                    page.name, at.x, at.y, t.text
                ));
            }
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

/// The canvas of the two window sizes the program is checked at, in points.
pub const WINDOWS: [(&str, [f32; 2]); 2] = [("1366", [1366.0, 650.0]), ("1920", [1920.0, 962.0])];

/// What [`on_screen`] found.
#[derive(Default)]
pub struct OnScreen {
    /// How many texts are drawn.
    pub shown: usize,
    /// One line per text over a line or off the sheet: its page, the text and how many lines.
    pub over: Vec<String>,
    /// One line per part number that stands nearer to another device than to its own.
    pub astray: Vec<String>,
}

/// The texts of each page of `project` when it is shown whole in a window. Text is enlarged there to
/// stay readable, so this can find more than [`check_project`] does.
pub fn on_screen(project: &Project, window: [f32; 2]) -> OnScreen {
    use novo_canvas::{Viewport, label_plan, vec2};
    let catalog = novo_editor::catalog::Catalog::builtin();
    let art = LibraryArt::new(catalog.library(), novo_canvas::Stroke::default());
    let art_ref: &dyn SymbolArt = &art;
    let xref = novo_xref::XrefIndex::build(project, catalog.library());
    let mut out = OnScreen::default();
    for page in project.pages_in_order() {
        let (ps, _, _) = collect(project, page.id, art_ref, &|_| Vec::new(), Some(&xref));
        let scene = ps.scene();
        let Some(sheet) = scene.sheet() else { continue };
        let mut view = Viewport::new(vec2(window[0], window[1]));
        view.fit(&sheet.rect, 20.0);
        let drawn = label_plan::layout(scene, &view, &[], label_plan::Limits::default());
        for (text, n) in label_plan::over_lines(scene, &view, &drawn) {
            out.over
                .push(format!("p{} '{}' {n}", page.name, text.replace('\n', "/")));
        }
        let tag = |id| {
            let device = project.symbol(id).and_then(|s| s.device());
            device
                .and_then(|d| project.device(d))
                .map(|d| d.tag.to_string())
                .unwrap_or_default()
        };
        for (own, text, other) in ps.parts_astray_in(&view, &drawn) {
            out.astray.push(format!(
                "p{} part '{}' of {} reads as that of {}",
                page.name,
                text.replace('\n', "/"),
                tag(own),
                tag(other)
            ));
        }
        out.shown += drawn.len();
    }
    out
}
