//! A new potential feed takes the potential of what it is attached to and
//! never joins an unrelated conductor by its default name (cooling tower
//! report, finding 2). Driven through the editor, so the feed is placed,
//! wired by the facing-pin rule and renamed the way a person would see it.

use novo_core::{
    Document, Endpoint, PageId, Placement, Point, Potential, PotentialId, PotentialKind, Rotation,
    SymbolId, SymbolRole, Value,
};
use novo_editor::Editor;
use novo_editor::EditorKey;
use novo_editor::edit::{self, PlaceOptions};
use novo_editor::potential::{
    FEED_PE_SYMBOL, FEED_SYMBOL, FeedSymbols, PotentialSpec, renumber_feeds, set_feed_potential,
};
use novo_editor::tool::ConnectMode;

const TOL: f64 = 1.5;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn setup() -> (Document, PageId, Editor) {
    let mut doc = Document::default();
    let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    let mut editor = Editor::default();
    editor.set_connect_mode(ConnectMode::Draw);
    (doc, page, editor)
}

fn place(doc: &mut Document, page: PageId, key: &str, at: Point, turned: bool) -> SymbolId {
    let lib = novo_symbols::Library::builtin().unwrap();
    let sym = lib.get(key).unwrap_or_else(|| panic!("{key}")).clone();
    let placement = Placement {
        origin: at,
        rotation: if turned { Rotation::R180 } else { Rotation::R0 },
        mirrored: false,
    };
    doc.transact("place", |tx| {
        edit::place(tx, page, &sym, placement, &PlaceOptions::new())
    })
    .unwrap()
    .0
}

fn pin_pos(doc: &Document, sym: SymbolId, name: &str) -> Point {
    let s = doc.project().symbol(sym).unwrap();
    doc.project()
        .endpoint_position(Endpoint::pin(sym, s.pin_index(name).unwrap()))
        .unwrap()
}

/// Places an explicit-potential feed (the way "Declare source" does).
fn declared_feed(
    doc: &mut Document,
    page: PageId,
    at: Point,
    name: &str,
    kind: PotentialKind,
    volts: Option<f64>,
) -> SymbolId {
    let lib = novo_symbols::Library::builtin().unwrap();
    let sym = lib.get(FEED_SYMBOL).unwrap().clone();
    doc.transact("declare", |tx| {
        let potential = edit::find_or_add_potential(tx, name, kind, volts)?;
        let options = PlaceOptions {
            potential: Some(potential),
            ..PlaceOptions::new()
        };
        edit::place(tx, page, &sym, Placement::at(at), &options)
    })
    .unwrap()
    .0
}

fn carried(doc: &Document, feed: SymbolId) -> (String, PotentialKind) {
    let SymbolRole::PotentialFeed { potential } = doc.project().symbol(feed).unwrap().role else {
        panic!("not a feed")
    };
    let pot = doc.project().potential(potential).unwrap();
    (pot.name.clone(), pot.kind)
}

fn names(doc: &Document) -> Vec<String> {
    let mut n: Vec<String> = doc.project().potentials().map(|p| p.name.clone()).collect();
    n.sort();
    n
}

