//! The DESIGN.md §6 journeys the schematic editor owns (place, connect,
//! rename, potential sources),
//! driven headless through the editor the way the canvas drives it: pointer
//! positions, clicks and keys in, model edits out.

use novo_core::{
    AnyId, Document, Endpoint, PageId, Point, PotentialKind, SymbolRole, TextAnchor, TextContent,
};
use novo_editor::edit::{self, PlaceOptions};
use novo_editor::geometry::Target;
use novo_editor::potential;
use novo_editor::tool::{Clicked, Tool, WiringMode};
use novo_editor::{Editor, EditorKey, LabelSource};

/// Pick radius in millimetres, as at a normal zoom.
const TOL: f64 = 1.5;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn setup() -> (Document, PageId, Editor) {
    let mut doc = Document::default();
    let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    let mut editor = Editor::default();
    editor.set_connect_mode(novo_editor::tool::ConnectMode::Ask);
    (doc, page, editor)
}

fn tags(doc: &Document) -> Vec<String> {
    let mut t: Vec<String> = doc.project().devices().map(|d| d.tag.to_string()).collect();
    t.sort_by(|a, b| novo_core::natural_cmp(a, b));
    t
}

fn symbol_at(doc: &Document, page: PageId, origin: Point) -> novo_core::SymbolId {
    doc.project()
        .page_contents(page)
        .symbols
        .into_iter()
        .find(|&s| doc.project().symbol(s).unwrap().placement.origin == origin)
        .expect("a symbol at that origin")
}

fn pin(doc: &Document, sym: novo_core::SymbolId, name: &str) -> Endpoint {
    let s = doc.project().symbol(sym).unwrap();
    Endpoint::pin(sym, s.pin_index(name).unwrap())
}

fn pin_pos(doc: &Document, sym: novo_core::SymbolId, name: &str) -> Point {
    doc.project()
        .endpoint_position(pin(doc, sym, name))
        .unwrap()
}

fn click_pin(
    editor: &mut Editor,
    doc: &mut Document,
    page: PageId,
    sym: novo_core::SymbolId,
    name: &str,
) -> Clicked {
    let at = pin_pos(doc, sym, name);
    editor.click(doc, page, at, TOL)
}

fn connected(doc: &Document, a: Endpoint, b: Endpoint) -> bool {
    doc.project().netlist().connected(a, b)
}

#[test]
fn ten_contactors_take_ten_clicks_and_get_unique_tags() {
    let (mut doc, page, mut editor) = setup();
    // I, Enter on the top match: the search ranks the coil first for "con".
    let hit = &editor.catalog.search("con")[0];
    assert!(editor.begin_place(&hit.symbol.clone(), None));
    for i in 0..10 {
        let clicked = editor.click(&mut doc, page, p(40.0 + 24.0 * f64::from(i), 100.0), TOL);
        assert_eq!(clicked, Clicked::Edited);
    }
    assert_eq!(
        tags(&doc),
        [
            "-K1", "-K2", "-K3", "-K4", "-K5", "-K6", "-K7", "-K8", "-K9", "-K10"
        ]
    );
    // Each placement is one undo step, and the tool stays active.
    assert_eq!(doc.undo_depth(), 11);
    assert!(matches!(editor.tool(), Tool::Place(_)));
    doc.undo().unwrap();
    assert_eq!(tags(&doc).len(), 9);
    // The placed device is offered to the properties panel.
    assert!(editor.take_selection().is_some());
}

#[test]
fn placement_snaps_to_the_grid_and_rotates() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/contacts/no", None);
    editor.hover(&doc, page, p(41.3, 98.9), TOL);
    assert_eq!(editor.cursor(), Some(p(40.0, 100.0)));
    assert!(editor.key(&mut doc, EditorKey::Rotate, &[]));
    assert!(editor.key(&mut doc, EditorKey::Mirror, &[]));
    editor.click(&mut doc, page, p(41.3, 98.9), TOL);
    let s = doc.project().symbols().next().unwrap();
    assert_eq!(s.placement.origin, p(40.0, 100.0));
    assert_eq!(s.placement.rotation, novo_core::Rotation::R90);
    assert!(s.placement.mirrored);
}

#[test]
fn child_contacts_join_their_coil_with_the_next_numbers() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 160.0), TOL);
    let hit = editor.catalog.search("K1 no")[0].clone();
    editor.begin_place(&hit.symbol, hit.parent.as_deref());
    editor.click(&mut doc, page, p(100.0, 60.0), TOL);
    editor.click(&mut doc, page, p(120.0, 60.0), TOL);
    let hit = editor.catalog.search("K1 nc")[0].clone();
    editor.begin_place(&hit.symbol, hit.parent.as_deref());
    editor.click(&mut doc, page, p(140.0, 60.0), TOL);

    assert_eq!(tags(&doc), ["-K1"]);
    let k1 = doc.project().devices().next().unwrap().id;
    let mut contacts: Vec<String> = doc
        .project()
        .symbols_of_device(k1)
        .iter()
        .filter(|s| matches!(s.role, SymbolRole::Device { main: false, .. }))
        .map(|s| {
            s.pins
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect();
    contacts.sort();
    assert_eq!(contacts, ["13-14", "23-24", "31-32"]);
}

#[test]
fn tenth_and_later_contacts_of_one_coil_get_their_own_numbers() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 160.0), TOL);
    for i in 0..14 {
        let hit = editor.catalog.search("K1 no")[0].clone();
        editor.begin_place(&hit.symbol, hit.parent.as_deref());
        editor.click(&mut doc, page, p(100.0 + 20.0 * f64::from(i), 60.0), TOL);
    }
    let k1 = doc.project().devices().next().unwrap().id;
    let mut contacts: Vec<String> = doc
        .project()
        .symbols_of_device(k1)
        .iter()
        .filter(|s| matches!(s.role, SymbolRole::Device { main: false, .. }))
        .map(|s| {
            s.pins
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect();
    contacts.sort();
    contacts.dedup();
    assert_eq!(contacts.len(), 14, "{contacts:?}");
    assert!(contacts.contains(&"103-104".to_owned()));
    assert!(contacts.contains(&"143-144".to_owned()));
}

#[test]
fn a_contact_without_a_parent_gets_its_own_device() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 60.0), TOL);
    assert_eq!(tags(&doc), ["-K1"]);
    let s = doc.project().symbols().next().unwrap();
    assert!(matches!(s.role, SymbolRole::Device { main: false, .. }));
}

#[test]
fn coil_k1_places_the_coil_of_the_existing_device() {
    let (mut doc, page, mut editor) = setup();
    // A contact placed first makes -K1 without a coil.
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 60.0), TOL);
    assert_eq!(tags(&doc), ["-K1"]);
    let k1 = doc.project().devices().next().unwrap().id;

    // `coil K1` gives -K1 its coil instead of making -K2.
    let hit = editor.catalog.search("coil K1")[0].clone();
    assert_eq!(hit.parent.as_deref(), Some("-K1"));
    editor.begin_place(&hit.symbol, hit.parent.as_deref());
    assert_eq!(
        editor.click(&mut doc, page, p(40.0, 160.0), TOL),
        Clicked::Edited
    );
    assert_eq!(tags(&doc), ["-K1"]);
    let mains = |doc: &Document| {
        doc.project()
            .symbols_of_device(k1)
            .iter()
            .filter(|s| matches!(s.role, SymbolRole::Device { main: true, .. }))
            .count()
    };
    assert_eq!(mains(&doc), 1);

    // A second coil for -K1 is refused with a notice; nothing changes.
    let depth = doc.undo_depth();
    assert_eq!(
        editor.click(&mut doc, page, p(80.0, 160.0), TOL),
        Clicked::Refused
    );
    assert_eq!(doc.undo_depth(), depth);
    assert_eq!(mains(&doc), 1);
    let notice = editor.notice().unwrap_or_default().to_string();
    assert!(
        notice.contains("-K1 already has its main function"),
        "{notice}"
    );

    // A tag that names no device yet places a new device with that tag.
    let hit = editor.catalog.search("coil K7")[0].clone();
    editor.begin_place(&hit.symbol, hit.parent.as_deref());
    editor.click(&mut doc, page, p(120.0, 160.0), TOL);
    assert_eq!(tags(&doc), ["-K1", "-K7"]);
}

#[test]
fn scripts_cannot_give_a_device_a_second_main_function() {
    let (mut doc, page, editor) = setup();
    let coil = editor.catalog.get("iec/coils/relay").unwrap().clone();
    let options = PlaceOptions {
        parent: Some("-K1".parse().unwrap()),
        ..PlaceOptions::new()
    };
    let place = |doc: &mut Document, x: f64| {
        doc.transact("Place", |tx| {
            edit::place(
                tx,
                page,
                &coil,
                novo_core::Placement::at(p(x, 40.0)),
                &options,
            )
        })
    };
    let (first, _) = place(&mut doc, 40.0).unwrap();
    let k1 = doc.project().devices().next().unwrap().id;
    assert_eq!(edit::main_symbol(doc.project(), k1), Some(first));
    let depth = doc.undo_depth();
    assert_eq!(
        place(&mut doc, 80.0).unwrap_err(),
        novo_core::ModelError::AlreadyExists(first.into())
    );
    assert_eq!(doc.undo_depth(), depth);
    assert_eq!(doc.project().symbols().count(), 1);
}

/// Places the Gate 1 main circuit in one column: fuses, contactor,
/// overload and motor stacked 8 mm apart line up pin for pin.
fn main_circuit(doc: &mut Document, page: PageId, editor: &mut Editor, gap: f64) -> [Point; 4] {
    let origins = [
        p(60.0, 40.0),
        p(60.0, 56.0 + gap),
        p(60.0, 72.0 + 2.0 * gap),
        p(60.0, 88.0 + 3.0 * gap),
    ];
    for (symbol, at) in [
        "iec/protection/fuse_3p",
        "iec/contactors/main_3p",
        "iec/protection/overload_relay",
        "iec/motors/motor_3ph",
    ]
    .iter()
    .zip(origins)
    {
        editor.begin_place(symbol, None);
        assert_eq!(editor.click(doc, page, at, TOL), Clicked::Edited);
        // Facing pins are proposed; Enter takes each.
        while editor.accept_proposal(doc) {}
    }
    origins
}

#[test]
fn stacked_three_pole_devices_wire_themselves() {
    let (mut doc, page, mut editor) = setup();
    let [f, k, ol, m] = main_circuit(&mut doc, page, &mut editor, 16.0);
    let (f, k, ol, m) = (
        symbol_at(&doc, page, f),
        symbol_at(&doc, page, k),
        symbol_at(&doc, page, ol),
        symbol_at(&doc, page, m),
    );
    // Facing free pins on one line are proposed and accepted: 9 wires.
    assert_eq!(doc.project().wires().count(), 9);
    for (a, b) in [("2", "1"), ("4", "3"), ("6", "5")] {
        assert!(connected(&doc, pin(&doc, f, a), pin(&doc, k, b)));
        assert!(connected(&doc, pin(&doc, k, a), pin(&doc, ol, b)));
    }
    assert!(connected(&doc, pin(&doc, ol, "2"), pin(&doc, m, "U1")));
    assert!(connected(&doc, pin(&doc, ol, "6"), pin(&doc, m, "W1")));
    assert!(doc.project().wires().all(|w| w.route.is_empty()));
    assert_eq!(tags(&doc), ["-F1", "-F2", "-K1", "-M1"]);
}

#[test]
fn wiring_three_phases_takes_one_plus_six_actions() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(60.0, 40.0), TOL);
    editor.begin_place("iec/protection/overload_relay", None);
    editor.click(&mut doc, page, p(100.0, 100.0), TOL);
    editor.leave_tool();
    let k = symbol_at(&doc, page, p(60.0, 40.0));
    let f = symbol_at(&doc, page, p(100.0, 100.0));
    let before = doc.undo_depth();

    // W, then two clicks per wire.
    assert!(editor.key(&mut doc, EditorKey::Wire, &[]));
    for (a, b) in [("2", "1"), ("4", "3"), ("6", "5")] {
        assert_eq!(click_pin(&mut editor, &mut doc, page, k, a), Clicked::Step);
        assert_eq!(
            click_pin(&mut editor, &mut doc, page, f, b),
            Clicked::Edited
        );
        assert!(connected(&doc, pin(&doc, k, a), pin(&doc, f, b)));
    }
    assert_eq!(doc.undo_depth(), before + 3);
    // Pin to pin between two downward/upward pins: a Z route, orthogonal.
    for w in doc.project().wires() {
        assert_eq!(w.route.len(), 2);
        let pts = novo_editor::geometry::wire_points(doc.project(), w.id).unwrap();
        for s in pts.windows(2) {
            assert!(
                s[0].x == s[1].x || s[0].y == s[1].y,
                "not orthogonal: {pts:?}"
            );
        }
    }
}

#[test]
fn ending_on_a_wire_makes_a_t_junction_without_asking() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.click(&mut doc, page, p(120.0, 80.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 40.0));
    let c = symbol_at(&doc, page, p(120.0, 80.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    // A corner in empty space, then the other pin: 40,72 -> 80,72 -> 80,56.
    assert_eq!(
        editor.click(&mut doc, page, p(40.0, 72.0), TOL),
        Clicked::Step
    );
    assert_eq!(
        editor.click(&mut doc, page, p(80.0, 72.0), TOL),
        Clicked::Step
    );
    assert_eq!(
        click_pin(&mut editor, &mut doc, page, b, "14"),
        Clicked::Edited
    );
    // From the third contact's top pin onto the side of the vertical run
    // (arriving along the wire would be an overlap, which is refused).
    click_pin(&mut editor, &mut doc, page, c, "13");
    assert_eq!(
        editor.click(&mut doc, page, p(80.3, 64.0), TOL),
        Clicked::Edited
    );

    assert_eq!(doc.project().junctions().count(), 1);
    let j = doc.project().junctions().next().unwrap();
    assert_eq!(j.position, p(80.0, 64.0));
    assert_eq!(doc.project().wires_at(Endpoint::junction(j.id)).count(), 3);
    assert!(connected(&doc, pin(&doc, a, "14"), pin(&doc, c, "13")));
    assert!(connected(&doc, pin(&doc, b, "14"), pin(&doc, c, "13")));
    // One undo removes the branch and the junction together.
    doc.undo().unwrap();
    assert_eq!(doc.project().junctions().count(), 0);
    assert_eq!(doc.project().wires().count(), 1);
}

#[test]
fn escape_mid_wire_drops_only_the_unfinished_wire() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 40.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "14");
    click_pin(&mut editor, &mut doc, page, a, "13");
    let depth = doc.undo_depth();
    // First rung: the wire in progress; second: the tool; then nothing.
    assert!(editor.cancel_step());
    assert!(matches!(editor.tool(), Tool::Wire(w) if w.start.is_none()));
    assert!(!editor.cancel_step());
    assert!(editor.leave_tool());
    assert!(!editor.leave_tool());
    assert_eq!(doc.undo_depth(), depth);
    assert_eq!(doc.project().wires().count(), 1);
    // Repeat-last-tool brings the wire tool back.
    assert!(editor.key(&mut doc, EditorKey::Repeat, &[]));
    assert!(matches!(editor.tool(), Tool::Wire(_)));
}

#[test]
fn the_tip_of_an_interruption_arrow_picks_its_only_pin() {
    let (mut doc, page, mut editor) = setup();
    let jump = doc
        .transact("Place", |tx| {
            let jump = tx.place_symbol(
                page,
                "iec/connectivity/interruption",
                novo_core::Placement::at(p(100.0, 100.0)),
                vec![novo_core::Pin::new("1", 0.0, 0.0)],
                SymbolRole::Interruption { name: "5".into() },
            )?;
            Ok(jump)
        })
        .unwrap()
        .0;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(100.0, 140.0), TOL);
    let other = symbol_at(&doc, page, p(100.0, 140.0));
    let other_pin = pin_pos(&doc, other, "13");
    let pick = |at: Point| novo_editor::geometry::target_at(doc.project(), page, at, TOL);
    // On the pin, halfway down the arrow and at its tip: the one pin.
    for y in [100.0, 103.5, 107.0] {
        assert!(
            matches!(pick(p(100.0, y)), Some(Target::Endpoint(e, at)) if e == Endpoint::pin(jump, 0) && at == p(100.0, 100.0)),
            "y = {y}"
        );
    }
    // Past the tip, or beside the arrow, nothing; another symbol's pin still wins.
    assert!(pick(p(100.0, 112.0)).is_none());
    assert!(pick(p(106.0, 103.0)).is_none());
    assert!(matches!(pick(other_pin), Some(Target::Endpoint(e, _)) if e == pin(&doc, other, "13")));
}

#[test]
fn a_wire_never_starts_on_nothing() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_wire();
    assert_eq!(
        editor.click(&mut doc, page, p(10.0, 10.0), TOL),
        Clicked::Refused
    );
    assert!(editor.notice().is_some());
    assert_eq!(doc.project().wires().count(), 0);
}

