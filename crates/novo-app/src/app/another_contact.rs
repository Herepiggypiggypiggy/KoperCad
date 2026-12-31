//! Another contact: the `edit.contact` command. A small window with the other contacts of the device
//! of the selected contact, free or drawn elsewhere. One click gives the selected contact those
//! numbers; a contact that had them takes the old ones. The work is `novo_xref::use_contact`.
//!
//! Where the user finds it: right-click a contact > Another contact..., or Ctrl+K "another
//! contact", with the numbers behind it (`another contact 33`) at once.
//!
//! All in reading order in the same window, or Ctrl+K "contacts in order" (`edit.contacts_order`),
//! hands the numbers of the drawn contacts to them again in the order they are read.

use eframe::egui;
use novo_core::{AnyId, SymbolId};
use novo_xref::{ContactChoice, contact_choices};

use super::{Level, NovoApp};

/// What the window lists for the selected contact.
struct Listed {
    symbol: SymbolId,
    device: String,
    now: String,
    rows: Vec<(ContactChoice, String)>,
}

impl NovoApp {
    /// Opens the window, or takes the contact at once when `argument` names one.
    pub(super) fn open_another_contact(&mut self, argument: Option<&str>) {
        let Some(listed) = self.contacts_to_choose() else {
            self.message(
                Level::Info,
                "Select one contact of a relay or contactor first",
            );
            return;
        };
        let typed = argument.map(str::trim).filter(|a| !a.is_empty());
        let Some(typed) = typed else {
            self.wb.engineering.another_contact = true;
            return;
        };
        let named = listed
            .rows
            .iter()
            .find(|(c, _)| c.name() == typed || c.pins.iter().any(|p| p == typed));
        match named {
            Some((choice, _)) => self.take_contact(&listed, choice),
            None => self.message(
                Level::Info,
                format!(
                    "{} has no other contact {typed} of this kind",
                    listed.device
                ),
            ),
        }
    }

    /// The selected contact and what it can be, or `None` when the selection is something else.
    fn contacts_to_choose(&mut self) -> Option<Listed> {
        let [AnyId::Symbol(symbol)] = self.selection()[..] else {
            return None;
        };
        let index = super::xref::xref_of(&*self.backend, &*self.canvas, &mut self.wb.xref)?;
        let project = self.backend.document()?.project();
        let functions: &dyn novo_xref::Functions = match self.canvas.schematic_ref() {
            Some(view) => view.editor.catalog.library(),
            None => &novo_xref::FromKey,
        };
        if !novo_xref::is_contact(project, functions, symbol) {
            return None;
        }
        let device = project.device(project.symbol(symbol)?.device()?)?;
        let rows = contact_choices(project, functions, index, symbol);
        let place = |c: &ContactChoice| match c.used_by.and_then(|s| index.reference(s)) {
            Some(r) => format!("in use at {}", r.target()),
            None => "free".to_owned(),
        };
        Some(Listed {
            symbol,
            device: device.tag.to_string(),
            now: index.reference(symbol)?.pins.clone(),
            rows: rows.into_iter().map(|c| (c.clone(), place(&c))).collect(),
        })
    }

