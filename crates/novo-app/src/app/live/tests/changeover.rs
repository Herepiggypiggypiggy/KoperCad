//! A hand switch with a make and a break contact changes both over: with both closed, a generated
//! pump station read "not available" from the break contact and no pump ever started.

use novo_examples::lineup::PumpStationInput;

use crate::app::gate1_tests::Drive;
use crate::app::live::pole_badges;

/// Clicks a pole of `tag` whose symbol key contains `key`, as a click on its badge does.
fn click(d: &mut Drive, tag: &str, key: &str) {
    let symbol = symbol(d, tag, key);
    d.app.live_pole_clicked(symbol, 0, true);
    for _ in 0..5 {
        d.frame_with(Vec::new());
    }
}

fn symbol(d: &Drive, tag: &str, key: &str) -> novo_core::SymbolId {
    let project = d.app.backend.document().unwrap().project();
    project
        .symbols()
        .find(|s| {
            s.symbol.0.contains(key)
                && s.device()
                    .and_then(|id| project.device(id))
                    .is_some_and(|x| x.tag.to_string() == tag)
        })
        .unwrap_or_else(|| panic!("no {key} of {tag}"))
        .id
}

#[test]
fn a_click_on_a_switch_changes_its_make_and_break_contact_over() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.new_pump_station(&PumpStationInput::default());
    d.frame();
    d.app.toggle_live();
    d.frame();
    let auto = "=PS+CAB-S112";
    let (make, brk) = (symbol(&d, auto, "selector_no"), symbol(&d, auto, "/nc"));
    let closed = |d: &Drive| {
        let poles = &d.app.wb.live.poles;
        (poles.is_closed(make, 0), poles.is_closed(brk, 0))
    };
    assert_eq!(closed(&d), (false, true), "at rest");
    click(&mut d, auto, "selector_no");
    assert_eq!(closed(&d), (true, false), "changed over");
    let project = d.app.backend.document().unwrap().project();
    let page = project.symbol(make).unwrap().page;
    assert!(
        pole_badges(project, page, &d.app.wb.live.poles)
            .iter()
            .filter(|b| b.symbol == make)
            .all(|b| !b.mixed),
        "its contacts are in step"
    );

    // The station's own controller program runs once the person allows it.
    d.app.wb.live.cogs.allow_pending_for_test();
    d.reset_and_start();
    // With the switch right, water in the pit starts the pump.
    for float in ["=PS+FLD-B1", "=PS+FLD-B3", "=PS+FLD-B2"] {
        click(&mut d, float, "float_no");
    }
    let coil = symbol(&d, "=PS+CAB-K11", "/coils/");
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    assert!(
        app.wb
            .live
            .solved(project, 0.1)
            .settled
            .energized
            .contains(&coil),
        "pump 1 runs"
    );

    click(&mut d, auto, "selector_no");
    assert_eq!(closed(&d), (false, true), "back at rest");
}

/// Both contacts of a hand device drawn as `operator` (a make contact) and a break contact, at
/// rest and worked: by a click, by a press that is held and by the release after it.
fn both_contacts_change_over(operator: &str) {
    use novo_core::{Document, Pin, Placement, Point, SymbolRole};
    let mut doc = Document::default();
    let ((make, brk), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let device = tx.add_device(novo_core::DeviceTag::product("S1"), "")?;
            let mut place = |key: &str, x: f64| {
                let id = tx.place_symbol(
                    page,
                    key,
                    Placement::at(Point::new(x, 40.0)),
                    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                    SymbolRole::Device {
                        device,
                        main: x < 60.0,
                    },
                )?;
                tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]])?;
                Ok::<_, novo_core::ModelError>(id)
            };
            Ok((place(operator, 40.0)?, place("iec/contacts/nc", 80.0)?))
        })
        .unwrap();
    let project = doc.project();
    let mut live = crate::app::live::LiveView::default();
    live.reset_poles(project);
    let (rest, worked) = ((false, true), (true, false));
    macro_rules! closed {
        () => {
            (live.poles.is_closed(make, 0), live.poles.is_closed(brk, 0))
        };
    }
    // Either drawing of the device can be the one the pointer is on.
    for hit in [make, brk] {
        assert_eq!(closed!(), rest, "{operator}: at rest");
        live.press(project, hit, 0);
        assert_eq!(closed!(), worked, "{operator}: held");
        live.release(project);
        assert_eq!(closed!(), rest, "{operator}: let go");
        live.flip_together(project, hit, 0);
        assert_eq!(closed!(), worked, "{operator}: clicked");
        live.press(project, hit, 0);
        assert_eq!(closed!(), rest, "{operator}: held from the worked position");
        live.release(project);
        assert_eq!(closed!(), worked, "{operator}: let go again");
        live.flip_together(project, hit, 0);
        assert_eq!(closed!(), rest, "{operator}: clicked back");
    }
}

#[test]
fn a_make_and_a_break_contact_change_over_by_click_and_by_hold() {
    both_contacts_change_over("iec/operators/selector_no");
    both_contacts_change_over("iec/operators/pushbutton_no");
}