#[test]
fn a_contact_dropped_on_a_wire_is_inserted_in_series() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 20.0), TOL);
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    let top = symbol_at(&doc, page, p(40.0, 20.0));
    let coil = symbol_at(&doc, page, p(40.0, 120.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, top, "14");
    click_pin(&mut editor, &mut doc, page, coil, "A1");
    assert_eq!(doc.project().wires().count(), 1);

    editor.auto_connect = true;
    let hit = editor.catalog.search("pbnc")[0].clone();
    editor.begin_place(&hit.symbol, None);
    editor.click(&mut doc, page, p(40.0, 64.0), TOL);
    let stop = symbol_at(&doc, page, p(40.0, 64.0));
    let s = doc.project().symbol(stop).unwrap();
    let (s_top, s_bottom) = (Endpoint::pin(stop, 0), Endpoint::pin(stop, 1));
    assert_eq!(s.pins.len(), 2);
    assert_eq!(doc.project().wires().count(), 2);
    assert!(connected(&doc, pin(&doc, top, "14"), s_top));
    assert!(connected(&doc, s_bottom, pin(&doc, coil, "A1")));
    assert!(!connected(
        &doc,
        pin(&doc, top, "14"),
        pin(&doc, coil, "A1")
    ));
}

#[test]
fn deleting_a_device_removes_its_wires_and_tidies_junctions() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    for (x, y) in [(40.0, 40.0), (80.0, 100.0), (120.0, 40.0)] {
        editor.click(&mut doc, page, p(x, y), TOL);
    }
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 100.0));
    let c = symbol_at(&doc, page, p(120.0, 40.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, c, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    editor.click(&mut doc, page, p(80.0, 56.0), TOL);
    assert_eq!(doc.project().junctions().count(), 1);
    editor.leave_tool();

    assert!(editor.key(&mut doc, EditorKey::Delete, &[AnyId::Symbol(b)]));
    // The branch went with the contact, and the junction joined the rest.
    assert_eq!(doc.project().junctions().count(), 0);
    assert_eq!(doc.project().wires().count(), 1);
    assert!(connected(&doc, pin(&doc, a, "14"), pin(&doc, c, "14")));
    // Its device went too, since nothing else draws it.
    assert_eq!(tags(&doc), ["-K1", "-K3"]);
    doc.undo().unwrap();
    assert_eq!(tags(&doc).len(), 3);
}

#[test]
fn rename_keeps_structure_moves_contacts_and_refuses_duplicates() {
    let (mut doc, page, mut editor) = setup();
    doc.transact("Structure", |tx| {
        tx.update::<novo_core::Page>(page, |p| p.structure = "=A1+CAB1".parse().unwrap())
    })
    .unwrap();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.begin_place("iec/contacts/no", Some("=A1+CAB1-K1"));
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    assert_eq!(tags(&doc), ["=A1+CAB1-K1", "=A1+CAB1-K2"]);
    let k1 = doc
        .project()
        .devices_by_tag(&"=A1+CAB1-K1".parse().unwrap())[0];

    assert!(
        editor
            .rename(&mut doc, k1, "-K2")
            .unwrap_err()
            .contains("already used")
    );
    assert!(editor.check_rename(&doc, k1, "-K 2!").is_err());
    let depth = doc.undo_depth();
    editor.rename(&mut doc, k1, "-K10").unwrap();
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(tags(&doc), ["=A1+CAB1-K2", "=A1+CAB1-K10"]);
    // Its contact follows: it points at the device, not at the old text.
    let contact = symbol_at(&doc, page, p(120.0, 40.0));
    assert_eq!(doc.project().symbol(contact).unwrap().device(), Some(k1));
}

#[test]
fn move_and_rotate_keep_wires_connected_and_orthogonal() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 100.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    editor.leave_tool();

    // Shift+M picks the contact up with its wires, the pointer carries it,
    // a click drops it.
    editor.hover(&doc, page, p(80.0, 100.0), TOL);
    assert!(editor.key(&mut doc, EditorKey::MoveWithWires, &[AnyId::Symbol(b)]));
    editor.hover(&doc, page, p(120.0, 120.0), TOL);
    let preview = editor.preview(&doc, page);
    assert_eq!(preview.symbols[0].placement.origin, p(120.0, 120.0));
    let dropped = editor.click(&mut doc, page, p(120.0, 120.0), TOL);
    assert_eq!(dropped, Clicked::Edited, "{:?}", editor.notice());
    assert_eq!(
        doc.project().symbol(b).unwrap().placement.origin,
        p(120.0, 120.0)
    );

    assert!(editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Symbol(b)]));
    assert_eq!(
        doc.project().symbol(b).unwrap().placement.rotation,
        novo_core::Rotation::R90
    );
    let w = doc.project().wires().next().unwrap().id;
    let pts = novo_editor::geometry::wire_points(doc.project(), w).unwrap();
    assert_eq!(pts[0], pin_pos(&doc, a, "14"));
    assert_eq!(*pts.last().unwrap(), pin_pos(&doc, b, "13"));
    for s in pts.windows(2) {
        assert!(
            s[0].x == s[1].x || s[0].y == s[1].y,
            "not orthogonal: {pts:?}"
        );
    }
}

/// Three horizontal wires from a three-pole source to a three-pole load.
fn three_wires(doc: &mut Document, page: PageId, editor: &mut Editor) -> Vec<novo_core::WireId> {
    editor.auto_connect = false;
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(doc, page, p(40.0, 120.0), TOL);
    let f = symbol_at(doc, page, p(40.0, 40.0));
    let k = symbol_at(doc, page, p(40.0, 120.0));
    editor.begin_wire();
    for (a, b) in [("2", "1"), ("4", "3"), ("6", "5")] {
        editor.click(doc, page, pin_pos(doc, f, a), TOL);
        editor.click(doc, page, pin_pos(doc, k, b), TOL);
    }
    editor.leave_tool();
    doc.project().wires().map(|w| w.id).collect()
}

#[test]
fn three_wires_suggest_three_phase_and_get_l1_l2_l3_in_page_order() {
    let (mut doc, page, mut editor) = setup();
    let mut wires = three_wires(&mut doc, page, &mut editor);
    wires.reverse(); // selection order must not matter
    let selection: Vec<AnyId> = wires.iter().map(|&w| AnyId::Wire(w)).collect();
    let menu = editor.potential_menu(&doc, &selection);
    assert_eq!(menu.carried, None);
    assert_eq!(
        menu.declare[0].label,
        "Declare source: 3~ 400 V (L1, L2, L3)"
    );
    let depth = doc.undo_depth();
    assert!(editor.assign_potentials(&mut doc, &menu.wires, &menu.declare[0]));
    assert_eq!(doc.undo_depth(), depth + 1);

    let f = symbol_at(&doc, page, p(40.0, 40.0));
    let netlist = doc.project().netlist();
    let name = |e: Endpoint| {
        let pot = netlist.potential_of(e).expect("a potential");
        doc.project().potential(pot).unwrap().name.clone()
    };
    assert_eq!(name(pin(&doc, f, "2")), "L1");
    assert_eq!(name(pin(&doc, f, "4")), "L2");
    assert_eq!(name(pin(&doc, f, "6")), "L3");
    let l1 = doc.project().potentials().find(|p| p.name == "L1").unwrap();
    assert_eq!(l1.kind, PotentialKind::Line);
    assert_eq!(l1.voltage, Some(400.0));
    // Still three nets, each still one wire end to end electrically.
    let k = symbol_at(&doc, page, p(40.0, 120.0));
    assert!(connected(&doc, pin(&doc, f, "2"), pin(&doc, k, "1")));
    assert!(
        doc.project()
            .netlist()
            .potential_conflicts()
            .next()
            .is_none()
    );
}

#[test]
fn changing_a_wires_potential_changes_its_whole_net() {
    let (mut doc, page, mut editor) = setup();
    let wires = three_wires(&mut doc, page, &mut editor);
    let ordered = potential::page_order(doc.project(), &wires);
    let menu = editor.potential_menu(
        &doc,
        &ordered.iter().map(|&w| AnyId::Wire(w)).collect::<Vec<_>>(),
    );
    editor.assign_potentials(&mut doc, &ordered, &menu.declare[0]);

    // Now take the first phase's wire (whichever piece of it) and make it N.
    let f = symbol_at(&doc, page, p(40.0, 40.0));
    let first = doc.project().wires_at(pin(&doc, f, "2")).next().unwrap();
    // Its source sits on this wire, so the menu shows what it carries and
    // offers to change the source.
    let single = editor.potential_menu(&doc, &[AnyId::Wire(first)]);
    assert_eq!(single.carried.as_deref(), Some("Carries L1"));
    assert!(single.declare[0].label.starts_with("Change source: "));
    let n = single
        .declare
        .iter()
        .find(|s| s.specs[0].name == "N")
        .unwrap()
        .clone();
    assert!(editor.assign_potentials(&mut doc, &[first], &n));
    let netlist = doc.project().netlist();
    let k = symbol_at(&doc, page, p(40.0, 120.0));
    let pot = netlist.potential_of(pin(&doc, k, "1")).unwrap();
    assert_eq!(doc.project().potential(pot).unwrap().name, "N");
    // The old L1 feed was replaced, not stacked: no conflict.
    assert!(netlist.potential_conflicts().next().is_none());
}

#[test]
fn a_wire_to_a_pe_terminal_is_pe_by_rule_without_a_choice() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal_pe", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/motors/motor_3ph", None);
    editor.click(&mut doc, page, p(60.0, 100.0), TOL);
    let x = symbol_at(&doc, page, p(40.0, 40.0));
    let m = symbol_at(&doc, page, p(60.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, x, "2");
    click_pin(&mut editor, &mut doc, page, m, "PE");
    let wire = doc.project().wires().next().unwrap().id;
    let designation = doc
        .project()
        .pin_designation(pin(&doc, x, "2").as_pin().unwrap())
        .unwrap();
    assert_eq!(designation, "-X1:PE");
    let menu = editor.potential_menu(&doc, &[AnyId::Wire(wire)]);
    assert_eq!(menu.carried.as_deref(), Some("Carries PE (by name)"));
    assert!(menu.declare.is_empty());
    // With the rule switched off it is an ordinary unassigned wire.
    editor.supply_names = false;
    let menu = editor.potential_menu(&doc, &[AnyId::Wire(wire)]);
    assert_eq!(menu.carried, None);
    assert_eq!(menu.declare[0].label, "Declare source: PE");
}

#[test]
fn terminals_number_themselves_on_the_strip_in_use() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/terminals/terminal", None);
    for x in [40.0, 48.0, 56.0] {
        editor.click(&mut doc, page, p(x, 40.0), TOL);
    }
    editor.begin_place("iec/terminals/terminal_pe", None);
    editor.click(&mut doc, page, p(64.0, 40.0), TOL);
    let names: Vec<String> = doc
        .project()
        .terminals()
        .map(|t| doc.project().terminal_designation(t.id).unwrap())
        .collect();
    assert_eq!(names, ["-X1:1", "-X1:2", "-X1:3", "-X1:PE"]);
    assert_eq!(tags(&doc), ["-X1"]);
}

#[test]
fn status_bar_says_what_the_next_click_does() {
    let (mut doc, page, mut editor) = setup();
    // Quiet with nothing in hand.
    assert_eq!(editor.status(&doc, page), "");
    editor.begin_place("iec/coils/relay", None);
    assert!(editor.status(&doc, page).contains("as -K1"));
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    assert!(editor.status(&doc, page).contains("as -K2"));
    editor.begin_wire();
    assert!(editor.status(&doc, page).contains("start a wire"));
}

#[test]
fn scripts_can_place_without_auto_connect() {
    let (mut doc, page, editor) = setup();
    let symbol = editor.catalog.get("iec/contacts/no").unwrap().clone();
    let (id, _) = doc
        .transact("Script", |tx| {
            edit::place(
                tx,
                page,
                &symbol,
                novo_core::Placement::at(p(40.0, 40.0)),
                &PlaceOptions::default(),
            )
        })
        .unwrap();
    assert!(doc.project().symbol(id).is_some());
}

/// Wires between facing pins are drawn only where the preview showed them.
fn wire_ends(doc: &Document) -> Vec<(Point, Point)> {
    let mut ends: Vec<(Point, Point)> = doc
        .project()
        .wires()
        .map(|w| {
            let a = doc.project().endpoint_position(w.from).unwrap();
            let b = doc.project().endpoint_position(w.to).unwrap();
            if (a.x, a.y) <= (b.x, b.y) {
                (a, b)
            } else {
                (b, a)
            }
        })
        .collect();
    ends.sort_by(|x, y| x.0.x.total_cmp(&y.0.x));
    ends
}

fn preview_ends(editor: &Editor, doc: &Document, page: PageId) -> Vec<(Point, Point)> {
    let mut ends: Vec<(Point, Point)> = editor
        .preview(doc, page)
        .proposals
        .into_iter()
        .map(|(a, b)| {
            if (a.x, a.y) <= (b.x, b.y) {
                (a, b)
            } else {
                (b, a)
            }
        })
        .collect();
    ends.sort_by(|x, y| x.0.x.total_cmp(&y.0.x));
    ends
}

fn proposal_ends(editor: &Editor) -> Vec<(Point, Point)> {
    let mut ends: Vec<(Point, Point)> = editor
        .proposals()
        .iter()
        .map(|f| {
            if (f.a.x, f.a.y) <= (f.b.x, f.b.y) {
                (f.a, f.b)
            } else {
                (f.b, f.a)
            }
        })
        .collect();
    ends.sort_by(|x, y| x.0.x.total_cmp(&y.0.x));
    ends
}

#[test]
fn facing_pins_are_proposed_as_previewed_and_enter_accepts_them() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.hover(&doc, page, p(40.0, 120.0), TOL);
    let shown = preview_ends(&editor, &doc, page);
    assert_eq!(shown.len(), 3);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    // Proposed, not connected.
    assert_eq!(doc.project().wires().count(), 0);
    assert_eq!(proposal_ends(&editor), shown);
    assert_eq!(editor.preview(&doc, page).current, Some(0));
    // Enter accepts one at a time, each its own undo step; Tab moves on.
    let depth = doc.undo_depth();
    assert!(editor.accept_proposal(&mut doc));
    assert!(editor.next_proposal());
    assert!(editor.accept_proposal(&mut doc));
    assert!(editor.accept_proposal(&mut doc));
    assert!(!editor.accept_proposal(&mut doc));
    assert_eq!(doc.undo_depth(), depth + 3);
    assert_eq!(wire_ends(&doc), shown);
}

#[test]
fn escape_or_clicking_elsewhere_leaves_proposals_unaccepted() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(editor.proposals().len(), 3);
    // Escape's first rung drops the proposals and keeps the tool.
    assert!(editor.cancel_step());
    assert!(editor.proposals().is_empty());
    assert!(editor.tool_active());
    editor.click(&mut doc, page, p(40.0, 200.0), TOL);
    assert!(!editor.proposals().is_empty());
    editor.leave_tool();
    editor.click(&mut doc, page, p(150.0, 150.0), TOL);
    assert!(editor.proposals().is_empty());
    assert_eq!(doc.project().wires().count(), 0);
}

#[test]
fn moving_connects_nothing_the_preview_did_not_show() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(80.0, 120.0), TOL);
    editor.leave_tool();
    let k = AnyId::Symbol(symbol_at(&doc, page, p(80.0, 120.0)));
    // A move with no preview (arrow keys, scripts) proposes nothing.
    assert!(editor.move_selection(&mut doc, &[k], p(-40.0, 0.0)));
    assert!(editor.proposals().is_empty());
    assert!(editor.move_selection(&mut doc, &[k], p(40.0, 0.0)));
    // The move tool shows the proposals while dragging; the drop keeps them.
    editor.hover(&doc, page, p(80.0, 120.0), TOL);
    assert!(editor.begin_move(&[k]));
    editor.hover(&doc, page, p(40.0, 120.0), TOL);
    let shown = preview_ends(&editor, &doc, page);
    assert_eq!(shown.len(), 3);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(doc.project().wires().count(), 0);
    assert_eq!(proposal_ends(&editor), shown);
}

#[test]
fn a_symbol_body_in_between_blocks_a_proposal() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    // A lamp off to the side whose body covers the column but whose pins
    // are not on it.
    editor.begin_place("iec/signalling/lamp", None);
    editor.click(&mut doc, page, p(48.0, 88.0), TOL);
    let lamp = symbol_at(&doc, page, p(48.0, 88.0));
    editor.begin_place("iec/contactors/main_3p", None);
    editor.hover(&doc, page, p(40.0, 140.0), TOL);
    let shown = preview_ends(&editor, &doc, page);
    let body = editor.body(doc.project().symbol(lamp).unwrap()).unwrap();
    for (a, b) in shown {
        let x = a.x;
        let crosses =
            x > body.0.x && x < body.1.x && a.y.min(b.y) < body.1.y && a.y.max(b.y) > body.0.y;
        assert!(!crosses, "a proposal runs through the lamp at x = {x}");
    }
}

