//! Shared set-up for the editing journeys.

pub use novo_core::{
    AnyId, Document, Endpoint, PageId, Point, PotentialKind, SymbolRole, TextAnchor, TextContent,
};
pub use novo_editor::edit::{self, PlaceOptions};
pub use novo_editor::geometry::Target;
pub use novo_editor::potential;
pub use novo_editor::tool::{Clicked, Tool, WiringMode};
pub use novo_editor::{Editor, EditorKey, LabelSource};

/// Pick radius in millimetres, as at a normal zoom.
pub const TOL: f64 = 1.5;

pub fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

pub fn setup() -> (Document, PageId, Editor) {
    let mut doc = Document::default();
    let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    let mut editor = Editor::default();
    editor.set_connect_mode(novo_editor::tool::ConnectMode::Ask);
    (doc, page, editor)
}

pub fn tags(doc: &Document) -> Vec<String> {
    let mut t: Vec<String> = doc.project().devices().map(|d| d.tag.to_string()).collect();
    t.sort_by(|a, b| novo_core::natural_cmp(a, b));
    t
}

pub fn symbol_at(doc: &Document, page: PageId, origin: Point) -> novo_core::SymbolId {
    doc.project()
        .page_contents(page)
        .symbols
        .into_iter()
        .find(|&s| doc.project().symbol(s).unwrap().placement.origin == origin)
        .expect("a symbol at that origin")
}

pub fn pin(doc: &Document, sym: novo_core::SymbolId, name: &str) -> Endpoint {
    let s = doc.project().symbol(sym).unwrap();
    Endpoint::pin(sym, s.pin_index(name).unwrap())
}

pub fn pin_pos(doc: &Document, sym: novo_core::SymbolId, name: &str) -> Point {
    doc.project()
        .endpoint_position(pin(doc, sym, name))
        .unwrap()
}

pub fn click_pin(
    editor: &mut Editor,
    doc: &mut Document,
    page: PageId,
    sym: novo_core::SymbolId,
    name: &str,
) -> Clicked {
    let at = pin_pos(doc, sym, name);
    editor.click(doc, page, at, TOL)
}

pub fn connected(doc: &Document, a: Endpoint, b: Endpoint) -> bool {
    doc.project().netlist().connected(a, b)
}

pub fn edit_points(doc: &Document, wire: novo_core::WireId) -> Vec<Point> {
    novo_editor::geometry::wire_points(doc.project(), wire).unwrap()
}

/// Two contacts above, two below, so pin-to-pin wires route as Z shapes with
/// their cross-over halfway: `top` pins 14 at x = 40 and 80, `low` pins 13 at
/// x = 60 and 40.
pub fn two_rows() -> (Document, PageId, [novo_core::SymbolId; 4]) {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    for at in [p(40.0, 40.0), p(80.0, 40.0), p(60.0, 120.0), p(40.0, 120.0)] {
        editor.click(&mut doc, page, at, TOL);
    }
    let s = |x: f64, y: f64| symbol_at(&doc, page, p(x, y));
    let syms = [s(40.0, 40.0), s(80.0, 40.0), s(60.0, 120.0), s(40.0, 120.0)];
    (doc, page, syms)
}

pub fn target(
    project: &novo_core::Project,
    sym: novo_core::SymbolId,
    name: &str,
) -> novo_editor::geometry::Target {
    let s = project.symbol(sym).unwrap();
    let end = Endpoint::pin(sym, s.pin_index(name).unwrap());
    novo_editor::geometry::Target::Endpoint(end, project.endpoint_position(end).unwrap())
}

pub fn page_has_no_overlaps(doc: &Document, page: PageId) -> bool {
    novo_editor::overlap::page_overlaps(doc.project(), page).is_empty()
}

// Wiring modes (DESIGN.md §4): Corners and Lines.

/// Three contacts: a and b side by side, c lower right. Auto-connect off.
pub fn three_contacts() -> (Document, PageId, Editor, [novo_core::SymbolId; 3]) {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.click(&mut doc, page, p(120.0, 80.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 40.0));
    let c = symbol_at(&doc, page, p(120.0, 80.0));
    (doc, page, editor, [a, b, c])
}

pub fn only_wire_route(doc: &Document) -> Vec<Point> {
    doc.project().wires().next().unwrap().route.clone()
}
