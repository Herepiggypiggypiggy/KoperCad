use super::*;

#[test]
fn the_missing_data_badge_shows_on_hover_selection_or_the_layer() {
    let id = ItemId::new(ItemKind::Device, 1);
    let mut state = ViewState::default();
    assert!(!badge_shown(&state, id));
    state.hover = Some(id);
    assert!(badge_shown(&state, id));
    state.hover = None;
    state.selection.insert(id);
    assert!(badge_shown(&state, id));
    state.selection.clear();
    state.display.missing_marks = true;
    assert!(badge_shown(&state, id));
}

#[test]
fn a_chip_border_follows_selection_then_hover() {
    let look = crate::look::Look::default();
    let quiet = chip_border(false, false, &look, 1.0);
    let hover = chip_border(false, true, &look, 1.0);
    let selected = chip_border(true, true, &look, 1.0);
    assert_eq!(selected, color3(look.selection.edge, 255), "copper wins");
    assert_eq!(hover, color3(look.hover.edge, 255));
    assert_ne!(quiet, hover);
    assert_ne!(selected, hover);
}
