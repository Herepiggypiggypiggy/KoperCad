use super::*;
use crate::app::plc::workbench::Design;
use crate::backend::StorageBackend;
use crate::canvas::PlaceholderCanvas;
use crate::settings::Settings;

fn built() -> (NovoApp, Vec<Module>) {
    let mut app = NovoApp::with_settings(
        Box::new(StorageBackend::default()),
        Box::new(PlaceholderCanvas::default()),
        Settings::default(),
    );
    app.new_plc_station(&Design::preset("Mixing tank").station());
    let list = list(&app);
    (app, list)
}

fn list(app: &NovoApp) -> Vec<Module> {
    let project = app.backend.document().expect("a project").project();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    modules(project, &PlcIndex::build(project, library))
}

#[test]
fn the_rack_lists_every_card_with_its_wired_channels() {
    let (_, list) = built();
    assert_eq!(list.len(), 4);
    assert!(list.iter().all(|m| !m.wired.is_empty()));
    let wired: usize = list.iter().flat_map(|m| &m.wired).filter(|w| **w).count();
    assert_eq!(wired, 17);
}

#[test]
fn moving_a_card_swaps_it_and_stops_at_the_ends() {
    let (mut app, before) = built();
    let first = before[0].device;
    assert!(move_plan(&before, first, false).is_empty());
    let plan = move_plan(&before, first, true);
    assert_eq!(plan.len(), 2);
    let mut state = RackState::default();
    app.plc_rack_edit(Edit::Slots(plan), &mut state);
    let after = list(&app);
    assert_eq!(after[1].device, first);
    assert_eq!(after[1].slot, Some(2));
}

/// A rack with slots 2, 3 and 5: only the two cards that trade places change.
#[test]
fn moving_a_card_leaves_the_other_slots_alone() {
    let (_, mut list) = built();
    list.truncate(3);
    for (m, slot) in list.iter_mut().zip([2, 3, 5]) {
        m.slot = Some(slot);
    }
    let plan = move_plan(&list, list[1].device, true);
    assert_eq!(plan, [(list[1].device, 5), (list[2].device, 3)]);
}

/// Slots 2, 2 and 3: moving may not renumber a card that stays, and two cards in one slot
/// cannot trade places.
#[test]
fn a_double_slot_never_renumbers_a_third_card() {
    let (_, mut list) = built();
    list.truncate(3);
    for (m, slot) in list.iter_mut().zip([2, 2, 3]) {
        m.slot = Some(slot);
    }
    let [first, second, third] = [list[0].device, list[1].device, list[2].device];
    assert!(move_plan(&list, second, false).is_empty());
    assert!(move_plan(&list, first, true).is_empty());
    assert_eq!(move_plan(&list, second, true), [(second, 3), (third, 2)]);
    assert_eq!(move_plan(&list, third, false), [(second, 3), (third, 2)]);
}

#[test]
fn the_open_cards_boxes_follow_what_the_project_holds() {
    let (mut app, before) = built();
    let mut state = RackState::default();
    state.open(&before[0]);
    app.plc_rack_edit(
        Edit::Slots(move_plan(&before, before[0].device, true)),
        &mut state,
    );
    state.follow(&list(&app)[1]);
    assert_eq!(state.slot, "2");
    app.wb.plc.workbench.fill_rack(state);
    app.document_replaced();
    assert!(app.wb.plc.workbench.rack_is_empty());
}

/// Taking the wires off one drawn channel: it is no longer wired, and its card shows the fault.
#[test]
fn a_channel_with_no_wire_is_not_wired_and_marks_its_card() {
    let (mut app, before) = built();
    let card = before[0].device;
    let project = app.backend.document().expect("a project").project();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let symbol = PlcIndex::build(project, library)
        .symbols_of(card)
        .next()
        .expect("a drawn channel");
    let wires: Vec<_> = (0..4)
        .flat_map(|pin| project.wires_at(novo_core::Endpoint::pin(symbol, pin)))
        .collect();
    app.plc_transact("cut", |tx| {
        for wire in &wires {
            tx.remove(*wire)?;
        }
        Ok(())
    });
    let after = &list(&app)[0];
    assert_eq!(after.loose, before[0].loose + 1);
    assert!(after.problem.is_some());
}

#[test]
fn a_start_on_another_cards_bytes_is_refused() {
    let (app, list) = built();
    let project = app.backend.document().expect("a project").project();
    let inputs: Vec<&Module> = list.iter().filter(|m| m.start[0].is_some()).collect();
    assert!(inputs.len() >= 2);
    let taken = inputs[0].start[0].unwrap_or_default().to_string();
    let texts = [taken, String::new()];
    let problem = check_starts(project, inputs[1].device, &texts).unwrap_err();
    assert!(problem.contains("overlap"), "{problem}");
    let free = ["200".to_owned(), String::new()];
    assert_eq!(
        check_starts(project, inputs[1].device, &free).map(|s| s[0]),
        Ok(Some(200))
    );
}

#[test]
fn the_handover_sheets_list_every_wired_channel_and_count_the_spares() {
    let (app, _) = built();
    let project = app.backend.document().expect("a project").project();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let sheets = novo_reports::plc_handover::plc_handover(project, library);
    let titles: Vec<&str> = sheets.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["I/O check", "Cards", "Spare channels"]);
    assert_eq!(sheets[0].row_count(), 17);
    assert_eq!(sheets[1].row_count(), 4);
    let spare: usize = sheets[2].sections[0]
        .text_rows()
        .iter()
        .map(|r| r[4].parse::<usize>().unwrap_or(0))
        .sum();
    assert_eq!(spare, 13);
    assert!(novo_reports::xlsx_bytes(&sheets.iter().collect::<Vec<_>>()).is_ok());
}