/// A feed standing under `pin` of `sym`, its own pin `gap` mm below it and
/// pointing up, placed with the editor (so the facing-pin rule draws the
/// wire). With `gap` 0 the two pins coincide.
fn feed_under(
    doc: &mut Document,
    editor: &mut Editor,
    page: PageId,
    sym: SymbolId,
    pin: &str,
    gap: f64,
) -> SymbolId {
    let at = pin_pos(doc, sym, pin);
    editor.begin_place(FEED_SYMBOL, None);
    assert!(editor.key(doc, EditorKey::Rotate, &[]));
    assert!(editor.key(doc, EditorKey::Rotate, &[]));
    editor.click(doc, page, p(at.x, at.y + gap + 8.0), TOL);
    editor.leave_tool();
    doc.project()
        .symbols()
        .filter(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
        .map(|s| s.id)
        .max()
        .expect("the feed was placed")
}

fn joined(doc: &Document, a: SymbolId, b: SymbolId, pin: &str) -> bool {
    let s = doc.project().symbol(b).unwrap();
    doc.project().netlist().connected(
        Endpoint::pin(a, 0),
        Endpoint::pin(b, s.pin_index(pin).unwrap()),
    )
}

#[test]
fn a_feed_under_a_24_volt_coil_is_0v_not_the_next_line() {
    let (mut doc, page, mut editor) = setup();
    let coil = place(&mut doc, page, "iec/coils/contactor", p(80.0, 80.0), false);
    let a1 = pin_pos(&doc, coil, "A1");
    declared_feed(
        &mut doc,
        page,
        p(a1.x, a1.y - 8.0),
        "24V",
        PotentialKind::DcPositive,
        Some(24.0),
    );
    // Mains is drawn elsewhere on the page: L1 is taken.
    declared_feed(
        &mut doc,
        page,
        p(0.0, 0.0),
        "L1",
        PotentialKind::Line,
        Some(400.0),
    );
    let feed = feed_under(&mut doc, &mut editor, page, coil, "A2", 16.0);
    assert!(joined(&doc, feed, coil, "A2"));
    assert_eq!(
        carried(&doc, feed),
        ("0V".to_owned(), PotentialKind::DcNegative)
    );
    // The name it was given first is gone again.
    assert_eq!(names(&doc), ["0V", "24V", "L1"]);
}

#[test]
fn a_feed_under_a_coil_on_a_line_is_the_neutral() {
    let (mut doc, page, mut editor) = setup();
    let coil = place(&mut doc, page, "iec/coils/contactor", p(80.0, 80.0), false);
    let a1 = pin_pos(&doc, coil, "A1");
    declared_feed(
        &mut doc,
        page,
        p(a1.x, a1.y - 8.0),
        "L",
        PotentialKind::Line,
        Some(230.0),
    );
    let feed = feed_under(&mut doc, &mut editor, page, coil, "A2", 16.0);
    assert_eq!(
        carried(&doc, feed),
        ("N".to_owned(), PotentialKind::Neutral)
    );
    assert_eq!(names(&doc), ["L", "N"]);
}

#[test]
fn a_feed_touching_a_pin_is_resolved_too() {
    let (mut doc, page, mut editor) = setup();
    let coil = place(&mut doc, page, "iec/coils/contactor", p(80.0, 80.0), false);
    let feed = feed_under(&mut doc, &mut editor, page, coil, "A2", 0.0);
    assert!(joined(&doc, feed, coil, "A2"), "touching pins join");
    assert_eq!(carried(&doc, feed).1, PotentialKind::Neutral);
}

#[test]
fn a_feed_on_a_pe_pin_is_pe_and_drawn_as_earth() {
    let (mut doc, page, mut editor) = setup();
    declared_feed(
        &mut doc,
        page,
        p(0.0, 0.0),
        "L1",
        PotentialKind::Line,
        Some(400.0),
    );
    let drive = place(
        &mut doc,
        page,
        "iec/drives/frequency_converter",
        p(80.0, 40.0),
        false,
    );
    let feed = feed_under(&mut doc, &mut editor, page, drive, "PE", 0.0);
    // Pins at the same place may need the dust to settle: join by drawing.
    assert_eq!(
        carried(&doc, feed),
        ("PE".to_owned(), PotentialKind::ProtectiveEarth)
    );
    assert_eq!(
        doc.project().symbol(feed).unwrap().symbol.0,
        FEED_PE_SYMBOL,
        "an earth feed is drawn with the earth symbol"
    );
    // The drive's own output potentials (`U`, `V`, `W`) are declared at the source.
    assert_eq!(names(&doc), ["L1", "PE", "U", "V", "W"]);
}

#[test]
fn a_feed_on_a_net_that_carries_a_potential_takes_it() {
    let (mut doc, page, _) = setup();
    declared_feed(
        &mut doc,
        page,
        p(0.0, 0.0),
        "L1",
        PotentialKind::Line,
        Some(400.0),
    );
    let top = declared_feed(
        &mut doc,
        page,
        p(40.0, 0.0),
        "L2",
        PotentialKind::Line,
        Some(400.0),
    );
    let lamp = place(&mut doc, page, "iec/signalling/lamp", p(40.0, 80.0), false);
    let from = Endpoint::pin(top, 0);
    let x1 = pin_pos(&doc, lamp, "X1");
    let to = Endpoint::pin(
        lamp,
        doc.project().symbol(lamp).unwrap().pin_index("X1").unwrap(),
    );
    doc.transact("wire", |tx| tx.connect(from, to)).unwrap();
    // A new feed dropped on the middle of that wire is on the same conductor.
    let mid = (8.0 + x1.y) / 2.0;
    let mid = (mid / 4.0).round() * 4.0;
    let feed = place(&mut doc, page, FEED_SYMBOL, p(x1.x, mid - 8.0), false);
    assert_eq!(carried(&doc, feed).0, "L2");
    assert_eq!(names(&doc), ["L1", "L2"]);
}

#[test]
fn a_feed_attached_to_nothing_gets_a_name_no_potential_has() {
    let (mut doc, page, _) = setup();
    for (i, n) in ["L1", "L2", "L3"].iter().enumerate() {
        declared_feed(
            &mut doc,
            page,
            p(40.0 * i as f64, 0.0),
            n,
            PotentialKind::Line,
            Some(400.0),
        );
    }
    let other = doc.transact("page", |tx| tx.add_page("2")).unwrap().0;
    // Page 2 has no feeds, but L1 is the mains conductor of page 1.
    let lib = novo_symbols::Library::builtin().unwrap();
    let sym = lib.get(FEED_SYMBOL).unwrap().clone();
    let feed = doc
        .transact("feed", |tx| {
            edit::place(
                tx,
                other,
                &sym,
                Placement::at(p(0.0, 0.0)),
                &PlaceOptions::new(),
            )
        })
        .unwrap()
        .0;
    assert_eq!(carried(&doc, feed).0, "L4");
}

#[test]
fn a_supply_output_gets_24v_and_0v() {
    let (mut doc, page, mut editor) = setup();
    let psu = place(
        &mut doc,
        page,
        "iec/supplies/power_supply_dc",
        p(80.0, 40.0),
        false,
    );
    let plus = feed_under(&mut doc, &mut editor, page, psu, "L+", 16.0);
    let zero = feed_under(&mut doc, &mut editor, page, psu, "L-", 16.0);
    // The supply names its outputs after the device and the functional pin
    // (-T1:L+); a feed drawn there takes that net.
    let (name, kind) = carried(&doc, plus);
    assert!(name.ends_with(":L+") && name.starts_with('-'), "{name}");
    assert_eq!(kind, PotentialKind::DcPositive);
    let (name, kind) = carried(&doc, zero);
    assert!(name.ends_with(":L-") && name.starts_with('-'), "{name}");
    assert_eq!(kind, PotentialKind::DcNegative);
}

#[test]
fn a_name_a_person_gave_is_never_changed_by_the_attachment() {
    let (mut doc, page, _) = setup();
    let coil = place(&mut doc, page, "iec/coils/contactor", p(80.0, 80.0), false);
    let feed = place(&mut doc, page, FEED_SYMBOL, p(240.0, 240.0), true);
    assert!(!joined(&doc, feed, coil, "A2"), "far away: still alone");
    assert!(carried(&doc, feed).0.starts_with('L'));
    // The person names it L2 by hand.
    doc.transact("rename", |tx| {
        edit::rename_label(tx, feed, "L2").map_err(|reason| novo_core::ModelError::Refused {
            what: "rename".into(),
            reason,
        })
    })
    .unwrap();
    // Moving it onto the coil afterwards does not turn it into a neutral.
    let (a2, now) = (pin_pos(&doc, coil, "A2"), pin_pos(&doc, feed, "1"));
    doc.transact("move", |tx| {
        edit::transform(
            tx,
            &[novo_core::AnyId::Symbol(feed)],
            edit::Transform::Move(p(a2.x - now.x, a2.y - now.y)),
        )?;
        edit::settle(tx, &[feed])
    })
    .unwrap();
    assert!(joined(&doc, feed, coil, "A2"));
    assert_eq!(carried(&doc, feed).0, "L2");
}

/// The same move of a feed nobody named: it becomes what it lands on.
#[test]
fn moving_a_provisional_feed_onto_a_coil_return_resolves_it() {
    let (mut doc, page, _) = setup();
    let coil = place(&mut doc, page, "iec/coils/contactor", p(80.0, 80.0), false);
    let feed = place(&mut doc, page, FEED_SYMBOL, p(240.0, 240.0), true);
    assert_eq!(carried(&doc, feed).0, "L1");
    let (a2, now) = (pin_pos(&doc, coil, "A2"), pin_pos(&doc, feed, "1"));
    doc.transact("move", |tx| {
        edit::transform(
            tx,
            &[novo_core::AnyId::Symbol(feed)],
            edit::Transform::Move(p(a2.x - now.x, a2.y - now.y)),
        )?;
        edit::settle(tx, &[feed])
    })
    .unwrap();
    assert_eq!(
        carried(&doc, feed),
        ("N".to_owned(), PotentialKind::Neutral)
    );
    assert_eq!(names(&doc), ["N"]);
}

/// Finding 12: a feed dropped exactly on a pin that already has a wire
/// stayed "not connected" until it was dragged away and back.
#[test]
fn a_feed_on_a_pin_that_is_already_wired_joins_it() {
    let (mut doc, page, mut editor) = setup();
    let lamp = place(&mut doc, page, "iec/signalling/lamp", p(80.0, 80.0), false);
    let x1 = pin_pos(&doc, lamp, "X1");
    let end = doc
        .transact("end", |tx| tx.add_junction(page, p(x1.x, x1.y - 40.0)))
        .unwrap()
        .0;
    let pin = doc.project().symbol(lamp).unwrap().pin_index("X1").unwrap();
    doc.transact("wire", |tx| {
        tx.connect(Endpoint::pin(lamp, pin), Endpoint::junction(end))
    })
    .unwrap();
    let feed = place(&mut doc, page, FEED_SYMBOL, p(x1.x, x1.y - 8.0), false);
    let _ = &mut editor;
    assert!(joined(&doc, feed, lamp, "X1"));
}

/// A potential reaches the other side of a contactor pole without being
/// that conductor's own: a new line feed there must not take its name, or
/// feeding a reversing starter phase by phase renames one phase to another.
#[test]
fn a_new_feed_does_not_take_a_line_name_from_across_a_switched_pole() {
    let (mut doc, page, mut editor) = setup();
    let k = place(
        &mut doc,
        page,
        "iec/contactors/main_3p",
        p(80.0, 80.0),
        false,
    );
    let top = pin_pos(&doc, k, "5");
    declared_feed(
        &mut doc,
        page,
        p(top.x, top.y - 8.0),
        "L3",
        PotentialKind::Line,
        Some(400.0),
    );
    let feed = feed_under(&mut doc, &mut editor, page, k, "6", 16.0);
    assert!(joined(&doc, feed, k, "6"));
    let (name, kind) = carried(&doc, feed);
    assert_eq!(kind, PotentialKind::Line);
    assert_ne!(name, "L3");
}

/// A feed renamed to a usual name takes its kind: N is a neutral, so a coil
/// returned to it can pull in.
#[test]
fn a_feed_renamed_n_is_a_neutral() {
    let (mut doc, page, _) = setup();
    let feed = place(&mut doc, page, FEED_SYMBOL, p(240.0, 240.0), true);
    assert_eq!(carried(&doc, feed).1, PotentialKind::Line);
    doc.transact("rename", |tx| {
        edit::rename_label(tx, feed, "N").map_err(|reason| novo_core::ModelError::Refused {
            what: "rename".into(),
            reason,
        })
    })
    .unwrap();
    assert_eq!(
        carried(&doc, feed),
        ("N".to_owned(), PotentialKind::Neutral)
    );
}

// "Same conductor as" holds the id of a potential; whatever renames feeds moves it along.

/// The potential named `name`, made when missing.
fn line(doc: &mut Document, name: &str) -> PotentialId {
    doc.transact("name", |tx| {
        edit::find_or_add_potential(tx, name, PotentialKind::Line, None)
    })
    .unwrap()
    .0
}

fn state(doc: &mut Document, name: &str, earlier: &str) {
    let (id, earlier) = (line(doc, name), line(doc, earlier));
    doc.transact("state", |tx| {
        tx.update::<Potential>(id, |p| {
            let earlier = Value::Int(i64::try_from(earlier.raw()).unwrap());
            p.properties.insert("continues".to_owned(), earlier);
        })
    })
    .unwrap();
}

/// What the potential named `name` states it continues, by name.
fn stated(doc: &Document, name: &str) -> Option<String> {
    let project = doc.project();
    let potential = project.potentials().find(|p| p.name == name)?;
    let earlier = novo_editor::clash::stated(potential)?;
    Some(
        project
            .potential(earlier)
            .expect("points at a potential")
            .name
            .clone(),
    )
}

fn rails(names: &[&str]) -> (Document, Vec<SymbolId>) {
    let (mut doc, page, _) = setup();
    let feeds = names
        .iter()
        .zip(0u32..)
        .map(|(name, n)| {
            let at = p(40.0 * f64::from(n), 40.0);
            declared_feed(&mut doc, page, at, name, PotentialKind::Line, None)
        })
        .collect();
    (doc, feeds)
}

fn retype(doc: &mut Document, feed: SymbolId, name: &str) {
    doc.transact("rename", |tx| {
        edit::rename_label(tx, feed, name).map_err(|reason| novo_core::ModelError::Refused {
            what: "rename".into(),
            reason,
        })
    })
    .unwrap();
}

fn give(doc: &mut Document, feeds: &[SymbolId], name: &str) {
    let spec = PotentialSpec::new(name, PotentialKind::Line, None);
    doc.transact("set", |tx| {
        set_feed_potential(tx, feeds, &spec, &FeedSymbols::default())
    })
    .unwrap();
}

#[test]
fn a_renamed_rail_keeps_its_statement_and_its_followers() {
    let (mut doc, feeds) = rails(&["MB1", "MA1"]);
    state(&mut doc, "MB1", "MA1");
    retype(&mut doc, feeds[0], "MB9");
    assert_eq!(stated(&doc, "MB9").as_deref(), Some("MA1"));
    retype(&mut doc, feeds[1], "MA9");
    assert_eq!(stated(&doc, "MB9").as_deref(), Some("MA9"));
}

#[test]
fn a_rail_on_two_feeds_renamed_one_at_a_time_moves_with_the_last_one() {
    let (mut doc, feeds) = rails(&["MB1", "MB1", "MA1", "MA1", "MC1"]);
    state(&mut doc, "MB1", "MA1");
    state(&mut doc, "MC1", "MA1");
    retype(&mut doc, feeds[2], "MA9");
    assert_eq!(
        stated(&doc, "MB1").as_deref(),
        Some("MA1"),
        "MA1 still on a feed"
    );
    retype(&mut doc, feeds[3], "MA9");
    assert_eq!(stated(&doc, "MB1").as_deref(), Some("MA9"));
    assert_eq!(stated(&doc, "MC1").as_deref(), Some("MA9"));
    retype(&mut doc, feeds[0], "MB9");
    retype(&mut doc, feeds[1], "MB9");
    assert_eq!(stated(&doc, "MB9").as_deref(), Some("MA9"));
}

#[test]
fn renaming_to_a_name_that_exists_moves_the_followers_and_keeps_its_statement() {
    let (mut doc, feeds) = rails(&["MA1", "X", "MB1"]);
    state(&mut doc, "MB1", "MA1");
    retype(&mut doc, feeds[0], "X");
    assert_eq!(stated(&doc, "MB1").as_deref(), Some("X"));
    assert_eq!(stated(&doc, "X"), None);
    state(&mut doc, "X", "Y");
    retype(&mut doc, feeds[2], "X");
    assert_eq!(stated(&doc, "X").as_deref(), Some("Y"), "its own stays");
}

#[test]
fn set_potential_on_all_feeds_of_a_rail_moves_the_statements() {
    let (mut doc, feeds) = rails(&["MA1", "MA1", "MB1"]);
    state(&mut doc, "MB1", "MA1");
    give(&mut doc, &feeds[..2], "MA9");
    assert_eq!(stated(&doc, "MB1").as_deref(), Some("MA9"));
}

#[test]
fn a_rail_split_over_two_names_moves_nothing() {
    let (mut doc, feeds) = rails(&["MA1", "MA1", "MB1"]);
    state(&mut doc, "MB1", "MA1");
    give(&mut doc, &feeds[..1], "MA8");
    assert_eq!(stated(&doc, "MB1").as_deref(), Some("MA1"));
    assert_eq!(stated(&doc, "MA8"), None);
}

#[test]
fn number_automatically_takes_statements_with_the_conductors_when_names_swap() {
    // Left to right L2, L1, MB1 (not a phase number to begin with).
    let (mut doc, feeds) = rails(&["L2", "L1", "MB1"]);
    state(&mut doc, "MB1", "L2");
    doc.transact("number", |tx| renumber_feeds(tx, &feeds[..2]))
        .unwrap();
    // The conductor that was L2 is now L1.
    assert_eq!(stated(&doc, "MB1").as_deref(), Some("L1"));
}

#[test]
fn a_merge_moves_the_followers() {
    let (mut doc, _) = rails(&["MA1", "X", "MB1"]);
    state(&mut doc, "MB1", "MA1");
    let (from, into) = (line(&mut doc, "MA1"), line(&mut doc, "X"));
    doc.transact("merge", |tx| {
        novo_editor::clash::merge_potential(tx, from, into)
    })
    .unwrap();
    assert_eq!(stated(&doc, "MB1").as_deref(), Some("X"));
}

#[test]
fn a_provisional_name_that_gives_way_takes_its_followers_along() {
    let (mut doc, page, _) = setup();
    let coil = place(&mut doc, page, "iec/coils/contactor", p(80.0, 80.0), false);
    let feed = place(&mut doc, page, FEED_SYMBOL, p(240.0, 240.0), true);
    state(&mut doc, "MB1", "L1");
    let (a2, now) = (pin_pos(&doc, coil, "A2"), pin_pos(&doc, feed, "1"));
    doc.transact("move", |tx| {
        edit::transform(
            tx,
            &[novo_core::AnyId::Symbol(feed)],
            edit::Transform::Move(p(a2.x - now.x, a2.y - now.y)),
        )?;
        edit::settle(tx, &[feed])
    })
    .unwrap();
    let new = carried(&doc, feed).0;
    assert_ne!(new, "L1");
    assert_eq!(stated(&doc, "MB1"), Some(new));
}