#[test]
fn touching_pins_connect_on_drop() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    let f = symbol_at(&doc, page, p(40.0, 40.0));
    // Put the contactor's pin 1 exactly on the fuse's pin 2.
    let at = pin_pos(&doc, f, "2");
    editor.begin_place("iec/contactors/main_3p", None);
    editor.hover(&doc, page, p(40.0, 120.0), TOL);
    let ghost = editor.preview(&doc, page).symbols[0].clone();
    let i = ghost.pin_index("1").unwrap();
    let offset = at - ghost.pin_position(i).unwrap();
    editor.click(&mut doc, page, p(40.0 + offset.x, 120.0 + offset.y), TOL);
    let k = symbol_at(&doc, page, p(40.0 + offset.x, 120.0 + offset.y));
    assert!(connected(&doc, pin(&doc, f, "2"), pin(&doc, k, "1")));
    assert!(connected(&doc, pin(&doc, f, "6"), pin(&doc, k, "5")));
}

#[test]
fn a_pin_on_a_crossing_joins_only_the_wire_it_runs_along() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    // Two coils left and right, two coils above and below: a + of wires.
    editor.begin_place("iec/coils/relay", None);
    for (x, y) in [(40.0, 80.0), (200.0, 80.0)] {
        editor.click(&mut doc, page, p(x, y), TOL);
    }
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 80.0));
    let b = symbol_at(&doc, page, p(200.0, 80.0));
    editor.begin_wire();
    // A2 of the left coil to A2 of the right coil.
    click_pin(&mut editor, &mut doc, page, a, "A2");
    click_pin(&mut editor, &mut doc, page, b, "A2");
    editor.leave_tool();
    let horizontal = doc.project().wires().next().unwrap().id;
    let pts = edit_points(&doc, horizontal);
    // A vertical wire crossing it: between two terminals above and below.
    let cross_x = 120.0;
    let y = pts.iter().map(|p| p.y).fold(f64::NAN, f64::max);
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(cross_x, y - 40.0), TOL);
    editor.click(&mut doc, page, p(cross_x, y + 40.0), TOL);
    editor.leave_tool();
    let t1 = symbol_at(&doc, page, p(cross_x, y - 40.0));
    let t2 = symbol_at(&doc, page, p(cross_x, y + 40.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, t1, "2");
    click_pin(&mut editor, &mut doc, page, t2, "1");
    editor.leave_tool();
    assert_eq!(doc.project().wires().count(), 2);
    // A one-pin feed dropped right on the crossing joins one wire only.
    editor.auto_connect = true;
    let feed = doc.transact("feed", |tx| {
        let lib = novo_symbols::Library::builtin().unwrap();
        let sym = lib.get(potential::FEED_SYMBOL).unwrap().clone();
        edit::place(
            tx,
            page,
            &sym,
            novo_core::Placement::at(p(cross_x, y - 8.0)),
            &PlaceOptions::new(),
        )
    });
    assert!(feed.is_ok());
    // It split one wire (3 wires now), and the two nets stay apart.
    assert_eq!(doc.project().wires().count(), 3);
    assert!(!connected(&doc, pin(&doc, a, "A2"), pin(&doc, t1, "2")));
    assert!(!connected(&doc, pin(&doc, b, "A2"), pin(&doc, t2, "1")));
}

fn edit_points(doc: &Document, wire: novo_core::WireId) -> Vec<Point> {
    novo_editor::geometry::wire_points(doc.project(), wire).unwrap()
}

#[test]
fn k1_no_finds_k1_in_the_pages_structure_and_refuses_a_missing_parent() {
    let (mut doc, page, mut editor) = setup();
    doc.transact("structure", |tx| {
        tx.update::<novo_core::Page>(page, |p| {
            p.structure = novo_core::DeviceTag::parse("=A1+CAB1").unwrap();
        })
    })
    .unwrap();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contacts/no", Some("-K1"));
    assert_eq!(
        editor.click(&mut doc, page, p(80.0, 40.0), TOL),
        Clicked::Edited
    );
    assert_eq!(tags(&doc), ["=A1+CAB1-K1"]);
    editor.begin_place("iec/contacts/no", Some("-K7"));
    assert_eq!(
        editor.click(&mut doc, page, p(120.0, 40.0), TOL),
        Clicked::Refused
    );
    assert!(editor.notice().unwrap().contains("-K7"));
    assert_eq!(tags(&doc), ["=A1+CAB1-K1"]);
}

#[test]
fn deleting_two_branches_of_a_t_leaves_no_dot_on_a_stub() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/coils/relay", None);
    for (x, y) in [(40.0, 40.0), (40.0, 160.0), (120.0, 100.0)] {
        editor.click(&mut doc, page, p(x, y), TOL);
    }
    editor.leave_tool();
    let top = symbol_at(&doc, page, p(40.0, 40.0));
    let bottom = symbol_at(&doc, page, p(40.0, 160.0));
    let side = symbol_at(&doc, page, p(120.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, top, "A2");
    click_pin(&mut editor, &mut doc, page, bottom, "A1");
    // T off the middle of that wire to the side coil.
    let mid = Point::new(pin_pos(&doc, top, "A2").x, 100.0);
    editor.click(&mut doc, page, mid, TOL);
    click_pin(&mut editor, &mut doc, page, side, "A1");
    editor.leave_tool();
    assert_eq!(doc.project().junctions().count(), 1);
    let j = Endpoint::junction(doc.project().junctions().next().unwrap().id);
    let branches: Vec<AnyId> = doc
        .project()
        .wires_at(j)
        .filter(|&w| {
            let wire = doc.project().wire(w).unwrap();
            !wire.ends().contains(&pin(&doc, top, "A2"))
        })
        .map(AnyId::Wire)
        .collect();
    assert_eq!(branches.len(), 2);
    assert!(editor.delete(&mut doc, &branches));
    assert_eq!(doc.project().junctions().count(), 0);
    assert_eq!(doc.project().wires().count(), 0);
}

#[test]
fn turning_a_moved_coil_connects_where_it_lands_not_where_it_was() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 100.0), TOL);
    editor.click(&mut doc, page, p(240.0, 140.0), TOL);
    editor.leave_tool();
    let t1 = symbol_at(&doc, page, p(40.0, 100.0));
    let t2 = symbol_at(&doc, page, p(240.0, 140.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, t1, "2");
    click_pin(&mut editor, &mut doc, page, t2, "1");
    editor.leave_tool();
    let before = doc.project().wires().count();
    let wire = doc.project().wires().next().unwrap().id;
    // The wire's horizontal run, and a grid point in the middle of it.
    let pts = edit_points(&doc, wire);
    let (a, b) = pts
        .windows(2)
        .map(|s| (s[0], s[1]))
        .filter(|(a, b)| (a.y - b.y).abs() < 1e-6)
        .max_by(|x, y| (x.1.x - x.0.x).abs().total_cmp(&(y.1.x - y.0.x).abs()))
        .unwrap();
    let wire_y = a.y;
    let mid_x = ((a.x + b.x) / 2.0 / 4.0).round() * 4.0;
    editor.auto_connect = true;
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(100.0, 200.0), TOL);
    editor.leave_tool();
    let coil = AnyId::Symbol(symbol_at(&doc, page, p(100.0, 200.0)));
    editor.hover(&doc, page, p(100.0, 200.0), TOL);
    assert!(editor.begin_move(&[coil]));
    assert!(editor.key(&mut doc, EditorKey::Rotate, &[coil]));
    // Unturned, the coil (vertical, pins above and below its origin) at
    // this x would sit on the horizontal wire's line with its pins off it;
    // drop it with its origin on the wire line, 4 mm off the wire's x span
    // so only the turn decides.
    editor.click(&mut doc, page, p(mid_x, wire_y), TOL);
    // Turned horizontal on the wire: inserted in series, so the wire
    // was split by the turned pins.
    assert_eq!(doc.project().wires().count(), before + 1);
}

/// The review's steps: a wire W from -K1:A2 to -K2:A1, then a second wire
/// from -K1:A2 to a point on W. The junction that splits W has two wires
/// back to -K1:A2 and one on to -K2.
fn loop_back_to_one_pin() -> (Document, PageId, Editor) {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/coils/relay", None);
    for (x, y) in [(40.0, 40.0), (40.0, 160.0)] {
        editor.click(&mut doc, page, p(x, y), TOL);
    }
    editor.leave_tool();
    let k1 = symbol_at(&doc, page, p(40.0, 40.0));
    let k2 = symbol_at(&doc, page, p(40.0, 160.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, k1, "A2");
    click_pin(&mut editor, &mut doc, page, k2, "A1");
    click_pin(&mut editor, &mut doc, page, k1, "A2");
    // A corner off the wire first: running straight down W's own line would
    // be a second copy of its first stretch and is refused.
    let a2 = pin_pos(&doc, k1, "A2");
    assert_eq!(
        editor.click(&mut doc, page, Point::new(a2.x + 20.0, a2.y + 20.0), TOL),
        Clicked::Step
    );
    let on_w = Point::new(a2.x, 100.0);
    assert_eq!(editor.click(&mut doc, page, on_w, TOL), Clicked::Edited);
    editor.leave_tool();
    assert_eq!(doc.project().junctions().count(), 1);
    assert_eq!(doc.project().wires().count(), 3);
    (doc, page, editor)
}

#[test]
fn deleting_the_far_symbol_of_a_loop_back_finishes_and_leaves_no_stub() {
    let (mut doc, page, mut editor) = loop_back_to_one_pin();
    let k1 = symbol_at(&doc, page, p(40.0, 40.0));
    let k2 = symbol_at(&doc, page, p(40.0, 160.0));
    assert!(editor.delete(&mut doc, &[AnyId::Symbol(k2)]));
    // The two wires left both run from -K1:A2 to a dot that reaches nothing
    // else: a dead loop, so it goes with its dot. -K1 stays.
    assert_eq!(doc.project().junctions().count(), 0);
    assert_eq!(doc.project().wires().count(), 0);
    assert!(doc.project().symbol(k1).is_some());
    assert_eq!(tags(&doc), ["-K1"]);
    // One undo step brings it all back.
    doc.undo().unwrap();
    assert_eq!(doc.project().junctions().count(), 1);
    assert_eq!(doc.project().wires().count(), 3);
}

#[test]
fn deleting_the_wire_on_to_the_far_symbol_of_a_loop_back_finishes() {
    let (mut doc, page, mut editor) = loop_back_to_one_pin();
    let k2 = symbol_at(&doc, page, p(40.0, 160.0));
    let w2 = doc.project().wires_at(pin(&doc, k2, "A1")).next().unwrap();
    assert!(editor.delete(&mut doc, &[AnyId::Wire(w2)]));
    assert_eq!(doc.project().junctions().count(), 0);
    assert_eq!(doc.project().wires().count(), 0);
    assert_eq!(tags(&doc), ["-K1", "-K2"]);
}

#[test]
fn deleting_tidies_only_the_junctions_it_touches() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/coils/relay", None);
    for (x, y) in [(40.0, 40.0), (200.0, 40.0)] {
        editor.click(&mut doc, page, p(x, y), TOL);
    }
    editor.leave_tool();
    let k1 = symbol_at(&doc, page, p(40.0, 40.0));
    let k2 = symbol_at(&doc, page, p(200.0, 40.0));
    // A wire from -K1:A2 to a lone dot, made by a script.
    let end = Point::new(pin_pos(&doc, k1, "A2").x, 100.0);
    let a2 = pin(&doc, k1, "A2");
    doc.transact("Stub", |tx| {
        let j = tx.add_junction(page, end)?;
        tx.connect(a2, Endpoint::junction(j))
    })
    .unwrap();
    assert!(editor.delete(&mut doc, &[AnyId::Symbol(k2)]));
    assert_eq!(doc.project().junctions().count(), 1);
    assert_eq!(doc.project().wires().count(), 1);
}

#[test]
fn turning_or_moving_the_selection_drops_the_proposals() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(editor.proposals().len(), 3);
    let k = AnyId::Symbol(symbol_at(&doc, page, p(40.0, 120.0)));
    assert!(editor.rotate_selection(&mut doc, &[k]));
    assert!(editor.proposals().is_empty());
    assert!(!editor.accept_proposal(&mut doc));
    assert_eq!(doc.project().wires().count(), 0);
    // Leaving the tool drops them too.
    doc.undo().unwrap();
    editor.click(&mut doc, page, p(120.0, 120.0), TOL);
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    assert!(!editor.proposals().is_empty());
    editor.leave_tool();
    assert!(editor.proposals().is_empty());
}

#[test]
fn a_proposal_whose_pin_moved_is_dropped_on_enter() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(editor.proposals().len(), 3);
    // Something other than the editor (a script) moves the contactor.
    let k = symbol_at(&doc, page, p(40.0, 120.0));
    doc.transact("Script move", |tx| {
        edit::transform(tx, &[AnyId::Symbol(k)], edit::Transform::Move(p(8.0, 0.0)))
    })
    .unwrap();
    let depth = doc.undo_depth();
    // Enter draws nothing the preview did not show; the proposal goes.
    assert!(!editor.accept_proposal(&mut doc));
    assert_eq!(editor.proposals().len(), 2);
    assert_eq!(doc.project().wires().count(), 0);
    assert_eq!(doc.undo_depth(), depth);
}

#[test]
fn a_declined_proposal_does_not_return() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(editor.proposals().len(), 3);
    let declined = editor.proposals()[editor.highlighted().unwrap()];
    let depth = doc.undo_depth();
    assert!(editor.decline_proposal(&mut doc));
    // One undo step, no wire, the other two still proposed.
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(doc.project().wires().count(), 0);
    assert_eq!(editor.proposals().len(), 2);
    // Proposing the same symbols again (after a move, say) leaves it out,
    // from either side.
    let k = symbol_at(&doc, page, p(40.0, 120.0));
    let f = symbol_at(&doc, page, p(40.0, 40.0));
    for s in [k, f] {
        let sym = doc.project().symbol(s).unwrap().clone();
        let again = edit::facing_wires(doc.project(), &[sym], &|s| editor.outline(s));
        assert_eq!(again.len(), 2);
        assert!(again.iter().all(|w| {
            let pair = [w.from, w.to];
            !(pair.contains(&declined.from) && pair.contains(&declined.to))
        }));
    }
    // Undo forgets the decline.
    doc.undo().unwrap();
    let sym = doc.project().symbol(k).unwrap().clone();
    assert_eq!(
        edit::facing_wires(doc.project(), &[sym], &|s| editor.outline(s)).len(),
        3
    );
}

#[test]
fn renaming_a_page_refuses_a_dot_without_an_undo_step() {
    let (mut doc, page, mut editor) = setup();
    assert!(!editor.rename_page(&mut doc, page, "1.1"));
    assert_eq!(
        editor.notice(),
        Some("a dot is reserved for page.column references")
    );
    assert_eq!(doc.undo_label(), Some("Add page"));
    assert!(editor.rename_page(&mut doc, page, "1a"));
    assert_eq!(editor.notice(), None);
    assert_eq!(doc.project().page(page).unwrap().name, "1a");
    assert_eq!(doc.undo_label(), Some("Rename page"));
}

/// Two contacts above, two below, so pin-to-pin wires route as Z shapes with
/// their cross-over halfway: `top` pins 14 at x = 40 and 80, `low` pins 13 at
/// x = 60 and 40.
fn two_rows() -> (Document, PageId, [novo_core::SymbolId; 4]) {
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

fn target(
    project: &novo_core::Project,
    sym: novo_core::SymbolId,
    name: &str,
) -> novo_editor::geometry::Target {
    let s = project.symbol(sym).unwrap();
    let end = Endpoint::pin(sym, s.pin_index(name).unwrap());
    novo_editor::geometry::Target::Endpoint(end, project.endpoint_position(end).unwrap())
}

fn page_has_no_overlaps(doc: &Document, page: PageId) -> bool {
    novo_editor::overlap::page_overlaps(doc.project(), page).is_empty()
}

#[test]
fn a_router_leg_that_would_overlap_is_moved_a_step() {
    let (mut doc, page, [a, b, c, d]) = two_rows();
    doc.transact("w1", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[],
            target(tx.project(), c, "13"),
        )
    })
    .unwrap();
    doc.transact("w2", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), b, "14"),
            &[],
            target(tx.project(), d, "13"),
        )
    })
    .unwrap();
    assert_eq!(doc.project().wires().count(), 2);
    // The second wire's cross-over left the halfway line the first one uses.
    let mid = (pin_pos(&doc, a, "14").y + pin_pos(&doc, c, "13").y) / 2.0;
    let second = doc.project().wires().last().unwrap().id;
    let pts = novo_editor::geometry::wire_points(doc.project(), second).unwrap();
    assert!(
        pts.iter()
            .skip(1)
            .take(pts.len() - 2)
            .all(|q| (q.y - mid).abs() > 1.0)
    );
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn a_clicked_corner_that_would_overlap_is_refused_and_nothing_changes() {
    let (mut doc, page, [a, b, c, d]) = two_rows();
    let mid = (pin_pos(&doc, a, "14").y + pin_pos(&doc, c, "13").y) / 2.0;
    doc.transact("w1", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[],
            target(tx.project(), c, "13"),
        )
    })
    .unwrap();
    let depth = doc.undo_depth();
    let result = doc.transact("w2", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), b, "14"),
            &[p(50.0, mid)],
            target(tx.project(), d, "13"),
        )
    });
    assert!(result.is_err());
    assert_eq!(doc.undo_depth(), depth);
    assert_eq!(doc.project().wires().count(), 1);
}

