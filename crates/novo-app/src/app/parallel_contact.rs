//! A contact in parallel: the `edit.parallel` command. Beside the selected contact or button comes a
//! contact of a relay, wired to the lines above and below it: the seal-in contact of a start button
//! in one step. The work is `novo_editor::parallel`.
//!
//! Where the user finds it: right-click a contact or button > Arrange > Contact in parallel..., or
//! Ctrl+K "contact in parallel", with the relay behind it (`contact in parallel K1`) at once.

use eframe::egui;
use novo_core::{AnyId, DeviceTag, SymbolId};
use novo_editor::parallel;

use super::{Level, NovoApp};

/// The state of the window while it is open.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ParallelContact {
    /// Break contact instead of make contact.
    breaks: bool,
}

fn key(breaks: bool) -> &'static str {
    match breaks {
        true => "iec/contacts/nc",
        false => "iec/contacts/no",
    }
}

impl NovoApp {
    fn parallel_symbols(&self) -> Vec<SymbolId> {
        let selection = self.selection();
        let symbols = selection.iter().filter_map(|id| match id {
            AnyId::Symbol(s) => Some(*s),
            _ => None,
        });
        symbols.collect()
    }

    /// The relays the contact can belong to, with whether their coil is in the same circuit.
    fn parallel_relays(&self, symbols: &[SymbolId]) -> Vec<(DeviceTag, bool)> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        let project = doc.project();
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let relays = parallel::relays(project, catalog, symbols);
        let tag = |(id, near)| project.device(id).map(|d| (d.tag.clone(), near));
        relays.into_iter().filter_map(tag).collect()
    }

    pub(super) fn open_parallel_contact(&mut self, argument: Option<&str>) {
        let symbols = self.parallel_symbols();
        let fits = |p| parallel::possible(p, &symbols);
        if !self.backend.document().is_some_and(|d| fits(d.project())) {
            self.message(
                Level::Info,
                "Select a contact or push button first, or several that stand on one line",
            );
            return;
        }
        let relays = self.parallel_relays(&symbols);
        let typed = argument.map(str::trim).filter(|a| !a.is_empty());
        let Some(typed) = typed else {
            if relays.is_empty() {
                self.message(Level::Info, "Draw the coil of a relay or contactor first");
                return;
            }
            self.wb.engineering.parallel = Some(ParallelContact::default());
            return;
        };
        let wanted = typed.trim_start_matches('-').to_lowercase();
        let named = relays.iter().find(|(tag, _)| {
            let tag = tag.to_string().to_lowercase();
            tag.rsplit('-').next() == Some(&*wanted) || tag == typed.to_lowercase()
        });
        match named {
            Some((tag, _)) => self.add_parallel_contact(&symbols, tag, false),
            None => self.message(Level::Info, format!("No relay or contactor {typed}")),
        }
    }

    fn add_parallel_contact(&mut self, symbols: &[SymbolId], tag: &DeviceTag, breaks: bool) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let done = doc.transact("Contact in parallel", |tx| {
            parallel::add(tx, catalog, symbols, key(breaks), tag)
        });
        match done {
            Ok((new, changes)) => {
                self.changed_outside_canvas(&changes);
                let pins = self.backend.document().and_then(|d| {
                    let s = d.project().symbol(new)?;
                    let names: Vec<&str> = s.pins.iter().map(|p| p.name.as_str()).collect();
                    Some(names.join("-"))
                });
                self.message(
                    Level::Info,
                    format!("{tag} contact {} in parallel", pins.unwrap_or_default()),
                );
            }
            Err(e) => self.message(Level::Info, e.to_string()),
        }
    }

    pub(super) fn parallel_contact_window(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.wb.engineering.parallel else {
            return;
        };
        let symbols = self.parallel_symbols();
        let fits = self
            .backend
            .document()
            .is_some_and(|d| parallel::possible(d.project(), &symbols));
        let relays = match fits {
            true => self.parallel_relays(&symbols),
            false => Vec::new(),
        };
        let mut open = true;
        let mut pick = None;
        super::panel::dialog(ctx, "Contact in parallel", [300.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Draws a contact beside the selected one and wires it to the lines above and \
below it. A make contact of the relay in the same circuit keeps that relay on after a start \
button is released.",
                );
                if !fits {
                    ui.weak("Select a contact or push button on the drawing");
                    return;
                }
                let mut at = usize::from(state.breaks);
                if novo_theme::widgets::segmented(ui, &mut at, &["Make contact", "Break contact"]) {
                    state.breaks = at == 1;
                }
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for (tag, near) in &relays {
                            let note = match (near, state.breaks) {
                                (true, false) => "in this circuit: holds itself",
                                (true, true) => "in this circuit",
                                (false, _) => "",
                            };
                            let button = egui::Button::new(tag.to_string())
                                .shortcut_text(note)
                                .min_size(egui::vec2(ui.available_width(), 28.0));
                            if ui.add(button).clicked() {
                                pick = Some(tag.clone());
                            }
                        }
                    });
            });
        self.wb.engineering.parallel = (open && pick.is_none()).then_some(state);
        if let Some(tag) = pick {
            self.add_parallel_contact(&symbols, &tag, state.breaks);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_contact_of_the_named_relay_comes_beside_the_selected_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("coil", 160.0, 80.0);
        d.place("make contact", 80.0, 80.0);
        let project = d.app.backend.document().unwrap().project();
        let is = |key: &str| project.symbols().find(|s| s.symbol.0.contains(key));
        let contact = is("/contacts/").unwrap().id;
        let coil = is("/coils/").unwrap().device().unwrap();
        d.app
            .canvas
            .schematic()
            .unwrap()
            .select_ids(&[contact.into()]);
        d.frame();
        assert!(crate::app::workbench::app_runs("edit.parallel"));
        d.app.run_command(&ctx, "edit.parallel", None);
        d.frame();
        assert!(d.app.wb.engineering.parallel.is_some());
        d.app.run_command(&ctx, "edit.parallel", Some("K9"));
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        assert_eq!(project.symbols().count(), 2);
        let tag = project.device(coil).unwrap().tag.to_string();
        d.app.run_command(&ctx, "edit.parallel", Some(&tag));
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        assert_eq!(project.symbols().count(), 3);
        assert_eq!(
            project
                .symbols()
                .filter(|s| s.device() == Some(coil))
                .count(),
            2
        );
        assert_eq!(project.wires().count(), 2);
    }
}