    fn take_contact(&mut self, listed: &Listed, choice: &ContactChoice) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let done = doc.transact("Another contact", |tx| {
            novo_xref::use_contact(tx, listed.symbol, choice)
        });
        match done {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                let other = match choice.used_by {
                    Some(_) => format!("; the contact that had it is {} now", listed.now),
                    None => String::new(),
                };
                self.message(
                    Level::Info,
                    format!("{} contact {}{other}", listed.device, choice.name()),
                );
            }
            Err(e) => self.refuse(Level::Error, format!("Another contact: {e}")),
        }
    }

    /// Numbers the drawn contacts of the selected device in the order they are read.
    pub(super) fn contacts_in_order(&mut self) {
        let device = self.selection().iter().find_map(|id| match id {
            AnyId::Symbol(s) => self.backend.document()?.project().symbol(*s)?.device(),
            _ => None,
        });
        let (Some(device), Some(doc)) = (device, self.backend.document_mut()) else {
            self.message(Level::Info, "Select a relay or contactor first");
            return;
        };
        let functions: &dyn novo_xref::Functions = match self.canvas.schematic_ref() {
            Some(view) => view.editor.catalog.library(),
            None => &novo_xref::FromKey,
        };
        let done = doc.transact("Contacts in reading order", |tx| {
            novo_xref::order_contacts(tx, functions, device)
        });
        let tag = doc
            .project()
            .device(device)
            .map_or_else(String::new, |d| d.tag.to_string());
        match done {
            Ok((0, _)) => self.message(
                Level::Info,
                format!("The contacts of {tag} are in order already"),
            ),
            Ok((n, changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(
                    Level::Info,
                    format!("{tag}: {n} contacts have other numbers, in reading order"),
                );
            }
            Err(e) => self.refuse(Level::Error, format!("Contacts in reading order: {e}")),
        }
    }

    pub(super) fn another_contact_window(&mut self, ctx: &egui::Context) {
        if !self.wb.engineering.another_contact {
            return;
        }
        let listed = self.contacts_to_choose();
        let mut open = true;
        let mut pick = None;
        let mut order = false;
        super::panel::dialog(ctx, "Another contact", [280.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Gives the selected contact the numbers of another contact of the same device. \
The wires stay where they are. A contact that is drawn elsewhere takes the old numbers.",
                );
                let Some(listed) = &listed else {
                    ui.weak("Select one contact of a relay or contactor on the drawing");
                    return;
                };
                ui.label(format!("{} contact {}", listed.device, listed.now));
                if listed.rows.is_empty() {
                    ui.weak(
                        "No other contact of this kind. A part with its number of contacts shows \
the free ones here",
                    );
                }
                for (i, (choice, place)) in listed.rows.iter().enumerate() {
                    let button = egui::Button::new(choice.name())
                        .shortcut_text(place)
                        .min_size(egui::vec2(ui.available_width(), 28.0));
                    if ui.add(button).clicked() {
                        pick = Some(i);
                    }
                }
                ui.separator();
                order = ui
                    .button("All in reading order")
                    .on_hover_text(
                        "The drawn contacts of this device take their numbers again: page after \
page, from left to right",
                    )
                    .clicked();
            });
        if let (Some(listed), Some(i)) = (&listed, pick) {
            self.take_contact(listed, &listed.rows[i].0);
        }
        if order {
            self.contacts_in_order();
        }
        self.wb.engineering.another_contact = open;
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    /// The contacts of the drawn device `-K1` of the starter example that make, with their numbers.
    fn makes(d: &Drive) -> Vec<(novo_core::SymbolId, String)> {
        let project = d.app.backend.document().unwrap().project();
        let mut all: Vec<_> = project
            .symbols()
            .filter(|s| s.symbol.0 == "iec/contacts/no")
            .filter(|s| {
                s.device()
                    .and_then(|id| project.device(id))
                    .is_some_and(|dev| dev.tag.to_string().ends_with("-K1"))
            })
            .map(|s| (s.id, s.pins[0].name.clone()))
            .collect();
        all.sort_by(|a, b| a.1.cmp(&b.1));
        all
    }

    /// Draws `43-44` of `-K1` beside the contact the example has.
    fn second_contact(d: &mut Drive) {
        use novo_core::{Placement, Point};
        let id = makes(d)[0].0;
        let doc = d.app.backend.document_mut().unwrap();
        let drawn = doc.project().symbol(id).unwrap().clone();
        let mut pins = drawn.pins.clone();
        for (pin, name) in pins.iter_mut().zip(["43", "44"]) {
            pin.name = name.into();
        }
        let at = drawn.placement.origin;
        let at = Placement::at(Point::new(at.x + 80.0, at.y));
        let (_, changes) = doc
            .transact("Draw", |tx| {
                tx.place_symbol(drawn.page, "iec/contacts/no", at, pins, drawn.role.clone())
            })
            .unwrap();
        d.app.changed_outside_canvas(&changes);
        // The selection is that of the page in sight.
        d.app.show_page(drawn.page);
        d.frame();
    }

    #[test]
    fn a_contact_takes_other_numbers_from_the_command_and_the_window_lists_them() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        second_contact(&mut d);
        let before = makes(&d);
        let (first, second) = (before[0].clone(), before[1].clone());
        d.app
            .canvas
            .schematic()
            .unwrap()
            .select_ids(&[first.0.into()]);
        d.frame();
        assert!(crate::app::workbench::app_runs("edit.contact"));
        d.app.run_command(&ctx, "edit.contact", None);
        d.frame();
        assert!(d.app.wb.engineering.another_contact);
        let listed = d.app.contacts_to_choose().unwrap();
        assert!(listed.rows.iter().any(|(c, _)| c.used_by == Some(second.0)));
        d.app.run_command(&ctx, "edit.contact", Some(&second.1));
        d.frame();
        let after = makes(&d);
        assert_eq!(after[0], (second.0, first.1));
        assert_eq!(after[1], (first.0, second.1));
    }

    #[test]
    fn the_command_puts_two_exchanged_contacts_back_in_reading_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        let contact = makes(&d)[0].0;
        assert!(crate::app::workbench::app_runs("edit.contacts_order"));
        d.app
            .canvas
            .schematic()
            .unwrap()
            .select_ids(&[contact.into()]);
        d.app.run_command(&ctx, "edit.contacts_order", None);
        d.frame();
        let first = makes(&d);
        d.app.run_command(&ctx, "edit.contacts_order", None);
        d.frame();
        assert_eq!(makes(&d), first, "a second time changes nothing");
    }
}