#[test]
fn crossing_wires_are_not_an_overlap() {
    let (mut doc, page, [a, b, c, d]) = two_rows();
    // a to d and b to c cross between the rows.
    doc.transact("w1", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[],
            target(tx.project(), d, "13"),
        )
    })
    .unwrap();
    doc.transact("w2", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), b, "14"),
            &[],
            target(tx.project(), c, "13"),
        )
    })
    .unwrap();
    assert_eq!(doc.project().wires().count(), 2);
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn wires_from_one_pin_may_share_only_the_stretch_before_they_part() {
    let (mut doc, page, [a, _b, c, d]) = two_rows();
    let mid = (pin_pos(&doc, a, "14").y + pin_pos(&doc, c, "13").y) / 2.0;
    // A leaves a.14, goes down, left, down to the middle line and across it.
    doc.transact("A", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[p(40.0, 70.0), p(30.0, 70.0), p(30.0, mid), p(100.0, mid)],
            target(tx.project(), d, "13"),
        )
    })
    .unwrap();
    // B starts at the same pin and its default Z route would run along A's
    // horizontal at `mid` after the two have parted: it must be moved clear.
    doc.transact("B", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[],
            target(tx.project(), c, "13"),
        )
    })
    .unwrap();
    let overlaps = novo_editor::overlap::page_overlaps(doc.project(), page);
    let pin = pin_pos(&doc, a, "14");
    // Only the stretch that starts at the shared pin may be shared.
    assert!(
        overlaps
            .iter()
            .all(|(_, o)| o.from.approx_eq(pin, 1e-6) || o.to.approx_eq(pin, 1e-6)),
        "{overlaps:?}"
    );
}

// Wiring modes (DESIGN.md §4): Corners and Lines.

/// Three contacts: a and b side by side, c lower right. Auto-connect off.
fn three_contacts() -> (Document, PageId, Editor, [novo_core::SymbolId; 3]) {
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

fn only_wire_route(doc: &Document) -> Vec<Point> {
    doc.project().wires().next().unwrap().route.clone()
}

#[test]
fn corners_is_the_default_and_the_toggle_keeps_the_points() {
    let (mut doc, page, mut editor, [a, b, _]) = three_contacts();
    assert_eq!(editor.wire_mode(), WiringMode::Corners);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    // A corner in Corners, then the mode changes mid-wire.
    editor.click(&mut doc, page, p(40.0, 72.0), TOL);
    editor.key(&mut doc, EditorKey::WireMode, &[]);
    assert_eq!(editor.wire_mode(), WiringMode::Lines);
    let Tool::Wire(w) = editor.tool() else {
        panic!("still wiring")
    };
    assert_eq!(w.corners, vec![p(40.0, 72.0)]);
    // The next click follows Lines: locked to the axis, so 80,72.
    assert_eq!(
        editor.click(&mut doc, page, p(80.0, 73.0), TOL),
        Clicked::Step
    );
    assert_eq!(
        click_pin(&mut editor, &mut doc, page, b, "14"),
        Clicked::Edited
    );
    assert_eq!(only_wire_route(&doc), vec![p(40.0, 72.0), p(80.0, 72.0)]);
    // Switching back changes no wire.
    editor.toggle_wire_mode();
    assert_eq!(only_wire_route(&doc), vec![p(40.0, 72.0), p(80.0, 72.0)]);
}

#[test]
fn lines_stores_what_was_drawn_and_corners_lets_the_router_join_the_points() {
    for mode in [WiringMode::Corners, WiringMode::Lines] {
        let (mut doc, page, mut editor, [a, _, c]) = three_contacts();
        editor.set_wire_mode(mode);
        editor.begin_wire();
        click_pin(&mut editor, &mut doc, page, a, "14");
        assert_eq!(
            click_pin(&mut editor, &mut doc, page, c, "13"),
            Clicked::Edited
        );
        let route = only_wire_route(&doc);
        let (from, to) = (pin_pos(&doc, a, "14"), pin_pos(&doc, c, "13"));
        match mode {
            // Down, across, down: the router's Z.
            WiringMode::Corners => assert_eq!(route.len(), 2),
            // Along the longer axis first, then one right angle onto the pin.
            WiringMode::Lines => assert_eq!(route, vec![p(to.x, from.y)]),
        }
        // Either way the model is the same kind of wire: connected, one step.
        assert!(connected(&doc, pin(&doc, a, "14"), pin(&doc, c, "13")));
        doc.undo().unwrap();
        assert_eq!(doc.project().wires().count(), 0);
    }
}

#[test]
fn a_line_over_another_wire_is_refused_and_changes_nothing() {
    let (mut doc, page, mut editor, [a, b, _]) = three_contacts();
    editor.set_wire_mode(WiringMode::Lines);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    editor.click(&mut doc, page, p(40.0, 72.0), TOL);
    editor.click(&mut doc, page, p(80.0, 72.0), TOL);
    click_pin(&mut editor, &mut doc, page, b, "14");
    assert_eq!(doc.project().wires().count(), 1);
    // Start on the wire, then draw along it.
    editor.click(&mut doc, page, p(60.0, 72.0), TOL);
    let before = doc.undo_label().map(str::to_owned);
    assert_eq!(
        editor.click(&mut doc, page, p(100.0, 75.0), TOL),
        Clicked::Refused
    );
    assert_eq!(editor.notice(), Some("Overlaps another wire"));
    assert_eq!(doc.undo_label().map(str::to_owned), before);
    assert_eq!(doc.project().wires().count(), 1);
    // The preview keeps the wire up to the last legal point and marks the
    // clash.
    editor.hover(&doc, page, p(100.0, 75.0), TOL);
    let preview = editor.preview(&doc, page);
    assert!(!preview.blocked.is_empty());
    assert_eq!(preview.wire, vec![p(60.0, 72.0)]);
    assert!(
        editor
            .status(&doc, page)
            .starts_with("Overlaps another wire")
    );
    // Crossing it is fine: a line from above straight down through the wire.
    editor.cancel_step();
    editor.click(&mut doc, page, p(60.0, 72.0), TOL);
    assert_eq!(
        editor.click(&mut doc, page, p(60.0, 90.0), TOL),
        Clicked::Step
    );
}

#[test]
fn backspace_takes_back_the_last_line_then_the_start() {
    let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
    editor.set_wire_mode(WiringMode::Lines);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    editor.click(&mut doc, page, p(40.0, 72.0), TOL);
    editor.click(&mut doc, page, p(80.0, 72.0), TOL);
    let corners = |e: &Editor| match e.tool() {
        Tool::Wire(w) => (w.start.is_some(), w.corners.len()),
        _ => panic!("not wiring"),
    };
    assert_eq!(corners(&editor), (true, 2));
    assert!(editor.key(&mut doc, EditorKey::Back, &[]));
    assert_eq!(corners(&editor), (true, 1));
    assert!(editor.key(&mut doc, EditorKey::Back, &[]));
    assert!(editor.key(&mut doc, EditorKey::Back, &[]));
    assert_eq!(corners(&editor), (false, 0));
    // Nothing to take back now; the model was never touched.
    assert!(!editor.key(&mut doc, EditorKey::Back, &[]));
    assert_eq!(doc.project().wires().count(), 0);
}

#[test]
fn r_flips_the_elbow_in_corners_and_does_nothing_in_lines() {
    let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
    editor.begin_wire();
    let from = click_pin(&mut editor, &mut doc, page, a, "14");
    assert_eq!(from, Clicked::Step);
    let start = pin_pos(&doc, a, "14");
    // Without R the wire leaves the pin along its own axis (down) and turns
    // after; R makes it go across first. On the 2.5 mm grid, so the click is
    // not snapped.
    let to = p(start.x + 60.0, start.y + 25.0 - 1.0);
    editor.key(&mut doc, EditorKey::Rotate, &[]);
    editor.click(&mut doc, page, to, TOL);
    let Tool::Wire(w) = editor.tool() else {
        panic!("still wiring")
    };
    // Flipped: across first, then down, then the clicked corner.
    assert_eq!(w.corners, vec![p(to.x, start.y), to]);
    assert!(!w.flip);
    // In Lines, R is consumed and flips nothing.
    editor.set_wire_mode(WiringMode::Lines);
    assert!(editor.key(&mut doc, EditorKey::Rotate, &[]));
    let Tool::Wire(w) = editor.tool() else {
        panic!("still wiring")
    };
    assert!(!w.flip);
}

#[test]
fn enter_finishes_on_a_last_point_that_lies_on_a_pin() {
    let (mut doc, page, mut editor, [a, _, c]) = three_contacts();
    editor.set_wire_mode(WiringMode::Lines);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    let (from, to) = (pin_pos(&doc, a, "14"), pin_pos(&doc, c, "13"));
    // Along y to above the third contact, then down with the pointer well
    // to the side of the pin: the vertical lock lands exactly on it.
    editor.click(&mut doc, page, p(to.x, from.y + 1.0), TOL);
    editor.click(&mut doc, page, p(to.x + 5.0, to.y), TOL);
    assert_eq!(doc.project().wires().count(), 0);
    assert!(editor.key(&mut doc, EditorKey::Finish, &[]));
    assert_eq!(doc.project().wires().count(), 1);
    assert!(connected(&doc, pin(&doc, a, "14"), pin(&doc, c, "13")));
    assert_eq!(only_wire_route(&doc), vec![p(to.x, from.y)]);
    // And Enter with nothing under the last point explains itself.
    click_pin(&mut editor, &mut doc, page, a, "14");
    editor.click(&mut doc, page, p(from.x, from.y + 15.0), TOL);
    assert!(editor.key(&mut doc, EditorKey::Finish, &[]));
    assert_eq!(
        editor.notice(),
        Some("The last point is not on a pin or a wire")
    );
}

#[test]
fn a_refusal_comes_back_as_data_naming_the_other_wire_and_the_stretch() {
    let (mut doc, page, [a, b, c, d]) = two_rows();
    let mid = (pin_pos(&doc, a, "14").y + pin_pos(&doc, c, "13").y) / 2.0;
    let (w1, _) = doc
        .transact("w1", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), a, "14"),
                &[],
                target(tx.project(), c, "13"),
            )
        })
        .unwrap();
    let refusal = edit::check_draw(
        doc.project(),
        page,
        target(doc.project(), b, "14"),
        &[p(50.0, mid)],
        target(doc.project(), d, "13"),
    )
    .unwrap_err();
    assert_eq!(refusal.other, w1);
    assert!((refusal.from.y - mid).abs() < 1e-6 && (refusal.to.y - mid).abs() < 1e-6);
    assert!(refusal.from.distance(refusal.to) > 1.0);
    // Without the clicked corner the router can clear it, so no refusal.
    assert!(
        edit::check_draw(
            doc.project(),
            page,
            target(doc.project(), b, "14"),
            &[],
            target(doc.project(), d, "13"),
        )
        .is_ok()
    );
}

/// Two straight vertical wires, one at x = 40 and one at x = 80 that a move
/// of its two contacts by -40 would lay over the first.
fn two_columns() -> (Document, PageId, Vec<AnyId>) {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    for at in [p(40.0, 40.0), p(40.0, 120.0), p(80.0, 40.0), p(80.0, 120.0)] {
        editor.click(&mut doc, page, at, TOL);
    }
    let s = |x: f64, y: f64| symbol_at(&doc, page, p(x, y));
    let (a, e, g, f) = (s(40.0, 40.0), s(40.0, 120.0), s(80.0, 40.0), s(80.0, 120.0));
    for (top, low) in [(a, e), (g, f)] {
        doc.transact("wire", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), top, "14"),
                &[],
                target(tx.project(), low, "13"),
            )
        })
        .unwrap();
    }
    (doc, page, vec![g.into(), f.into()])
}

#[test]
fn an_interactive_move_onto_another_wire_is_refused_whole() {
    let (mut doc, page, moving) = two_columns();
    let depth = doc.undo_depth();
    let result = doc.transact("Move", |tx| {
        edit::transform_interactive(tx, &moving, edit::Transform::Move(p(-40.0, 0.0)))
    });
    assert!(result.is_err());
    assert_eq!(doc.undo_depth(), depth);
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn a_move_that_cannot_ask_is_accepted_and_the_overlap_is_reportable() {
    let (mut doc, page, moving) = two_columns();
    doc.transact("Move", |tx| {
        edit::transform(tx, &moving, edit::Transform::Move(p(-40.0, 0.0)))
    })
    .unwrap();
    assert!(!page_has_no_overlaps(&doc, page));
}

#[test]
fn moving_one_end_reroutes_clear_or_is_refused_when_its_pin_lies_on_another_wire() {
    // The lower contact moves away: the re-routed wire is clear.
    let (mut doc, page, moving) = two_columns();
    let lower = vec![moving[1]];
    doc.transact("Move", |tx| {
        edit::transform_interactive(tx, &lower, edit::Transform::Move(p(40.0, 0.0)))
    })
    .unwrap();
    assert!(page_has_no_overlaps(&doc, page));
    // Moved onto the other wire's line, its last stretch runs along that wire
    // whatever the cross-over does, so an interactive move is refused.
    let (mut doc, _, moving) = two_columns();
    let lower = vec![moving[1]];
    let depth = doc.undo_depth();
    let result = doc.transact("Move", |tx| {
        edit::transform_interactive(tx, &lower, edit::Transform::Move(p(-40.0, 0.0)))
    });
    assert!(result.is_err());
    assert_eq!(doc.undo_depth(), depth);
}

#[test]
fn a_refused_final_click_keeps_the_wire_in_progress() {
    let (mut doc, page, mut editor, [a, b, c]) = three_contacts();
    editor.set_wire_mode(WiringMode::Lines);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    editor.click(&mut doc, page, p(40.0, 72.0), TOL);
    editor.click(&mut doc, page, p(80.0, 72.0), TOL);
    click_pin(&mut editor, &mut doc, page, b, "14");
    assert_eq!(doc.project().wires().count(), 1);
    // A second wire from the third contact: down the side, then onto the
    // first wire's horizontal run, which it would then lie along.
    let top = pin_pos(&doc, c, "13");
    click_pin(&mut editor, &mut doc, page, c, "13");
    editor.click(&mut doc, page, p(top.x, 72.0), TOL);
    let depth = doc.undo_depth();
    assert_eq!(
        editor.click(&mut doc, page, p(60.0, 72.0), TOL),
        Clicked::Refused
    );
    assert_eq!(editor.notice(), Some("Overlaps another wire"));
    // Nothing was stored and the wire in hand still has its start and point.
    assert_eq!(doc.undo_depth(), depth);
    let Tool::Wire(w) = editor.tool() else {
        panic!("still wiring")
    };
    assert!(w.start.is_some());
    assert_eq!(w.corners, vec![p(top.x, 72.0)]);
    // Back up one point and finish somewhere clear.
    editor.key(&mut doc, EditorKey::Back, &[]);
    assert_eq!(
        editor.click(&mut doc, page, p(60.0, 90.0), TOL),
        Clicked::Step
    );
}

#[test]
fn a_line_cannot_run_back_over_the_wire_being_drawn() {
    let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
    editor.set_wire_mode(WiringMode::Lines);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    editor.click(&mut doc, page, p(40.0, 72.0), TOL);
    editor.click(&mut doc, page, p(80.0, 72.0), TOL);
    // Back along the leg just drawn.
    assert_eq!(
        editor.click(&mut doc, page, p(60.0, 72.0), TOL),
        Clicked::Refused
    );
    assert_eq!(
        editor.notice(),
        Some("A line cannot run back over the wire")
    );
    let Tool::Wire(w) = editor.tool() else {
        panic!("still wiring")
    };
    assert_eq!(w.corners.len(), 2);
    // The preview marks it and keeps the wire up to the last legal point.
    editor.hover(&doc, page, p(60.0, 72.0), TOL);
    let preview = editor.preview(&doc, page);
    assert!(!preview.blocked.is_empty());
    assert_eq!(preview.wire.last(), Some(&p(80.0, 72.0)));
}

#[test]
fn a_mode_switch_from_a_diagonal_corners_point_still_ends_orthogonal_on_a_pin() {
    let (mut doc, page, mut editor, [a, b, _]) = three_contacts();
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    // A free Corners point off both axes of the pin, then Lines.
    editor.click(&mut doc, page, p(60.0, 80.0), TOL);
    editor.key(&mut doc, EditorKey::WireMode, &[]);
    assert_eq!(
        click_pin(&mut editor, &mut doc, page, b, "14"),
        Clicked::Edited
    );
    let wire = doc.project().wires().next().unwrap();
    let mut points = vec![pin_pos(&doc, a, "14")];
    points.extend(wire.route.iter().copied());
    points.push(pin_pos(&doc, b, "14"));
    assert!(
        points
            .windows(2)
            .all(|s| { (s[0].x - s[1].x).abs() < 1e-9 || (s[0].y - s[1].y).abs() < 1e-9 })
    );
    assert!(points.contains(&p(60.0, 80.0)));
}

#[test]
fn dropping_a_moved_selection_onto_another_wire_is_refused_in_the_editor() {
    let (mut doc, page, moving) = two_columns();
    let mut editor = Editor::default();
    editor.hover(&doc, page, p(80.0, 40.0), TOL);
    assert!(editor.begin_move(&moving));
    let depth = doc.undo_depth();
    assert_eq!(
        editor.click(&mut doc, page, p(40.0, 40.0), TOL),
        Clicked::Refused
    );
    assert!(editor.notice().is_some());
    assert_eq!(doc.undo_depth(), depth);
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn connecting_a_pin_onto_the_side_of_another_wire_is_allowed() {
    let (mut doc, page, [a, b, c, _d]) = two_rows();
    let w1 = doc
        .transact("w1", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), a, "14"),
                &[],
                target(tx.project(), c, "13"),
            )
        })
        .unwrap()
        .0;
    let pts = novo_editor::geometry::wire_points(doc.project(), w1).unwrap();
    // The middle of the first vertical stretch of the first wire.
    let (p0, p1) = (pts[0], pts[1]);
    let at = p((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
    let start = target(doc.project(), b, "14");
    let end = novo_editor::geometry::Target::Wire(w1, at);
    let checked = edit::check_draw(doc.project(), page, start, &[], end);
    assert!(checked.is_ok(), "{checked:?} pts {pts:?} at {at:?}");
    doc.transact("w2", |tx| edit::draw_wire(tx, page, start, &[], end))
        .unwrap();
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn a_pin_beside_a_horizontal_stretch_ends_on_its_side() {
    let (mut doc, page, [a, b, c, _d]) = two_rows();
    let w1 = doc
        .transact("w1", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), a, "14"),
                &[],
                target(tx.project(), c, "13"),
            )
        })
        .unwrap()
        .0;
    // The horizontal stretch of w1 is y = 88 from x = 40 to 60; b is to its
    // right, so a route arriving along it would share its length.
    let end = novo_editor::geometry::Target::Wire(w1, p(50.0, 88.0));
    let start = target(doc.project(), b, "14");
    assert!(edit::check_draw(doc.project(), page, start, &[], end).is_ok());
    doc.transact("w2", |tx| edit::draw_wire(tx, page, start, &[], end))
        .unwrap();
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn a_refusal_names_the_other_wire_and_says_why() {
    let (mut doc, page, [a, _b, c, d]) = two_rows();
    doc.transact("w1", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[],
            target(tx.project(), c, "13"),
        )
    })
    .unwrap();
    // A clicked corner on the first wire's vertical run makes the new wire
    // run along it.
    let err = doc
        .transact("w2", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), d, "13"),
                &[p(40.0, 72.0)],
                target(tx.project(), c, "14"),
            )
        })
        .unwrap_err()
        .to_string();
    assert!(err.contains("would run along the wire from"), "{err}");
    assert!(err.contains("run along"), "{err}");
    assert!(!err.contains("out of range"), "{err}");
}

