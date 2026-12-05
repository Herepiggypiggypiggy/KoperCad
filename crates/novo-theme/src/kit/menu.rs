//! Menu: real menu rows (icon, label, shortcut), separators, at most twelve
//! rows and then "More". Never a stack of bordered buttons.

use egui::{Response, Ui};

use crate::widgets::menu_item;

/// Most item rows shown before the rest move into "More".
pub const MAX_ROWS: usize = 12;

/// One row of a menu.
#[derive(Clone, Copy, Debug)]
pub enum MenuRow<'a> {
    Item {
        icon: Option<&'a str>,
        label: &'a str,
        shortcut: Option<&'a str>,
        enabled: bool,
    },
    Separator,
}

impl<'a> MenuRow<'a> {
    pub fn item(label: &'a str) -> Self {
        MenuRow::Item {
            icon: None,
            label,
            shortcut: None,
            enabled: true,
        }
    }

    pub fn icon(self, icon: &'a str) -> Self {
        match self {
            MenuRow::Item {
                label,
                shortcut,
                enabled,
                ..
            } => MenuRow::Item {
                icon: Some(icon),
                label,
                shortcut,
                enabled,
            },
            other => other,
        }
    }

    pub fn shortcut(self, shortcut: &'a str) -> Self {
        match self {
            MenuRow::Item {
                icon,
                label,
                enabled,
                ..
            } => MenuRow::Item {
                icon,
                label,
                shortcut: Some(shortcut),
                enabled,
            },
            other => other,
        }
    }

    pub fn disabled(self) -> Self {
        match self {
            MenuRow::Item {
                icon,
                label,
                shortcut,
                ..
            } => MenuRow::Item {
                icon,
                label,
                shortcut,
                enabled: false,
            },
            other => other,
        }
    }

    fn is_item(&self) -> bool {
        matches!(self, MenuRow::Item { .. })
    }
}

/// Index in `rows` where the rows that go into "More" begin, or `rows.len()`
/// when everything fits in [`MAX_ROWS`] item rows.
pub fn overflow_start(rows: &[MenuRow]) -> usize {
    let mut items = 0;
    for (i, row) in rows.iter().enumerate() {
        if row.is_item() {
            if items == MAX_ROWS {
                // A separator right before the first overflow row stays with
                // the visible part's end and is dropped there.
                return i;
            }
            items += 1;
        }
    }
    rows.len()
}

/// Draws the rows in `ui` (the inside of a menu or popup) and returns the
/// index in `rows` of the item that was clicked this frame.
pub fn menu(ui: &mut Ui, rows: &[MenuRow]) -> Option<usize> {
    ui.set_min_width(220.0);
    let split = overflow_start(rows);
    let mut chosen = None;
    draw(ui, rows, 0..split, &mut chosen);
    if split < rows.len() {
        ui.separator();
        ui.menu_button("More", |ui| {
            ui.set_min_width(220.0);
            draw(ui, rows, split..rows.len(), &mut chosen);
        });
    }
    chosen
}

fn draw(ui: &mut Ui, rows: &[MenuRow], range: std::ops::Range<usize>, chosen: &mut Option<usize>) {
    let last_item = rows[range.clone()].iter().rposition(MenuRow::is_item);
    for (offset, row) in rows[range.clone()].iter().enumerate() {
        let index = range.start + offset;
        match row {
            MenuRow::Item {
                icon,
                label,
                shortcut,
                enabled,
            } => {
                if menu_item(ui, *icon, label, *shortcut, *enabled).clicked() {
                    *chosen = Some(index);
                    ui.close();
                }
            }
            // No separator at the very start or after the last item.
            MenuRow::Separator if offset > 0 && last_item.is_some_and(|l| offset < l) => {
                ui.separator();
            }
            MenuRow::Separator => {}
        }
    }
}

/// Opens the menu on a right click on `response`.
pub fn context_menu(response: &Response, rows: &[MenuRow]) -> Option<usize> {
    let mut chosen = None;
    response.context_menu(|ui| chosen = menu(ui, rows));
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(n: usize) -> Vec<MenuRow<'static>> {
        (0..n).map(|_| MenuRow::item("x")).collect()
    }

    #[test]
    fn twelve_items_fit_and_the_thirteenth_goes_to_more() {
        assert_eq!(overflow_start(&rows(0)), 0);
        assert_eq!(overflow_start(&rows(12)), 12);
        assert_eq!(overflow_start(&rows(13)), 12);
        assert_eq!(overflow_start(&rows(26)), 12);
    }

    #[test]
    fn separators_do_not_count_as_rows() {
        let mut r = rows(6);
        r.push(MenuRow::Separator);
        r.extend(rows(6));
        assert_eq!(overflow_start(&r), r.len());
        r.push(MenuRow::Separator);
        r.push(MenuRow::item("13th"));
        assert_eq!(overflow_start(&r), r.len() - 1);
    }

    #[test]
    fn a_26_row_menu_shows_twelve_rows_and_more() {
        let rows = rows(26);
        super::super::headless(crate::ThemeChoice::Dark, |ui| {
            assert_eq!(menu(ui, &rows), None);
        });
    }

    #[test]
    fn the_builders_set_icon_shortcut_and_enabled() {
        match MenuRow::item("Copy")
            .icon("i")
            .shortcut("Ctrl+C")
            .disabled()
        {
            MenuRow::Item {
                icon,
                shortcut,
                enabled,
                ..
            } => {
                assert_eq!(icon, Some("i"));
                assert_eq!(shortcut, Some("Ctrl+C"));
                assert!(!enabled);
            }
            MenuRow::Separator => panic!(),
        }
    }
}
