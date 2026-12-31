//! The lines of a floor plan drawn with the cable tool: how many clicks each
//! takes, and what the status bar says on the way.

use novo_core::{Document, PageId, Point};
use novo_editor::Editor;
use novo_editor::tool::LineKind;

const TOL: f64 = 1.5;

fn setup(kind: LineKind) -> (Document, PageId, Editor) {
    let mut doc = Document::default();
    let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    let mut editor = Editor::default();
    editor.route_lines = true;
    editor.begin_plan_line(kind);
    (doc, page, editor)
}

#[test]
fn baths_showers_scale_and_corners_finish_on_their_own_count() {
    for (kind, clicks, first, then) in [
        (
            LineKind::Tray,
            2,
            "Bath or tray: click one corner",
            "Click the opposite corner · Esc cancels",
        ),
        (
            LineKind::OpenShower,
            1,
            "Open shower: click where the water comes out",
            "",
        ),
        (
            LineKind::Calibrate,
            2,
            "Set scale: click one end of a length you know",
            "Click the other end · Esc cancels",
        ),
        (
            LineKind::MoveCorner,
            2,
            "Move a corner: click the corner of a route or wall",
            "Click where the corner goes · Esc cancels",
        ),
    ] {
        let (mut doc, page, mut editor) = setup(kind);
        assert_eq!(editor.status(&doc, page), first, "{kind:?}");
        for n in 0..clicks {
            assert_eq!(editor.take_route_request(), None, "{kind:?}");
            let at = Point::new(10.0 + 20.0 * n as f64, 10.0);
            editor.click(&mut doc, page, at, TOL);
            if n + 1 < clicks {
                assert_eq!(editor.status(&doc, page), then, "{kind:?}");
            }
        }
        let got = editor.take_route_request().map(|(k, p)| (k, p.len()));
        assert_eq!(got, Some((kind, clicks)));
    }
}

#[test]
fn walls_rooms_and_routes_wait_for_enter() {
    for kind in [LineKind::Wall, LineKind::Room, LineKind::Cable] {
        let (mut doc, page, mut editor) = setup(kind);
        for x in [10.0, 30.0, 50.0] {
            editor.click(&mut doc, page, Point::new(x, 10.0), TOL);
        }
        assert_eq!(editor.take_route_request(), None, "{kind:?}");
        // Clicking the last corner again finishes.
        editor.click(&mut doc, page, Point::new(50.0, 10.0), TOL);
        assert_eq!(
            editor.take_route_request().map(|r| r.1.len()),
            Some(3),
            "{kind:?}"
        );
    }
}

#[test]
fn one_corner_is_no_wall() {
    let (mut doc, page, mut editor) = setup(LineKind::Wall);
    let at = Point::new(10.0, 10.0);
    editor.click(&mut doc, page, at, TOL);
    editor.click(&mut doc, page, at, TOL);
    assert_eq!(editor.take_route_request(), None);
    // Two corners are enough.
    let (mut doc, page, mut editor) = setup(LineKind::Wall);
    let end = Point::new(30.0, 10.0);
    editor.click(&mut doc, page, at, TOL);
    editor.click(&mut doc, page, end, TOL);
    editor.click(&mut doc, page, end, TOL);
    assert_eq!(editor.take_route_request().map(|r| r.1.len()), Some(2));
}

#[test]
fn set_scale_keeps_the_clicked_places_and_other_lines_stay_on_the_grid() {
    // A 0.9 m door at 1:50 is 18 mm of page: neither end is on the 4 mm grid.
    let ends = [Point::new(134.0, 42.0), Point::new(134.0, 60.0)];
    for (kind, kept) in [
        (LineKind::Calibrate, ends),
        (
            LineKind::Tray,
            [Point::new(136.0, 44.0), Point::new(136.0, 60.0)],
        ),
    ] {
        let (mut doc, page, mut editor) = setup(kind);
        for at in ends {
            editor.click(&mut doc, page, at, TOL);
        }
        let points = editor.take_route_request().map(|r| r.1);
        assert_eq!(points, Some(kept.to_vec()), "{kind:?}");
    }
}