#[test]
fn renaming_a_contact_to_its_coils_tag_links_it_and_two_coils_are_refused() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    editor.leave_tool();
    assert_eq!(tags(&doc).len(), 3);
    let contact = symbol_at(&doc, page, p(120.0, 40.0));
    let own = doc.project().symbol(contact).unwrap().device().unwrap();
    let k1 = doc.project().devices_by_tag(&"-K1".parse().unwrap())[0];
    let k2 = doc.project().devices_by_tag(&"-K2".parse().unwrap())[0];

    // Two coils with one tag stay refused, in plain words.
    let reason = editor.rename(&mut doc, k2, "-K1").unwrap_err();
    assert!(reason.contains("already used") && reason.contains("coil"));
    assert_eq!(tags(&doc).len(), 3);

    // The contact takes its coil's device: one undo step, no confirm.
    assert!(editor.check_rename(&doc, own, "-K1").is_ok());
    let depth = doc.undo_depth();
    editor.rename(&mut doc, own, "-K1").unwrap();
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(doc.project().symbol(contact).unwrap().device(), Some(k1));
    assert_eq!(tags(&doc), ["-K1", "-K2"]);
    assert_eq!(editor.notice(), Some("Linked to -K1"));
    doc.undo().unwrap();
    assert_eq!(tags(&doc).len(), 3);
}

#[test]
fn clearing_a_tag_joins_the_device_on_the_left_in_one_step() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    editor.leave_tool();
    assert_eq!(tags(&doc), ["-K1", "-K2", "-K3"]);
    let dev = |doc: &Document, at| {
        let s = symbol_at(doc, page, at);
        doc.project().symbol(s).unwrap().device().unwrap()
    };
    let (k1, k2, k3) = (
        dev(&doc, p(40.0, 40.0)),
        dev(&doc, p(80.0, 40.0)),
        dev(&doc, p(120.0, 40.0)),
    );
    let depth = doc.undo_depth();
    assert!(editor.check_rename(&doc, k2, "  ").is_ok());
    editor.rename(&mut doc, k2, "").unwrap();
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(dev(&doc, p(80.0, 40.0)), k1);
    // K3 now has K2's contact on its left, which belongs to K1.
    editor.rename(&mut doc, k3, "").unwrap();
    assert_eq!(dev(&doc, p(120.0, 40.0)), k1);
    assert_eq!(tags(&doc), ["-K1"]);
    // The contacts of the K1 family do not repeat connection names.
    let mut names: Vec<String> = doc
        .project()
        .symbols_of_device(k1)
        .iter()
        .flat_map(|s| s.pins.iter().map(|p| p.name.clone()))
        .collect();
    let all = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all, "{names:?}");
    doc.undo().unwrap();
    doc.undo().unwrap();
    assert_eq!(tags(&doc), ["-K1", "-K2", "-K3"]);
    assert_eq!(dev(&doc, p(80.0, 40.0)), k2);
}

#[test]
fn clearing_a_tag_with_nothing_on_the_left_is_refused_and_changes_nothing() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    // Another device to the right and another to the left on a different row.
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.click(&mut doc, page, p(20.0, 120.0), TOL);
    editor.leave_tool();
    let k1 = doc.project().devices_by_tag(&"-K1".parse().unwrap())[0];
    let depth = doc.undo_depth();
    let err = editor.rename(&mut doc, k1, "").unwrap_err();
    assert!(err.contains("no device on its left"), "{err}");
    assert!(editor.check_rename(&doc, k1, "").is_err());
    assert_eq!(doc.undo_depth(), depth);
    assert_eq!(tags(&doc).len(), 3);
}

#[test]
fn a_click_on_a_pin_starts_a_wire_with_no_tool_switch() {
    let (mut doc, page, mut editor, [a, b, _]) = three_contacts();
    assert!(!editor.tool_active());
    let pa = pin_pos(&doc, a, "14");
    let pb = pin_pos(&doc, b, "14");
    assert_eq!(editor.click(&mut doc, page, pa, TOL), Clicked::Step);
    let Tool::Wire(w) = editor.tool() else {
        panic!("wiring")
    };
    assert!(w.start.is_some() && !w.drag);
    // The next click on a pin finishes it.
    assert_eq!(editor.click(&mut doc, page, pb, TOL), Clicked::Edited);
    assert_eq!(doc.project().wires().count(), 1);
    // A click on empty canvas starts nothing.
    editor.leave_tool();
    assert_eq!(
        editor.click(&mut doc, page, p(300.0, 300.0), TOL),
        Clicked::Unhandled
    );
}

#[test]
fn a_double_click_on_nothing_ends_the_wire_as_an_open_end_in_both_modes() {
    for lines in [false, true] {
        let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
        if lines {
            editor.toggle_wire_mode();
        }
        editor.begin_wire();
        let pa = pin_pos(&doc, a, "14");
        click_pin(&mut editor, &mut doc, page, a, "14");
        // The first click of the double click is the last corner.
        let end = p(pa.x, pa.y + 40.0);
        editor.click(&mut doc, page, end, TOL);
        assert!(editor.key(&mut doc, EditorKey::FinishOpen, &[]));
        let wire = doc.project().wires().next().expect("a wire is stored");
        assert!(
            matches!(wire.to, Endpoint::Free { at } if at == end),
            "{:?}",
            wire.to
        );
        assert!(wire.route.is_empty(), "no extra corner: {:?}", wire.route);
        assert!(
            !editor.tool_active() || matches!(editor.tool(), Tool::Wire(w) if w.start.is_none())
        );
    }
}

#[test]
fn dragging_an_inner_run_slides_both_its_corners_across_it() {
    use novo_editor::edit::PartKind;
    let (mut doc, _page, mut editor, [a, b, _]) = three_contacts();
    let from = doc.project().symbol(a).unwrap().pin_position(0).unwrap();
    let to = doc.project().symbol(b).unwrap().pin_position(0).unwrap();
    // Up, across, down: the middle run is vertical-free, horizontal here.
    let route = vec![p(from.x, 20.0), p(to.x, 20.0)];
    let (wire, _) = doc
        .transact("Wire", |tx| {
            let wire = tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))?;
            tx.update::<novo_core::Wire>(wire, |w| w.route = route.clone())?;
            Ok(wire)
        })
        .unwrap();
    let run = PartKind::Segment(1);
    // Dragged up and sideways, the run only slides up: it stays level.
    let delta = editor.part_delta(&doc, wire, run, p(60.0, 20.0), p(75.0, 10.0));
    assert_eq!(delta.x, 0.0);
    assert!(delta.y < 0.0);
    let depth = doc.undo_depth();
    assert!(editor.move_wire_part(&mut doc, wire, run, delta));
    assert_eq!(doc.undo_depth(), depth + 1);
    let moved = &doc.project().wire(wire).unwrap().route;
    assert_eq!(moved[0], p(from.x, 20.0 + delta.y));
    assert_eq!(moved[1], p(to.x, 20.0 + delta.y));
    let square = |doc: &Document| {
        let w = doc.project().wire(wire).unwrap();
        let mut pts = vec![from];
        pts.extend(w.route.iter().copied());
        pts.push(to);
        pts.windows(2)
            .all(|s| (s[0].x - s[1].x).abs() < 1e-6 || (s[0].y - s[1].y).abs() < 1e-6)
    };
    assert!(square(&doc));
    // A dragged corner keeps both stretches at it straight: an elbow joins
    // the fixed side.
    let kick = editor.part_delta(&doc, wire, PartKind::Corner(0), p(0.0, 0.0), p(10.0, -10.0));
    assert!(editor.move_wire_part(&mut doc, wire, PartKind::Corner(0), kick));
    assert!(square(&doc));
    assert!(doc.project().wire(wire).unwrap().route.len() >= 2);
    doc.undo().unwrap();
    // A corner is free; the run next to an end only follows itself.
    let free = editor.part_delta(&doc, wire, PartKind::Corner(0), p(0.0, 0.0), p(10.0, 10.0));
    assert!(free.x > 0.0 && free.y > 0.0);
    let end = editor.part_delta(&doc, wire, PartKind::Segment(0), p(0.0, 0.0), p(10.0, 10.0));
    assert_eq!(end.x, 0.0);
    doc.undo().unwrap();
    assert_eq!(doc.project().wire(wire).unwrap().route, route);
}

#[test]
fn dragging_a_label_moves_only_the_text_in_one_undo_step() {
    let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
    let symbol_origin = doc.project().symbol(a).unwrap().placement.origin;
    let depth = doc.undo_depth();

    // A tag the canvas draws by itself gets a record at the place it is
    // drawn, then moves by the distance dragged (grid-snapped).
    let drawn = LabelSource::Drawn {
        owner: AnyId::Symbol(a),
        content: TextContent::DeviceTag,
        at: p(48.0, 40.0),
        anchor: TextAnchor::MiddleLeft,
    };
    let delta = editor.label_delta(p(48.2, 40.1), p(60.1, 52.2));
    assert_eq!(delta, p(12.0, 12.0));
    assert!(editor.move_label(&mut doc, page, &drawn, delta));
    assert_eq!(doc.undo_depth(), depth + 1);
    let record = doc
        .project()
        .texts_of(a)
        .into_iter()
        .next()
        .expect("a record");
    assert_eq!(doc.project().text_position(record), Some(p(60.0, 52.0)));
    assert_eq!(
        doc.project().symbol(a).unwrap().placement.origin,
        symbol_origin
    );

    // The record then moves in place.
    let again = LabelSource::Record(record);
    assert!(editor.move_label(&mut doc, page, &again, p(-4.0, 2.0)));
    assert_eq!(doc.project().text_position(record), Some(p(56.0, 54.0)));
    assert_eq!(doc.project().texts_of(a).len(), 1);
    assert!(!editor.move_label(&mut doc, page, &again, Point::ZERO));

    doc.undo().unwrap();
    doc.undo().unwrap();
    assert!(doc.project().texts_of(a).is_empty());
}

/// Two contacts joined by a wire, nothing selected.
fn wired_pair() -> (Document, PageId, Editor, [novo_core::SymbolId; 2]) {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 100.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    editor.leave_tool();
    (doc, page, editor, [a, b])
}

#[test]
fn moving_both_ends_of_a_wire_together_keeps_it_connected_and_leaves_nothing_open() {
    let (mut doc, page, mut editor, [a, b]) = wired_pair();
    editor.hover(&doc, page, p(40.0, 40.0), TOL);
    let both = [AnyId::Symbol(a), AnyId::Symbol(b)];
    assert!(editor.begin_move(&both));
    // Nothing stays behind, so the status says nothing about open ends.
    assert!(!editor.status(&doc, page).contains("open"));
    editor.hover(&doc, page, p(60.0, 60.0), TOL);
    assert_eq!(
        editor.click(&mut doc, page, p(60.0, 60.0), TOL),
        Clicked::Edited
    );
    assert_eq!(novo_editor::edit::open_end_count(doc.project()), 0);
    assert!(!editor.status(&doc, page).contains("left open"));
    let w = doc.project().wires().next().unwrap();
    assert!(matches!(w.from, Endpoint::Pin { .. }) && matches!(w.to, Endpoint::Pin { .. }));
    let pts = novo_editor::geometry::wire_points(doc.project(), w.id).unwrap();
    assert_eq!(pts[0], pin_pos(&doc, a, "14"));
    assert_eq!(*pts.last().unwrap(), pin_pos(&doc, b, "13"));
}

#[test]
fn a_plain_move_says_how_many_ends_stay_behind_and_how_many_were_left_open() {
    let (mut doc, page, mut editor, [_, b]) = wired_pair();
    editor.hover(&doc, page, p(80.0, 100.0), TOL);
    assert!(editor.begin_move(&[AnyId::Symbol(b)]));
    let status = editor.status(&doc, page);
    assert!(
        status.contains("1 wire end stays behind open") && status.contains("Shift"),
        "{status}"
    );
    editor.hover(&doc, page, p(120.0, 120.0), TOL);
    assert_eq!(
        editor.click(&mut doc, page, p(120.0, 120.0), TOL),
        Clicked::Edited
    );
    assert_eq!(novo_editor::edit::open_end_count(doc.project()), 1);
    assert!(
        editor.status(&doc, page).contains("1 wire end left open"),
        "{}",
        editor.status(&doc, page)
    );
}

#[test]
fn shift_at_the_drop_takes_the_wires_along_and_leaves_nothing_open() {
    let (mut doc, page, mut editor, [_, b]) = wired_pair();
    editor.hover(&doc, page, p(80.0, 100.0), TOL);
    assert!(editor.begin_move(&[AnyId::Symbol(b)]));
    editor.set_move_carry(true);
    assert!(!editor.status(&doc, page).contains("stays behind"));
    editor.hover(&doc, page, p(120.0, 120.0), TOL);
    editor.click(&mut doc, page, p(120.0, 120.0), TOL);
    assert_eq!(novo_editor::edit::open_end_count(doc.project()), 0);
    assert!(!editor.status(&doc, page).contains("left open"));
}

#[test]
fn dragging_a_corner_of_a_slanted_wire_squares_it_in_corners_mode_only() {
    use novo_editor::edit::PartKind;
    for lines in [false, true] {
        let (mut doc, _page, mut editor, [a, b, _]) = three_contacts();
        if lines {
            editor.toggle_wire_mode();
        }
        let from = doc.project().symbol(a).unwrap().pin_position(0).unwrap();
        let to = doc.project().symbol(b).unwrap().pin_position(0).unwrap();
        let (wire, _) = doc
            .transact("Wire", |tx| {
                let wire = tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))?;
                tx.update::<novo_core::Wire>(wire, |w| w.route = vec![p(from.x + 7.0, 13.0)])?;
                Ok(wire)
            })
            .unwrap();
        let delta = p(5.0, -5.0);
        assert!(editor.move_wire_part(&mut doc, wire, PartKind::Corner(0), delta));
        let w = doc.project().wire(wire).unwrap();
        let mut pts = vec![from];
        pts.extend(w.route.iter().copied());
        pts.push(to);
        let square = pts
            .windows(2)
            .all(|s| (s[0].x - s[1].x).abs() < 1e-6 || (s[0].y - s[1].y).abs() < 1e-6);
        assert_eq!(square, !lines, "{pts:?}");
    }
}

