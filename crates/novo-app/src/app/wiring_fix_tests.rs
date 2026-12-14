//! Wiring and terminal fixes found by the feature tests, through the window.

use eframe::egui;
use novo_core::{DeviceTag, Pin, Placement, Point, SymbolId, SymbolRole};

use super::gate1_tests::Drive;
use crate::actions::Action;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    (dir, d)
}

/// One terminal -X2:1 drawn on the first page.
fn lone_terminal(d: &mut Drive) -> (SymbolId, novo_core::TerminalId) {
    let page = d.doc().project().pages().next().unwrap().id;
    let ((symbol, terminal), _) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("terminal", |tx| {
            let x2 = tx.add_terminal_strip(DeviceTag::parse("-X2")?)?;
            let t = tx.add_terminal(x2, "1")?;
            let s = tx.place_symbol(
                page,
                "iec/terminals/end_bracket",
                Placement::at(Point::new(100.0, 100.0)),
                vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                SymbolRole::Terminal { terminals: vec![t] },
            )?;
            Ok((s, t))
        })
        .unwrap();
    (symbol, terminal)
}

fn strip_tag(d: &Drive, terminal: novo_core::TerminalId) -> String {
    let project = d.doc().project();
    let strip = project.terminal(terminal).unwrap().strip;
    project.device(strip).unwrap().tag.to_string()
}

#[test]
fn the_strip_arrow_keys_keep_working_press_after_press() {
    let (_dir, mut d) = drive();
    let (symbol, terminal) = lone_terminal(&mut d);
    d.select(symbol);
    assert_eq!(strip_tag(&d, terminal), "-X2");
    d.key(egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(strip_tag(&d, terminal), "-X3");
    assert_eq!(
        d.app.messages().last().map(|m| m.text.as_str()),
        Some("Moved 1 terminal to strip -X3"),
        "a move says where the terminal went"
    );
    d.key(egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(strip_tag(&d, terminal), "-X4");
    d.key(egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(strip_tag(&d, terminal), "-X3");
    d.key(egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(strip_tag(&d, terminal), "-X2");
    // Down to the lowest strip, then once more: the one genuine "nothing
    // below" case says so (other refusals keep their own reason).
    d.key(egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(strip_tag(&d, terminal), "-X1");
    assert!(!novo_terminals::has_lower_strip(
        d.doc().project(),
        &[terminal]
    ));
    d.key(egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(
        d.app.messages().last().map(|m| m.text.as_str()),
        Some("Already on the lowest strip number")
    );
    assert!(!novo_terminals::has_lower_strip(
        d.doc().project(),
        &[terminal]
    ));
}

#[test]
fn the_strip_arrow_keys_work_on_a_terminal_placed_by_the_editor() {
    let (_dir, mut d) = drive();
    let symbol = d.place("terminal", 100.0, 100.0);
    let terminal = match &d.doc().project().symbol(symbol).unwrap().role {
        SymbolRole::Terminal { terminals } => terminals[0],
        other => panic!("{other:?}"),
    };
    d.select(symbol);
    let first = strip_tag(&d, terminal);
    d.key(egui::Key::ArrowUp, egui::Modifiers::NONE);
    let second = strip_tag(&d, terminal);
    assert_ne!(first, second, "the first press moves it");
    d.key(egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_ne!(
        second,
        strip_tag(&d, terminal),
        "the second press moves it too"
    );
}

#[test]
fn a_placed_circuit_has_numbered_wires() {
    use novo_parts::MacroLibrary;
    use novo_workflow::palette::Target;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.wb.macro_windows.place = super::macros::actions::PlaceWindow::new(Some(
        MacroLibrary::new(dir.path().join("Macros"), "user"),
    ));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .run_target(&ctx, Target::Macro("Motor starter DOL".into()));
    d.frame();
    d.click(Point::new(200.0, 60.0));
    d.frame();
    let wires: Vec<_> = d.doc().project().wires().collect();
    assert!(wires.len() > 3, "the circuit brought wires");
    let unnumbered = wires
        .iter()
        .filter(|w| w.number.as_deref().is_none_or(str::is_empty))
        .count();
    assert_eq!(unnumbered, 0, "every wire has a number");
}

#[test]
fn clicking_a_terminal_opens_its_strip_in_the_drawer() {
    let (_dir, mut d) = drive();
    let (symbol, terminal) = lone_terminal(&mut d);
    assert_eq!(d.app.wb.drawer, None);
    d.select(symbol);
    d.frame();
    assert_eq!(d.app.wb.drawer, Some(super::workbench::Drawer::Terminals));
    let strip = d.doc().project().terminal(terminal).unwrap().strip;
    assert_eq!(d.app.wb.terminal_edit.picked, Some(strip));
    // Closing the drawer sticks while the same terminal stays selected.
    d.app.wb.drawer = None;
    d.frame();
    assert_eq!(d.app.wb.drawer, None);
}
