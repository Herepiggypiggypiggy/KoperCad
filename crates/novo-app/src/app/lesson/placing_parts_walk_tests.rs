//! The lesson "Placing parts fast" walked by real input, step by step, the way a person follows its
//! card: every part must end up in series on the line, and the tool must be back to select when a
//! step is done.
use super::verify_cables_tests::Lv;
use eframe::egui::{Key, Modifiers};

fn type_part(lv: &mut Lv, name: &str) {
    lv.key(Key::Q, Modifiers::NONE);
    lv.d.frame_with(vec![eframe::egui::Event::Text(name.to_owned())]);
    lv.frames(1);
    lv.key(Key::Enter, Modifiers::NONE);
}

fn dump(lv: &Lv) -> String {
    let p = lv.project();
    let mut s = String::new();
    for w in p.wires() {
        s += &format!(
            "{:?}@{:?} -> {:?}@{:?}\n",
            w.from,
            p.endpoint_position(w.from),
            w.to,
            p.endpoint_position(w.to)
        );
    }
    s
}

fn tool_is_select(lv: &mut Lv) -> bool {
    matches!(
        lv.d.app.canvas.schematic().unwrap().editor.tool(),
        novo_editor::Tool::Select
    )
}

#[test]
fn walking_placing_parts_by_real_input() {
    let mut lv = Lv::start("placing-parts");
    // The parts go under each other; the wires are drawn with the drops.
    for (name, x, y) in [
        ("mcb", 80.0, 40.0),
        ("pb", 80.0, 72.0),
        ("coil", 80.0, 104.0),
    ] {
        type_part(&mut lv, name);
        lv.click_world(x, y);
        lv.key(Key::Escape, Modifiers::NONE);
        assert!(tool_is_select(&mut lv), "after {name}\n{}", dump(&lv));
    }
    assert_eq!(lv.project().wires().count(), 4, "{}", dump(&lv));
    // Step 7: a spare, turned a quarter, to the right.
    type_part(&mut lv, "pb");
    lv.key(Key::R, Modifiers::NONE);
    lv.click_world(130.0, 72.0);
    lv.key(Key::Escape, Modifiers::NONE);
    assert!(tool_is_select(&mut lv), "after the spare\n{}", dump(&lv));
    // Step 8: undo takes it away.
    lv.key(Key::Z, Modifiers::CTRL);
    assert!(tool_is_select(&mut lv), "after undo");
    // Step 9: a click where the card points selects the button.
    let target = novo_learn::Target {
        at: Some(novo_learn::lesson::At {
            device: Some("-S1".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let spot =
        lv.d.app
            .learn_canvas_spot(&target)
            .expect("the card points at -S1");
    lv.click_world(
        (spot.min.0 + spot.max.0) / 2.0,
        (spot.min.1 + spot.max.1) / 2.0,
    );
    assert!(tool_is_select(&mut lv), "after the click\n{}", dump(&lv));
    assert_eq!(
        lv.project().wires().count(),
        4,
        "no stray wire\n{}",
        dump(&lv)
    );
    let s1 = lv.symbol_of("-S1");
    let sel =
        lv.d.app
            .canvas
            .schematic()
            .unwrap()
            .canvas
            .selection
            .clone();
    assert!(
        sel.contains(novo_canvas::model::item_id(novo_core::AnyId::Symbol(s1))),
        "the click selects -S1"
    );
}

/// Guard (fails on main): the button dropped right under the breaker, on the breaker's output pin,
/// must interrupt the line, not sit beside a wire that runs straight on past it.
#[test]
fn a_button_dropped_on_the_breaker_output_interrupts_the_line() {
    let mut lv = Lv::start("placing-parts");
    for (name, x, y) in [
        ("mcb", 80.0, 40.0),
        ("pb", 80.0, 56.0),
        ("coil", 80.0, 104.0),
    ] {
        type_part(&mut lv, name);
        lv.click_world(x, y);
        lv.key(Key::Escape, Modifiers::NONE);
    }
    let p = lv.project();
    let pin = |tag: &str, name: &str| {
        let r = novo_learn::check::pins_named(p, &format!("{tag}:{name}"))[0];
        novo_core::Endpoint::pin(r.symbol, r.pin)
    };
    let nets = p.netlist();
    let (f_out, s_top, s_bottom) = (pin("-F1", "2"), pin("-S1", "13"), pin("-S1", "14"));
    assert!(nets.connected(f_out, s_top), "{}", dump(&lv));
    assert!(
        !nets.connected(f_out, s_bottom),
        "a wire runs past the button and shorts it:\n{}",
        dump(&lv)
    );
}