#[test]
fn a_double_click_on_empty_canvas_starts_a_wire_open_at_that_end() {
    for lines in [false, true] {
        let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
        if lines {
            editor.toggle_wire_mode();
        }
        editor.begin_wire();
        let at = p(200.0, 200.0);
        // The first click of the double click starts nothing.
        editor.click(&mut doc, page, at, TOL);
        assert!(matches!(editor.tool(), Tool::Wire(w) if w.start.is_none()));
        assert!(editor.key(&mut doc, EditorKey::StartFree, &[]));
        let Tool::Wire(w) = editor.tool() else {
            panic!("wiring")
        };
        assert!(matches!(
            w.start,
            Some(Target::Endpoint(Endpoint::Free { .. }, _))
        ));
        // It goes on like any wire and ends on a pin.
        assert_eq!(
            click_pin(&mut editor, &mut doc, page, a, "14"),
            Clicked::Edited
        );
        let wire = doc.project().wires().next().expect("a wire is stored");
        assert!(
            matches!(wire.from, Endpoint::Free { at: f } if f == at),
            "{:?}",
            wire.from
        );
    }
}

#[test]
fn carrying_a_contact_over_a_coil_says_it_will_link() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let contact = symbol_at(&doc, page, p(120.0, 40.0));
    editor.hover(&doc, page, p(120.0, 40.0), TOL);
    assert!(editor.begin_move(&[contact.into()]));
    let before = editor.status(&doc, page);
    editor.hint_link(doc.project(), &[contact.into()], Some(coil.into()));
    let status = editor.status(&doc, page);
    assert!(status.starts_with("Link to "), "{status}");
    assert_ne!(status, before);
    // Over anything else the ordinary hint returns.
    editor.hint_link(doc.project(), &[contact.into()], Some(contact.into()));
    assert_eq!(editor.status(&doc, page), before);
}

#[test]
fn a_row_drag_places_evenly_spaced_symbols_as_one_undo_step() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.hover(&doc, page, p(40.0, 40.0), TOL);
    assert!(editor.begin_row());
    editor.row_follow(p(200.0, 44.0), 8.0);
    let depth = doc.undo_depth();
    assert_eq!(editor.end_row(&mut doc, page), Clicked::Edited);
    assert_eq!(doc.undo_depth(), depth + 1);
    let mut xs: Vec<f64> = doc
        .project()
        .symbols()
        .map(|s| s.placement.origin.x)
        .collect();
    xs.sort_by(f64::total_cmp);
    assert!(xs.len() >= 3, "{xs:?}");
    assert_eq!(xs[0], 40.0);
    let pitch = xs[1] - xs[0];
    assert!(pitch > 0.0 && xs.windows(2).all(|w| (w[1] - w[0] - pitch).abs() < 1e-9));
    assert!(*xs.last().unwrap() <= 200.0);
    // Auto tags in order, as if placed one by one.
    assert_eq!(tags(&doc).len(), xs.len());
    doc.undo().unwrap();
    assert_eq!(doc.project().symbols().count(), 0);
    // The symbol is still on the pointer.
    assert!(matches!(editor.tool(), Tool::Place(_)));
}

#[test]
fn a_row_stops_before_another_device_and_a_short_drag_places_one() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    editor.leave_tool();
    editor.begin_place("iec/contacts/no", None);
    editor.hover(&doc, page, p(40.0, 40.0), TOL);
    editor.begin_row();
    editor.row_follow(p(300.0, 40.0), 8.0);
    editor.end_row(&mut doc, page);
    let mut xs: Vec<f64> = doc
        .project()
        .symbols()
        .map(|s| s.placement.origin.x)
        .collect();
    xs.sort_by(f64::total_cmp);
    assert!(xs.iter().filter(|&&x| x >= 120.0).count() == 1, "{xs:?}");
    // A drag that never passes one pitch is the single symbol.
    let n = doc.project().symbols().count();
    editor.hover(&doc, page, p(40.0, 100.0), TOL);
    editor.begin_row();
    editor.row_follow(p(42.0, 100.0), 8.0);
    editor.end_row(&mut doc, page);
    assert_eq!(doc.project().symbols().count(), n + 1);
    // Esc cancels the drag and keeps the symbol in hand.
    editor.hover(&doc, page, p(40.0, 160.0), TOL);
    editor.begin_row();
    editor.row_follow(p(200.0, 160.0), 8.0);
    assert!(editor.cancel_step());
    assert!(matches!(editor.tool(), Tool::Place(_)));
    assert_eq!(doc.project().symbols().count(), n + 1);
}

#[test]
fn a_row_of_terminals_takes_the_pitch_of_the_strip_it_joins() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(56.0, 40.0), TOL);
    // The strip is 16 mm apart; a row dragged out after it matches.
    editor.hover(&doc, page, p(72.0, 40.0), TOL);
    assert!(editor.begin_row());
    editor.row_follow(p(160.0, 40.0), 8.0);
    assert_eq!(editor.end_row(&mut doc, page), Clicked::Edited);
    let mut xs: Vec<f64> = doc
        .project()
        .symbols()
        .map(|s| s.placement.origin.x)
        .collect();
    xs.sort_by(f64::total_cmp);
    assert_eq!(xs.len(), 2 + 6, "{xs:?}");
    assert!(
        xs.windows(2).all(|w| (w[1] - w[0] - 16.0).abs() < 1e-9),
        "{xs:?}"
    );
    // One strip all along.
    assert_eq!(strip_tags(&doc), ["-X1"]);
}

fn strip_tags(doc: &Document) -> Vec<String> {
    let mut t: Vec<String> = doc
        .project()
        .devices()
        .filter(|d| d.kind == novo_core::DeviceKind::TerminalStrip)
        .map(|d| d.tag.to_string())
        .collect();
    t.sort_by(|a, b| novo_core::natural_cmp(a, b));
    t
}

#[test]
fn a_terminal_next_to_a_strip_joins_it_and_one_elsewhere_starts_the_next_strip() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    // Next to it, and directly left of it: both join -X1.
    editor.click(&mut doc, page, p(48.0, 40.0), TOL);
    editor.click(&mut doc, page, p(32.0, 40.0), TOL);
    assert_eq!(strip_tags(&doc), ["-X1"]);
    // Far away: a new strip with the next free number, not -X1 again.
    editor.click(&mut doc, page, p(140.0, 40.0), TOL);
    assert_eq!(strip_tags(&doc), ["-X1", "-X2"]);
    // Out of line with -X1 is not adjacent either.
    editor.click(&mut doc, page, p(40.0, 90.0), TOL);
    assert_eq!(strip_tags(&doc), ["-X1", "-X2", "-X3"]);
    // Next to the second strip joins that one.
    editor.click(&mut doc, page, p(148.0, 40.0), TOL);
    assert_eq!(strip_tags(&doc).len(), 3);
}

#[test]
fn dragging_a_one_pole_breaker_places_one_multi_pole_device() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/protection/mcb_1p", None);
    editor.hover(&doc, page, p(40.0, 40.0), TOL);
    assert!(editor.begin_row());
    // 20 mm along: poles at 0, 8 and 16 mm, so a 3-pole breaker.
    editor.row_follow(p(60.0, 41.0), 8.0);
    let depth = doc.undo_depth();
    assert_eq!(editor.end_row(&mut doc, page), Clicked::Edited);
    assert_eq!(doc.undo_depth(), depth + 1);
    let symbols: Vec<_> = doc.project().symbols().collect();
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].symbol.0, "iec/protection/mcb_3p");
    assert_eq!(symbols[0].placement.origin, p(40.0, 40.0));
    // Past four poles it stops at four; backwards it grows to the left.
    editor.hover(&doc, page, p(200.0, 100.0), TOL);
    editor.begin_row();
    editor.row_follow(p(120.0, 100.0), 8.0);
    editor.end_row(&mut doc, page);
    let four = doc
        .project()
        .symbols()
        .find(|s| s.symbol.0 == "iec/protection/mcb_4p")
        .expect("a 4-pole breaker");
    assert_eq!(four.placement.origin, p(176.0, 100.0));
}

#[test]
fn set_potential_on_selected_feeds_is_one_undo_step() {
    use novo_core::{Pin, Placement};
    let (mut doc, page, _) = setup();
    let (feeds, _) = doc
        .transact("Feeds", |tx| {
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let l2 = tx.add_potential("L2", PotentialKind::Line)?;
            let mut ids = Vec::new();
            for (i, pot) in [l1, l2].into_iter().enumerate() {
                ids.push(tx.place_symbol(
                    page,
                    potential::FEED_SYMBOL,
                    Placement::at(p(10.0 * i as f64, 0.0)),
                    vec![Pin::new("1", 0.0, 8.0)],
                    SymbolRole::PotentialFeed { potential: pot },
                )?);
            }
            Ok(ids)
        })
        .unwrap();
    let spec = potential::PotentialSpec::new("N", PotentialKind::Neutral, Some(0.0));
    let (changed, _) = doc
        .transact("Set potential", |tx| {
            potential::set_feed_potential(
                tx,
                &feeds,
                &spec,
                &potential::FeedSymbols {
                    line: potential::FEED_SYMBOL.into(),
                    earth: potential::FEED_PE_SYMBOL.into(),
                },
            )
        })
        .unwrap();
    assert_eq!(changed, feeds);
    for f in &feeds {
        let SymbolRole::PotentialFeed { potential } = doc.project().symbol(*f).unwrap().role else {
            panic!("still a feed")
        };
        assert_eq!(doc.project().potential(potential).unwrap().name, "N");
    }
    doc.undo().unwrap();
    let SymbolRole::PotentialFeed { potential } = doc.project().symbol(feeds[0]).unwrap().role
    else {
        panic!()
    };
    assert_eq!(doc.project().potential(potential).unwrap().name, "L1");
}

#[test]
fn facing_pins_are_wired_with_the_drop_by_default() {
    let (mut doc, page, mut editor) = setup();
    editor.set_connect_mode(novo_editor::tool::ConnectMode::Draw);
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    let depth = doc.undo_depth();
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    // Three wires, no proposals, and the drop is still one undo step.
    assert_eq!(doc.project().wires().count(), 3);
    assert!(editor.proposals().is_empty());
    assert_eq!(doc.undo_depth(), depth + 1);
    doc.undo().unwrap();
    assert_eq!(doc.project().wires().count(), 0);
}

#[test]
fn never_mode_draws_and_proposes_nothing() {
    let (mut doc, page, mut editor) = setup();
    editor.set_connect_mode(novo_editor::tool::ConnectMode::Never);
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(doc.project().wires().count(), 0);
    assert!(editor.proposals().is_empty());
}

#[test]
fn moving_a_device_leaves_its_wires_behind_as_open_ends() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 100.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    editor.leave_tool();
    let w = doc.project().wires().next().unwrap().id;
    let was = pin_pos(&doc, b, "13");
    let depth = doc.undo_depth();

    editor.hover(&doc, page, p(80.0, 100.0), TOL);
    assert!(editor.key(&mut doc, EditorKey::Move, &[AnyId::Symbol(b)]));
    editor.hover(&doc, page, p(200.0, 160.0), TOL);
    assert_eq!(
        editor.click(&mut doc, page, p(200.0, 160.0), TOL),
        Clicked::Edited,
        "{:?}",
        editor.notice()
    );
    assert_eq!(doc.undo_depth(), depth + 1);
    // The device moved alone; the wire still starts at the first device and
    // now ends in the air where the pin was.
    let wire = doc.project().wire(w).unwrap();
    assert_eq!(wire.from, Endpoint::pin(a, 1));
    assert_eq!(wire.to, Endpoint::Free { at: was });
    assert_ne!(pin_pos(&doc, b, "13"), was);
}

#[test]
fn joining_a_wire_lands_on_the_grid_not_where_the_pointer_crosses() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(40.0, 120.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    editor.leave_tool();
    let x = pin_pos(&doc, a, "14").x;
    let mid = (pin_pos(&doc, a, "14").y + pin_pos(&doc, b, "13").y) / 2.0;

    editor.begin_wire();
    editor.hover(&doc, page, p(x + 0.3, mid + 1.37), TOL);
    let at = editor.cursor().unwrap();
    assert_eq!(at.x, x);
    assert_eq!(at.y % editor.grid, 0.0, "{at:?} is off the grid");
}

#[test]
fn the_feed_menu_sets_every_selected_feed_in_one_step() {
    use novo_core::{AnyId, Pin, Placement};
    use novo_editor::potential_menu;
    let (mut doc, page, mut editor) = setup();
    let (feeds, _) = doc
        .transact("Feeds", |tx| {
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let l2 = tx.add_potential("L2", PotentialKind::Line)?;
            let mut ids = Vec::new();
            for (i, pot) in [l1, l2].into_iter().enumerate() {
                ids.push(tx.place_symbol(
                    page,
                    potential::FEED_SYMBOL,
                    Placement::at(p(10.0 * i as f64, 0.0)),
                    vec![Pin::new("1", 0.0, 8.0)],
                    SymbolRole::PotentialFeed { potential: pot },
                )?);
            }
            Ok(ids)
        })
        .unwrap();
    let selection: Vec<AnyId> = feeds.iter().map(|&f| AnyId::Symbol(f)).collect();
    let menu = potential_menu::feed_menu(doc.project(), &selection).unwrap();
    assert_eq!(menu.current, None, "L1 and L2 differ");
    let names: Vec<_> = menu.chips.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["L1", "L2", "L3", "N", "PE", "+24 V", "0 V"]);
    let depth = doc.undo_depth();
    let pe = menu.chips[4].clone();
    assert!(editor.set_feed_potential(&mut doc, &menu.feeds, &pe));
    assert_eq!(doc.undo_depth(), depth + 1);
    let menu = potential_menu::feed_menu(doc.project(), &selection).unwrap();
    assert_eq!(menu.current.as_deref(), Some("PE"));
    // Not a feed: no menu.
    assert!(potential_menu::feed_menu(doc.project(), &[]).is_none());
}

#[test]
fn the_pe_menu_shows_the_state_and_the_override() {
    use novo_editor::potential_menu;
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    let x = symbol_at(&doc, page, p(40.0, 40.0));
    let sel = [AnyId::Symbol(x)];
    let menu = potential_menu::pe_menu(doc.project(), &sel).unwrap();
    assert!(!menu.all_pe && !menu.overridden);
    let terminals = menu.terminals.clone();
    doc.transact("pe", |tx| novo_terminals::toggle_pe(tx, &terminals))
        .unwrap();
    let menu = potential_menu::pe_menu(doc.project(), &sel).unwrap();
    assert!(menu.all_pe && menu.overridden);
}

#[test]
fn corners_preview_shows_the_corner_and_t_piece_with_their_arms() {
    use novo_core::Direction;
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(40.0, 120.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    editor.leave_tool();
    let (top, bottom) = (pin_pos(&doc, a, "14"), pin_pos(&doc, b, "13"));

    // A second wire from the lower pin of the first device, pointer off to
    // one side: the elbow is a corner with an arm back and an arm onwards.
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "13");
    editor.hover(&doc, page, p(top.x + 40.0, top.y - 20.0), TOL);
    let piece = editor.preview(&doc, page).piece.expect("a corner piece");
    assert_eq!(piece.arms.len(), 2);
    assert_ne!(piece.arms[0].vector(), -piece.arms[1].vector());

    // On the first wire it is a T: the branch back, the wire's two ways on.
    let mid = (top.y + bottom.y) / 2.0;
    editor.hover(&doc, page, p(top.x, mid), TOL);
    let t = editor.preview(&doc, page).piece.expect("a T piece");
    assert_eq!(t.arms.len(), 3);
    assert!(t.arms.contains(&Direction::Up) && t.arms.contains(&Direction::Down));
}

