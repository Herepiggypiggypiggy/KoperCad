//! Dropdown: five or more choices. From eight items up it has a search box
//! and the choices made last come first.

use egui::Ui;

use crate::space;

/// Item count from which the dropdown shows a search box and recent choices.
pub const SEARCH_FROM: usize = 8;
/// How many recent choices are kept on top.
const RECENT: usize = 3;

/// The order the items are listed in: those matching `filter` (case
/// insensitive, anywhere in the text), with the `recent` ones first when
/// there are `SEARCH_FROM` or more items and no filter is typed. A first
/// entry that only asks ("choose...") stays first, above the recent ones.
pub fn dropdown_order(options: &[&str], filter: &str, recent: &[usize]) -> Vec<usize> {
    let needle = filter.trim().to_lowercase();
    let matches = |i: usize| needle.is_empty() || options[i].to_lowercase().contains(&needle);
    let mut order = Vec::with_capacity(options.len());
    if options.len() >= SEARCH_FROM && needle.is_empty() {
        if options[0].ends_with("...") || options[0].ends_with('\u{2026}') {
            order.push(0);
        }
        for &i in recent.iter().take(RECENT) {
            if i < options.len() && !order.contains(&i) {
                order.push(i);
            }
        }
    }
    let rest: Vec<usize> = (0..options.len())
        .filter(|&i| matches(i) && !order.contains(&i))
        .collect();
    order.extend(rest);
    order
}

/// A dropdown over `options` writing the choice to `current`. Returns whether
/// the choice changed.
pub fn dropdown(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    current: &mut usize,
    options: &[&str],
) -> bool {
    dropdown_sized(ui, id, current, options, 160.0).1
}

/// A dropdown over typed choices `(value, label)`; returns whether it changed.
pub fn dropdown_of<T: PartialEq + Clone, S: AsRef<str>>(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    current: &mut T,
    choices: &[(T, S)],
) -> bool {
    dropdown_of_sized(ui, id, current, choices, 160.0)
}

/// [`dropdown_of`] with a chosen width.
pub fn dropdown_of_sized<T: PartialEq + Clone, S: AsRef<str>>(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    current: &mut T,
    choices: &[(T, S)],
    width: f32,
) -> bool {
    let labels: Vec<&str> = choices.iter().map(|c| c.1.as_ref()).collect();
    let mut index = choices.iter().position(|c| c.0 == *current).unwrap_or(0);
    let changed = dropdown_sized(ui, id, &mut index, &labels, width).1;
    if changed && let Some(c) = choices.get(index) {
        *current = c.0.clone();
    }
    changed
}

/// Like [`dropdown`] with a chosen width, also returning the widget response
/// (for tooltips).
pub fn dropdown_sized(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    current: &mut usize,
    options: &[&str],
    width: f32,
) -> (egui::Response, bool) {
    dropdown_box(ui, id, current, options, width, false)
}

/// Like [`dropdown_sized`], but the box stays `width` wide and cuts a longer
/// choice with an ellipsis, so it cannot push the rest of a table row out of
/// view. The open list still shows every choice in full.
pub fn dropdown_clipped(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    current: &mut usize,
    options: &[&str],
    width: f32,
) -> (egui::Response, bool) {
    dropdown_box(ui, id, current, options, width, true)
}