#[test]
fn a_wire_override_is_one_step_and_removable() {
    use novo_editor::potential_menu;
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/motors/motor_3ph", None);
    editor.click(&mut doc, page, p(60.0, 100.0), TOL);
    let x = symbol_at(&doc, page, p(40.0, 40.0));
    let m = symbol_at(&doc, page, p(60.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, x, "2");
    click_pin(&mut editor, &mut doc, page, m, "U1");
    let wire = doc.project().wires().next().unwrap().id;
    let sel = [AnyId::Wire(wire)];
    let menu = potential_menu::wire_override_menu(doc.project(), &sel).unwrap();
    assert!(!menu.overridden);
    let depth = doc.undo_depth();
    assert!(editor.override_wire_potential(&mut doc, &menu.wires, Some(&menu.chips[1])));
    assert_eq!(doc.undo_depth(), depth + 1);
    let menu = potential_menu::wire_override_menu(doc.project(), &sel).unwrap();
    assert!(menu.overridden);
    assert!(editor.override_wire_potential(&mut doc, &menu.wires, None));
    assert!(
        !potential_menu::wire_override_menu(doc.project(), &sel)
            .unwrap()
            .overridden
    );
}

#[test]
fn show_where_it_goes_finds_the_wires_and_terminals_on_the_potential() {
    use novo_editor::potential_menu;
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/motors/motor_3ph", None);
    editor.click(&mut doc, page, p(60.0, 100.0), TOL);
    let x = symbol_at(&doc, page, p(40.0, 40.0));
    let m = symbol_at(&doc, page, p(60.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, x, "2");
    click_pin(&mut editor, &mut doc, page, m, "U1");
    let wire = doc.project().wires().next().unwrap().id;
    let menu = editor.potential_menu(&doc, &[AnyId::Wire(wire)]);
    assert!(editor.assign_potentials(&mut doc, &menu.wires, &menu.declare[0]));
    let feed = doc
        .project()
        .symbols()
        .find(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
        .expect("a feed was placed")
        .id;
    let found = potential_menu::where_it_goes(doc.project(), page, feed);
    assert!(found.contains(&AnyId::Symbol(x)), "the terminal on the net");
    assert!(
        found.iter().any(|id| matches!(id, AnyId::Wire(_))),
        "the wire on the net"
    );
    assert!(
        !found.contains(&AnyId::Symbol(m)),
        "a motor is not a terminal"
    );
}

#[test]
fn a_pin_drag_shows_no_corner_piece() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let from = pin_pos(&doc, a, "14");
    editor.hover(&doc, page, from, TOL);
    editor.leave_tool();
    editor.hover(&doc, page, from, TOL);
    assert!(editor.begin_drag());
    editor.hover(&doc, page, p(from.x + 40.0, from.y - 20.0), TOL);
    assert!(editor.preview(&doc, page).wire.len() >= 3);
    assert!(editor.preview(&doc, page).piece.is_none());
}

/// A drop in Draw mode with a lamp between a fuse and the contactor, the
/// lamp's centre at `x`: how many of the three wires are drawn.
fn wires_past_a_lamp_at(x: f64) -> usize {
    let (mut doc, page, mut editor) = setup();
    editor.set_connect_mode(novo_editor::tool::ConnectMode::Draw);
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/signalling/lamp", None);
    editor.click(&mut doc, page, p(x, 88.0), TOL);
    let before = doc.project().wires().count();
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 140.0), TOL);
    doc.project().wires().count() - before
}

#[test]
fn a_wire_through_the_drawn_lines_of_another_device_is_not_made() {
    // A lamp between the poles at x = 40 and 48 has its drawn lines across
    // those two columns: only the third pole is wired.
    assert_eq!(wires_past_a_lamp_at(44.0), 1);
}

#[test]
fn a_wire_past_only_the_bounding_box_of_a_device_is_made() {
    // Far from the column the lamp is out of the way entirely: all three.
    assert_eq!(wires_past_a_lamp_at(400.0), 3);
}

#[test]
fn new_potential_feeds_count_up_from_l1_on_the_page() {
    let (mut doc, page, _) = setup();
    let lib = novo_symbols::Library::builtin().unwrap();
    let sym = lib.get(potential::FEED_SYMBOL).unwrap().clone();
    let mut names = Vec::new();
    for i in 0..4 {
        let (id, _) = doc
            .transact("feed", |tx| {
                edit::place(
                    tx,
                    page,
                    &sym,
                    novo_core::Placement::at(p(40.0 * i as f64, 0.0)),
                    &PlaceOptions::new(),
                )
            })
            .unwrap();
        let SymbolRole::PotentialFeed { potential } = doc.project().symbol(id).unwrap().role else {
            panic!("a feed")
        };
        names.push(doc.project().potential(potential).unwrap().name.clone());
    }
    assert_eq!(names, ["L1", "L2", "L3", "L4"]);
    // An explicit potential is kept as given.
    let l2 = doc
        .project()
        .potentials()
        .find(|p| p.name == "L2")
        .unwrap()
        .id;
    let (id, _) = doc
        .transact("feed", |tx| {
            let options = PlaceOptions {
                potential: Some(l2),
                ..PlaceOptions::new()
            };
            edit::place(
                tx,
                page,
                &sym,
                novo_core::Placement::at(p(400.0, 0.0)),
                &options,
            )
        })
        .unwrap();
    assert!(matches!(
        doc.project().symbol(id).unwrap().role,
        SymbolRole::PotentialFeed { potential } if potential == l2
    ));
}

#[test]
fn tab_cycles_the_pins_of_a_part_and_q_ends_the_wire_there() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/mcb_3p", None);
    editor.click(&mut doc, page, p(40.0, 100.0), TOL);
    editor.click(&mut doc, page, p(120.0, 100.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 100.0));
    let b = symbol_at(&doc, page, p(120.0, 100.0));
    let pins_b = doc.project().symbol(b).unwrap().pins.len();
    assert!(pins_b >= 4, "a three pole breaker has several pins");

    // Start a wire on a pin of A, then move over the middle of B.
    editor.begin_wire();
    assert_eq!(
        click_pin(&mut editor, &mut doc, page, a, "1"),
        Clicked::Step
    );
    let body = doc.project().symbol(b).unwrap().placement.origin;
    editor.hover(&doc, page, p(body.x + 4.0, body.y + 4.0), TOL);

    // Tab picks a pin, and each further Tab moves to a different one.
    let mut seen = Vec::new();
    for _ in 0..pins_b {
        assert!(editor.key(&mut doc, EditorKey::NextPin, &[]));
        let Some(novo_editor::geometry::Target::Endpoint(Endpoint::Pin { symbol, pin }, _)) =
            editor.target()
        else {
            panic!("Tab aims at a pin");
        };
        assert_eq!(symbol, b);
        seen.push(pin);
    }
    let mut unique = seen.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), pins_b, "a full round visits every pin once");

    // Q ends the wire on the pin Tab last picked: one wire, one undo step.
    let aimed = *seen.last().unwrap();
    let depth = doc.undo_depth();
    assert!(editor.key(&mut doc, EditorKey::EndOnPart, &[]));
    assert_eq!(doc.undo_depth(), depth + 1);
    assert!(connected(&doc, pin(&doc, a, "1"), Endpoint::pin(b, aimed)));

    // With nothing in progress the keys do nothing.
    assert!(!editor.key(&mut doc, EditorKey::EndOnPart, &[]));
    assert!(!editor.key(&mut doc, EditorKey::NextPin, &[]));
}

#[test]
fn a_cable_line_collects_the_wires_it_touches() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/mcb_3p", None);
    editor.click(&mut doc, page, p(40.0, 100.0), TOL);
    editor.click(&mut doc, page, p(160.0, 100.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 100.0));
    let b = symbol_at(&doc, page, p(160.0, 100.0));
    editor.begin_wire();
    for (from, to) in [("2", "1"), ("4", "3"), ("6", "5")] {
        click_pin(&mut editor, &mut doc, page, a, from);
        click_pin(&mut editor, &mut doc, page, b, to);
    }
    editor.leave_tool();
    let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    assert_eq!(wires.len(), 3);

    // C, a line down through all of them, Enter.
    editor.begin_cable();
    let (x, top, bottom) = (100.0, 60.0, 160.0);
    assert_eq!(editor.click(&mut doc, page, p(x, top), TOL), Clicked::Step);
    assert_eq!(
        editor.click(&mut doc, page, p(x, bottom), TOL),
        Clicked::Step
    );
    assert!(editor.in_progress());
    assert!(editor.key(&mut doc, EditorKey::Finish, &[]));
    let mut got = editor.take_cable_request().expect("the line touched wires");
    got.sort();
    let mut want = wires.clone();
    want.sort();
    assert_eq!(got, want);
    assert!(editor.take_cable_request().is_none(), "taken once");
    assert!(!editor.in_progress(), "the next line starts clean");

    // A short line over one run takes the whole feed: the other wires
    // between the same two parts are its cores.
    editor.click(&mut doc, page, p(96.0, 108.0), TOL);
    editor.click(&mut doc, page, p(104.0, 108.0), TOL);
    assert!(editor.key(&mut doc, EditorKey::Finish, &[]));
    let mut got = editor.take_cable_request().expect("a request");
    got.sort();
    assert_eq!(got, want, "one touched wire brings its sibling cores");

    // A line over nothing makes no request and says so.
    editor.click(&mut doc, page, p(300.0, 20.0), TOL);
    editor.click(&mut doc, page, p(300.0, 40.0), TOL);
    assert!(!editor.key(&mut doc, EditorKey::Finish, &[]));
    assert!(editor.take_cable_request().is_none());
    assert!(editor.notice().is_some());
}

/// The lesson "Placing parts fast" tells the user to select the push button
/// and press R. The wires on its pins re-route; the wire being re-routed must
/// not count its own old straight line as another wire.
#[test]
fn rotating_a_wired_part_is_not_refused_by_its_own_wire() {
    let json = include_str!("../../../assets/lessons/placing-parts/finished.json");
    let mut doc = Document::new(novo_core::Project::from_json(json).unwrap());
    let mut editor = Editor::default();
    let s1 = doc
        .project()
        .symbols()
        .find(|s| s.symbol == novo_core::SymbolKey::from("iec/operators/pushbutton_no"))
        .map(|s| s.id)
        .expect("the lesson has its push button");
    let page = doc.project().symbol(s1).unwrap().page;
    let before = doc.project().symbol(s1).unwrap().placement;
    let wires_before: Vec<_> = doc
        .project()
        .wires()
        .map(|w| (w.id, w.route.clone()))
        .collect();
    assert!(editor.rotate_selection(&mut doc, &[AnyId::Symbol(s1)]));
    assert_ne!(doc.project().symbol(s1).unwrap().placement, before);
    assert!(
        novo_editor::overlap::page_overlaps(doc.project(), page).is_empty(),
        "rotating must leave no wire along another"
    );
    doc.undo().unwrap();
    assert_eq!(doc.project().symbol(s1).unwrap().placement, before);
    let wires_after: Vec<_> = doc
        .project()
        .wires()
        .map(|w| (w.id, w.route.clone()))
        .collect();
    assert_eq!(wires_before, wires_after);
}

/// Where no clear route exists for a turned part's wires, R still turns it
/// (one undo step) and says so, instead of refusing.
#[test]
fn rotating_a_part_whose_wires_cannot_keep_clear_still_turns_it() {
    let json = include_str!("../../../assets/lessons/design-checks/project.json");
    let mut doc = Document::new(novo_core::Project::from_json(json).unwrap());
    let mut editor = Editor::default();
    let fuse = doc
        .project()
        .symbols()
        .find(|s| s.symbol == novo_core::SymbolKey::from("iec/protection/fuse_3p"))
        .map(|s| s.id)
        .expect("a three pole fuse");
    let before = doc.project().symbol(fuse).unwrap().placement;
    assert!(editor.rotate_selection(&mut doc, &[AnyId::Symbol(fuse)]));
    assert_ne!(doc.project().symbol(fuse).unwrap().placement, before);
    doc.undo().unwrap();
    assert_eq!(doc.project().symbol(fuse).unwrap().placement, before);
}

#[test]
fn joining_a_wire_never_glides_along_it_off_the_grid() {
    use novo_editor::geometry::{snap_along_wire, wire_points};
    let (mut doc, page, [a, _b, c, _d]) = two_rows();
    let w1 = doc
        .transact("w1", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), a, "14"),
                &[],
                target(tx.project(), c, "13"),
            )
        })
        .unwrap()
        .0;
    let pts = wire_points(doc.project(), w1).unwrap();
    // The horizontal stretch y = 88 runs x = 40..60. With a 15 mm grid the
    // only grid line inside it is x = 45; the pointer sweeps the whole
    // stretch, including the part nearest the end at x = 60 whose own grid
    // line is the wire end, and always lands on 45.
    assert!(pts.iter().any(|q| (q.y - 88.0).abs() < 1e-6));
    let mut x = 40.5;
    while x < 59.6 {
        let at = snap_along_wire(doc.project(), w1, p(x, 88.0), 15.0);
        assert_eq!(at, p(45.0, 88.0), "pointer at x = {x}");
        x += 0.5;
    }
    // A fine grid still picks the nearest line, as before.
    assert_eq!(
        snap_along_wire(doc.project(), w1, p(52.4, 88.0), 5.0),
        p(50.0, 88.0)
    );
    // No grid line inside the stretch: nothing to snap to, the point stays.
    assert_eq!(
        snap_along_wire(doc.project(), w1, p(52.4, 88.0), 40.0),
        p(52.4, 88.0)
    );
}

#[test]
fn a_placed_earth_feed_is_pe_not_the_next_line() {
    let (mut doc, page, _) = setup();
    let lib = novo_symbols::Library::builtin().unwrap();
    let place = |doc: &mut Document, key: &str, x: f64| {
        let sym = lib.get(key).unwrap().clone();
        doc.transact("feed", |tx| {
            edit::place(
                tx,
                page,
                &sym,
                novo_core::Placement::at(p(x, 0.0)),
                &PlaceOptions::new(),
            )
        })
        .unwrap()
        .0
    };
    place(&mut doc, potential::FEED_SYMBOL, 0.0);
    let earth = place(&mut doc, potential::FEED_PE_SYMBOL, 40.0);
    let SymbolRole::PotentialFeed { potential } = doc.project().symbol(earth).unwrap().role else {
        panic!("a feed")
    };
    let pot = doc.project().potential(potential).unwrap();
    assert_eq!(pot.name, "PE");
    assert_eq!(pot.kind, PotentialKind::ProtectiveEarth);
    // The next line feed is still L2.
    assert_eq!(edit::next_feed_name(doc.project(), page), "L2");
}

#[cfg(feature = "art")]
#[test]
fn a_note_offset_is_one_undo_step_and_reset_clears_it() {
    use novo_canvas::model::{NOTE_DX, NOTE_DY};
    let (mut doc, _page, mut editor, [a, b, _]) = three_contacts();
    let depth = doc.undo_depth();
    assert!(editor.set_note_offset(&mut doc, a, Some(p(7.0, -3.0))));
    assert_eq!(doc.undo_depth(), depth + 1);
    let props = &doc.project().symbol(a).unwrap().properties;
    assert_eq!(props.get(NOTE_DX), Some(&novo_core::Value::Float(7.0)));
    assert_eq!(props.get(NOTE_DY), Some(&novo_core::Value::Float(-3.0)));

    // Reset only touches selected symbols that were moved.
    assert!(!editor.reset_notes(&mut doc, &[AnyId::Symbol(b)]));
    assert_eq!(
        editor.notice(),
        Some("No moved note on the selection"),
        "says why nothing happened"
    );
    assert!(editor.reset_notes(&mut doc, &[AnyId::Symbol(a), AnyId::Symbol(b)]));
    assert!(
        !doc.project()
            .symbol(a)
            .unwrap()
            .properties
            .contains_key(NOTE_DX)
    );
    doc.undo().unwrap();
    assert!(
        doc.project()
            .symbol(a)
            .unwrap()
            .properties
            .contains_key(NOTE_DX)
    );
    assert!(editor.set_note_offset(&mut doc, a, None));
    assert!(
        !doc.project()
            .symbol(a)
            .unwrap()
            .properties
            .contains_key(NOTE_DY)
    );
}

#[test]
fn changing_the_source_of_a_short_wire_keeps_the_wire_and_its_feed() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 80.0), TOL);
    let f = symbol_at(&doc, page, p(40.0, 80.0));
    // A feed standing right under the fuse, turned half way round, with a
    // short wire from its pin to the fuse pin.
    let lib = novo_symbols::Library::builtin().unwrap();
    let sym = lib.get(potential::FEED_SYMBOL).unwrap().clone();
    let (feed, _) = doc
        .transact("feed", |tx| {
            edit::place(
                tx,
                page,
                &sym,
                novo_core::Placement::at(p(40.0, 56.0)),
                &PlaceOptions::new(),
            )
        })
        .unwrap();
    assert!(editor.rotate_selection(&mut doc, &[AnyId::Symbol(feed)]));
    assert!(editor.rotate_selection(&mut doc, &[AnyId::Symbol(feed)]));
    let feed_pin = pin(&doc, feed, "1");
    let (a, b) = (
        doc.project().endpoint_position(feed_pin).unwrap(),
        pin_pos(&doc, f, "1"),
    );
    editor.begin_wire();
    editor.click(&mut doc, page, a, TOL);
    editor.click(&mut doc, page, b, TOL);
    editor.leave_tool();
    let wire = doc.project().wires().next().expect("the short wire").id;
    let menu = editor.potential_menu(&doc, &[AnyId::Wire(wire)]);
    assert!(menu.declare[0].label.starts_with("Change source: "));
    let n = menu
        .declare
        .iter()
        .find(|s| s.specs[0].name == "N")
        .unwrap()
        .clone();
    let wires_before = doc.project().wires().count();
    let symbols_before = doc.project().page_contents(page).symbols.len();
    editor.assign_potentials(&mut doc, &[wire], &n);
    assert_eq!(doc.project().wires().count(), wires_before, "wire kept");
    assert_eq!(
        doc.project().page_contents(page).symbols.len(),
        symbols_before,
        "feed kept"
    );
    assert!(connected(&doc, pin(&doc, feed, "1"), pin(&doc, f, "1")));
    let netlist = doc.project().netlist();
    let pot = netlist.potential_of(pin(&doc, f, "1")).unwrap();
    assert_eq!(doc.project().potential(pot).unwrap().name, "N");
    assert!(netlist.potential_conflicts().next().is_none());
}

#[test]
fn a_feed_dropped_on_a_coils_low_side_is_neutral_and_the_high_side_is_l1() {
    let (mut doc, page, _) = setup();
    let lib = novo_symbols::Library::builtin().unwrap();
    let coil_sym = lib.get("iec/coils/relay").unwrap().clone();
    let feed_sym = lib.get(potential::FEED_SYMBOL).unwrap().clone();
    let (coil, _) = doc
        .transact("coil", |tx| {
            edit::place(
                tx,
                page,
                &coil_sym,
                novo_core::Placement::at(p(40.0, 60.0)),
                &PlaceOptions::new(),
            )
        })
        .unwrap();
    let feed_at = |doc: &mut Document, pin_name: &str, rotation| {
        let at = pin_pos(doc, coil, pin_name);
        let sym = feed_sym.clone();
        doc.transact("feed", |tx| {
            edit::place(
                tx,
                page,
                &sym,
                novo_core::Placement {
                    origin: p(at.x, at.y + if rotation { 8.0 } else { -8.0 }),
                    rotation: if rotation {
                        novo_core::Rotation::R180
                    } else {
                        novo_core::Rotation::R0
                    },
                    mirrored: false,
                },
                &PlaceOptions::new(),
            )
        })
        .unwrap()
        .0
    };
    let high = feed_at(&mut doc, "A1", false);
    let low = feed_at(&mut doc, "A2", true);
    let name = |doc: &Document, feed| {
        let SymbolRole::PotentialFeed { potential } = doc.project().symbol(feed).unwrap().role
        else {
            panic!("a feed")
        };
        doc.project().potential(potential).unwrap().name.clone()
    };
    assert!(connected(&doc, pin(&doc, high, "1"), pin(&doc, coil, "A1")));
    assert!(connected(&doc, pin(&doc, low, "1"), pin(&doc, coil, "A2")));
    assert_eq!(name(&doc, high), "L1");
    assert_eq!(name(&doc, low), "N");
}

/// The release probe: breaker, motor, then the contactor's power contacts
/// dropped on the three feed wires. Each wire is split by the contacts, so
/// L1, L2 and L3 run breaker pin to contact pin to motor pin.
#[test]
fn power_contacts_dropped_on_the_feed_land_on_all_three_wires() {
    let (mut doc, page, mut editor) = setup();
    for (id, at) in [
        ("iec/protection/mcb_3p", p(100.0, 40.0)),
        ("iec/motors/motor_3ph", p(100.0, 200.0)),
    ] {
        editor.begin_place(id, None);
        editor.click(&mut doc, page, at, TOL);
        editor.leave_tool();
    }
    let breaker = symbol_at(&doc, page, p(100.0, 40.0));
    let motor = symbol_at(&doc, page, p(100.0, 200.0));
    for (a, b) in [("2", "U1"), ("4", "V1"), ("6", "W1")] {
        editor.begin_wire();
        click_pin(&mut editor, &mut doc, page, breaker, a);
        click_pin(&mut editor, &mut doc, page, motor, b);
        editor.leave_tool();
    }
    editor.auto_connect = true;
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(100.0, 100.0), TOL);
    editor.leave_tool();
    let contacts = symbol_at(&doc, page, p(100.0, 100.0));
    for (feed, top, bottom, load) in [
        ("2", "1", "2", "U1"),
        ("4", "3", "4", "V1"),
        ("6", "5", "6", "W1"),
    ] {
        let net = |a: Endpoint, b: Endpoint| connected(&doc, a, b);
        assert!(
            net(pin(&doc, breaker, feed), pin(&doc, contacts, top)),
            "{feed}"
        );
        assert!(
            net(pin(&doc, contacts, bottom), pin(&doc, motor, load)),
            "{load}"
        );
        assert!(
            !net(pin(&doc, breaker, feed), pin(&doc, motor, load)),
            "{feed} bypasses the contacts"
        );
    }
}

#[test]
fn a_feed_dropped_with_its_pin_on_a_breakers_output_pin_is_connected_in_either_mode() {
    for mode in [
        novo_editor::tool::ConnectMode::Draw,
        novo_editor::tool::ConnectMode::Ask,
    ] {
        feed_on_a_pin(mode);
    }
}

fn feed_on_a_pin(mode: novo_editor::tool::ConnectMode) {
    for gap in [0.0, 5.0] {
        feed_below_a_pin(mode, gap);
    }
}

/// A potential feed turned to face up and dropped below a fuse's output pin,
/// `gap` mm from it (0: the pins touch).
fn feed_below_a_pin(mode: novo_editor::tool::ConnectMode, gap: f64) {
    let (mut doc, page, mut editor) = setup();
    editor.set_connect_mode(mode);
    editor.begin_place("iec/protection/fuse", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let fuse = symbol_at(&doc, page, p(40.0, 40.0));
    let at = pin_pos(&doc, fuse, "2");
    editor.begin_place(potential::FEED_SYMBOL, None);
    editor.key(&mut doc, EditorKey::Rotate, &[]);
    editor.key(&mut doc, EditorKey::Rotate, &[]);
    let hover = p(at.x, at.y + 30.0);
    editor.hover(&doc, page, hover, TOL);
    let ghost = editor.preview(&doc, page).symbols[0].clone();
    let offset = at - ghost.pin_position(0).unwrap();
    let origin = p(hover.x + offset.x, hover.y + gap + offset.y);
    editor.hover(&doc, page, origin, TOL);
    editor.click(&mut doc, page, origin, TOL);
    let feed = doc
        .project()
        .page_contents(page)
        .symbols
        .into_iter()
        .find(|&s| s != fuse)
        .expect("the feed");
    if mode == novo_editor::tool::ConnectMode::Ask && gap > 0.0 {
        // Proposed, and Enter takes it.
        assert_eq!(editor.proposals().len(), 1, "gap {gap}");
        editor.accept_proposal(&mut doc);
    }
    editor.leave_tool();
    assert!(
        connected(&doc, pin(&doc, fuse, "2"), Endpoint::pin(feed, 0)),
        "{mode:?} gap {gap}: the feed's pin faces the fuse's output pin and is joined to it"
    );
}

/// A wire between two open ends with the given bends.
fn bent_wire(
    doc: &mut Document,
    page: PageId,
    ends: (Point, Point),
    route: Vec<Point>,
) -> novo_core::WireId {
    doc.transact("Wire", |tx| {
        let wire = tx.connect_on(
            page,
            Endpoint::Free { at: ends.0 },
            Endpoint::Free { at: ends.1 },
        )?;
        tx.update::<novo_core::Wire>(wire, |w| w.route = route)?;
        Ok(wire)
    })
    .unwrap()
    .0
}

fn right_angles(doc: &Document, wire: novo_core::WireId) -> bool {
    let points = novo_editor::geometry::wire_points(doc.project(), wire).unwrap();
    points
        .windows(2)
        .all(|w| (w[0].x - w[1].x).abs() < 1e-6 || (w[0].y - w[1].y).abs() < 1e-6)
}

#[test]
fn deleting_a_corner_of_a_u_bend_straightens_it_and_drops_both_corners() {
    let (mut doc, page, _) = setup();
    let wire = bent_wire(
        &mut doc,
        page,
        (p(0.0, 0.0), p(40.0, 0.0)),
        vec![p(0.0, 20.0), p(40.0, 20.0)],
    );
    let depth = doc.undo_depth();
    doc.transact("Delete corner", |tx| edit::remove_corner(tx, wire, 1))
        .unwrap();
    assert!(doc.project().wire(wire).unwrap().route.is_empty());
    assert!(right_angles(&doc, wire));
    assert_eq!(doc.undo_depth(), depth + 1);
}

#[test]
fn deleting_a_corner_whose_neighbours_line_up_runs_straight_between_them() {
    let (mut doc, page, _) = setup();
    // Out, a bump up and back: the middle two corners are the bump.
    let wire = bent_wire(
        &mut doc,
        page,
        (p(0.0, 0.0), p(60.0, 0.0)),
        vec![p(20.0, 0.0), p(20.0, 10.0), p(40.0, 10.0), p(40.0, 0.0)],
    );
    doc.transact("Delete corner", |tx| edit::remove_corner(tx, wire, 0))
        .unwrap();
    let route = doc.project().wire(wire).unwrap().route.clone();
    assert!(route.len() < 4, "corners dropped: {route:?}");
    assert!(right_angles(&doc, wire));
}

#[test]
fn deleting_a_corner_the_wire_needs_is_refused_and_changes_nothing() {
    let (mut doc, page, _) = setup();
    // A lone L-bend and a Z-bend cannot lose a corner and stay orthogonal.
    for (end, route) in [
        (p(40.0, 30.0), vec![p(0.0, 30.0)]),
        (p(10.0, 10.0), vec![p(5.0, 0.0), p(5.0, 10.0)]),
    ] {
        let wire = bent_wire(&mut doc, page, (p(0.0, 0.0), end), route.clone());
        let depth = doc.undo_depth();
        let refused = doc.transact("Delete corner", |tx| edit::remove_corner(tx, wire, 0));
        assert!(refused.is_err(), "refused for {route:?}");
        assert_eq!(doc.project().wire(wire).unwrap().route, route, "unchanged");
        assert_eq!(doc.undo_depth(), depth, "no empty undo step");
        assert!(right_angles(&doc, wire));
    }
}

#[test]
fn placing_proposes_by_default_and_draws_nothing_on_its_own() {
    use novo_editor::tool::ConnectMode;
    let (mut doc, page, mut editor) = setup();
    assert_eq!(editor.connect_mode(), ConnectMode::Ask);
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(
        doc.project().wires().count(),
        0,
        "no wire without accepting"
    );
    assert!(
        !editor.proposals().is_empty(),
        "the facing pins are proposed"
    );
}

#[test]
fn r_on_free_text_and_a_symbol_turns_the_text_once_and_the_symbol_about_its_pivot() {
    use novo_core::{Rotation, TextContent, TextPlacement};
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(100.0, 100.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(100.0, 100.0));
    let before = doc.project().symbol(coil).unwrap().placement;
    let (text, _) = doc
        .transact("Text", |tx| {
            tx.add_text(
                page,
                TextContent::Literal {
                    text: "note".into(),
                },
                TextPlacement {
                    offset: p(160.0, 40.0),
                    ..Default::default()
                },
                None,
            )
        })
        .unwrap();
    let before_text = doc.project().text(text).unwrap().placement;
    assert_eq!(before_text.rotation, Rotation::R0);
    let selection = [AnyId::Symbol(coil), AnyId::Text(text)];
    assert!(editor.key(&mut doc, EditorKey::Rotate, &selection));
    let after = doc.project().text(text).unwrap().placement;
    assert_eq!(after.rotation, Rotation::R90, "turned exactly once");
    assert_eq!(
        after.offset, before_text.offset,
        "the text stays where it is"
    );
    let turned = doc.project().symbol(coil).unwrap().placement;
    assert_ne!(turned.rotation, before.rotation, "the symbol turned");
    assert_eq!(turned.origin, before.origin, "about its own pivot");
    // A text alone turns too, and four turns come back.
    for _ in 0..3 {
        assert!(editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Text(text)]));
    }
    assert_eq!(
        doc.project().text(text).unwrap().placement.rotation,
        Rotation::R0
    );
}

#[test]
fn a_device_is_not_placed_on_top_of_another_and_the_refusal_says_which() {
    let (mut doc, page, mut editor) = setup();
    let hit = &editor.catalog.search("con")[0];
    assert!(editor.begin_place(&hit.symbol.clone(), None));
    assert_eq!(
        editor.click(&mut doc, page, p(100.0, 100.0), TOL),
        Clicked::Edited
    );
    let before = doc.project().page_contents(page).symbols.len();
    // Four millimetres lower: the bodies overlap.
    assert_eq!(
        editor.click(&mut doc, page, p(100.0, 104.0), TOL),
        Clicked::Refused
    );
    assert_eq!(
        doc.project().page_contents(page).symbols.len(),
        before,
        "nothing placed"
    );
    assert_eq!(
        doc.project().devices().count(),
        1,
        "no device was made either"
    );
    let notice = editor.notice().unwrap_or_default().to_owned();
    assert!(notice.contains("would lie on"), "{notice}");
    // Well clear of it, it is placed.
    assert_eq!(
        editor.click(&mut doc, page, p(160.0, 100.0), TOL),
        Clicked::Edited
    );
}

#[test]
fn a_device_moved_onto_another_goes_back_with_a_reason() {
    let (mut doc, page, mut editor) = setup();
    let hit = &editor.catalog.search("con")[0];
    assert!(editor.begin_place(&hit.symbol.clone(), None));
    for x in [100.0, 160.0] {
        assert_eq!(
            editor.click(&mut doc, page, p(x, 100.0), TOL),
            Clicked::Edited
        );
    }
    let moving = symbol_at(&doc, page, p(160.0, 100.0));
    editor.hover(&doc, page, p(160.0, 100.0), TOL);
    assert!(editor.begin_move(&[AnyId::Symbol(moving)]));
    editor.hover(&doc, page, p(104.0, 100.0), TOL);
    assert_eq!(
        editor.click(&mut doc, page, p(104.0, 100.0), TOL),
        Clicked::Refused
    );
    assert_eq!(
        doc.project().symbol(moving).unwrap().placement.origin,
        p(160.0, 100.0),
        "it stayed where it was"
    );
    let notice = editor.notice().unwrap_or_default().to_owned();
    assert!(notice.contains("would lie on"), "{notice}");
}

#[test]
fn r_turns_a_contactor_coil_and_a_coil_with_wires() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let before = doc.project().symbol(coil).unwrap().placement;
    assert!(editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Symbol(coil)]));
    let after = doc.project().symbol(coil).unwrap().placement;
    assert_ne!(before.rotation, after.rotation, "R left the coil as it was");
}

#[test]
fn r_turns_a_wired_contactor_coil_with_a_contact() {
    let (mut doc, page, mut editor) = setup();
    editor.set_connect_mode(novo_editor::tool::ConnectMode::Draw);
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 100.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    editor.begin_place("iec/contacts/no", Some("K1"));
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    editor.leave_tool();
    let before = doc.project().symbol(coil).unwrap().placement;
    let turned = editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Symbol(coil)]);
    let after = doc.project().symbol(coil).unwrap().placement;
    assert!(
        turned && before.rotation != after.rotation,
        "turned {turned}, notice {:?}, wires {}",
        editor.notice(),
        doc.project().wires().count()
    );
}

#[test]
fn r_turns_a_coil_selected_as_its_device() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let device = doc.project().symbol(coil).unwrap().device().unwrap();
    let before = doc.project().symbol(coil).unwrap().placement;
    let turned = editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Device(device)]);
    let after = doc.project().symbol(coil).unwrap().placement;
    assert!(
        turned && before.rotation != after.rotation,
        "turned {turned}, notice {:?}",
        editor.notice()
    );
}

#[test]
fn r_still_flips_the_elbow_when_the_pointer_has_left_the_part_after_a_pin_click() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let before = doc.project().symbol(coil).unwrap().placement;
    click_pin(&mut editor, &mut doc, page, coil, "A1");
    editor.hover(&doc, page, p(120.0, 120.0), TOL);
    let used = editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Symbol(coil)]);
    let after = doc.project().symbol(coil).unwrap().placement;
    assert!(used);
    assert_eq!(before.rotation, after.rotation, "the part must not turn");
    match editor.tool() {
        novo_editor::Tool::Wire(w) => assert!(w.flip, "the elbow flips"),
        other => panic!("the wire must stay: {other:?}"),
    }
}

#[test]
fn r_turns_a_selected_coil_when_the_pick_landed_on_its_pin_and_started_a_wire() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let before = doc.project().symbol(coil).unwrap().placement;
    // The pick falls within reach of a pin: a wire starts there, the coil stays selected.
    click_pin(&mut editor, &mut doc, page, coil, "A1");
    assert!(matches!(editor.tool(), novo_editor::Tool::Wire(_)));
    let turned = editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Symbol(coil)]);
    let after = doc.project().symbol(coil).unwrap().placement;
    assert!(turned && before.rotation != after.rotation);
    assert!(matches!(editor.tool(), novo_editor::Tool::Select));
}

#[test]
fn an_earth_placed_with_the_tool_and_wired_by_clicks_gives_the_net_pe() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    editor.begin_place("iec/earth/earth", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let earth = symbol_at(&doc, page, p(40.0, 120.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, earth, "1");
    click_pin(&mut editor, &mut doc, page, coil, "A2");
    editor.leave_tool();
    let net = doc.project().netlist();
    let potential = net
        .potential_of(pin(&doc, coil, "A2"))
        .expect("a potential");
    assert_eq!(doc.project().potential(potential).unwrap().name, "PE");
}