fn dropdown_box(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    current: &mut usize,
    options: &[&str],
    width: f32,
    clip: bool,
) -> (egui::Response, bool) {
    let id = ui.make_persistent_id(id);
    let filter_id = id.with("filter");
    let recent_id = id.with("recent");
    let entries_id = id.with("entries");
    let searchable = options.len() >= SEARCH_FROM;
    let mut changed = false;
    let selected = options.get(*current).copied().unwrap_or("");
    let mut combo = egui::ComboBox::from_id_salt(id)
        .selected_text(selected)
        .width(width);
    if clip {
        combo = combo.truncate();
    }
    let outcome = combo.show_ui(ui, |ui| {
        let mut filter: String = ui.data(|d| d.get_temp(filter_id)).unwrap_or_default();
        let recent: Vec<usize> = ui.data(|d| d.get_temp(recent_id)).unwrap_or_default();
        let mut first_match_entered = false;
        if searchable {
            let edit = ui.add(
                egui::TextEdit::singleline(&mut filter)
                    .hint_text("Search")
                    .desired_width(f32::INFINITY),
            );
            if !edit.has_focus() && filter.is_empty() {
                edit.request_focus();
            }
            first_match_entered =
                edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(space::S);
        }
        let order = dropdown_order(options, &filter, &recent);
        let mut pick = if first_match_entered {
            order.first().copied()
        } else {
            None
        };
        let mut entries = Vec::with_capacity(order.len());
        for &i in &order {
            let entry = ui.selectable_label(i == *current, options[i]);
            entries.push((i, entry.rect));
            if entry.clicked() {
                pick = Some(i);
            }
        }
        ui.data_mut(|d| d.insert_temp(entries_id, entries));
        if order.is_empty() {
            ui.weak("No match");
        }
        if let Some(i) = pick {
            if i != *current {
                *current = i;
                changed = true;
            }
            let mut recent = recent;
            recent.retain(|&r| r != i);
            recent.insert(0, i);
            recent.truncate(RECENT);
            ui.data_mut(|d| d.insert_temp(recent_id, recent));
            filter.clear();
            ui.close();
        }
        ui.data_mut(|d| d.insert_temp(filter_id, filter));
    });
    if outcome.inner.is_none() {
        // Closed: the next opening starts with an empty search.
        ui.data_mut(|d| d.remove::<String>(filter_id));
        ui.data_mut(|d| d.remove::<Vec<(usize, egui::Rect)>>(entries_id));
    }
    (outcome.response, changed)
}

/// Where the entries of an open drop-down list were drawn last frame, by index into its options
/// (empty while it is closed): what a lesson walk needs to click an entry as a person does.
/// `id` is the one given to [`dropdown_sized`].
pub fn dropdown_entry_rects(
    ui: &Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> Vec<(usize, egui::Rect)> {
    let id = ui.make_persistent_id(id).with("entries");
    ui.data(|d| d.get_temp(id)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 10] = [
        "Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliet",
    ];

    #[test]
    fn a_short_list_keeps_its_order_and_ignores_recents() {
        let short = &NAMES[..5];
        assert_eq!(dropdown_order(short, "", &[3, 1]), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_long_list_puts_the_recent_choices_first_without_repeating_them() {
        assert_eq!(
            dropdown_order(&NAMES, "", &[7, 2]),
            vec![7, 2, 0, 1, 3, 4, 5, 6, 8, 9]
        );
    }

    #[test]
    fn at_most_three_recents_and_unknown_ones_are_skipped() {
        let order = dropdown_order(&NAMES, "", &[9, 8, 7, 6, 99]);
        assert_eq!(&order[..3], &[9, 8, 7]);
        assert_eq!(order.len(), NAMES.len());
    }

    #[test]
    fn typing_filters_anywhere_in_the_text_ignoring_case() {
        assert_eq!(dropdown_order(&NAMES, "LT", &[7]), vec![3]);
        assert_eq!(dropdown_order(&NAMES, "o", &[]), vec![1, 4, 5, 6, 7]);
        assert!(dropdown_order(&NAMES, "zzz", &[]).is_empty());
    }

    #[test]
    fn the_dropdown_lays_out_and_keeps_the_choice() {
        let mut current = 4usize;
        super::super::headless(crate::ThemeChoice::Dark, |ui| {
            assert!(!dropdown(ui, "d", &mut current, &NAMES));
        });
        assert_eq!(current, 4);
    }
}

#[cfg(test)]
mod placeholder_tests {
    use super::dropdown_order;

    #[test]
    fn the_asking_entry_stays_above_the_recent_ones() {
        let options = ["choose...", "F1", "F2", "F3", "K1", "M1", "S0", "S1"];
        assert_eq!(
            dropdown_order(&options, "", &[2, 4, 3]),
            [0, 2, 4, 3, 1, 5, 6, 7]
        );
        // Typing still filters it out, and a list without one is unchanged.
        assert_eq!(dropdown_order(&options, "k1", &[2]), [4]);
        let plain = ["F0", "F1", "F2", "F3", "K1", "M1", "S0", "S1"];
        assert_eq!(dropdown_order(&plain, "", &[1])[..2], [1, 0]);
    }
}
