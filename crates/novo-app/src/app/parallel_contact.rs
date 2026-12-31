//! A contact in parallel: the `edit.parallel` command. Beside the selected contact or button comes a
//! contact of a relay, wired to the lines above and below it: the seal-in contact of a start button
//! in one step. The work is `novo_editor::parallel`.
//!
//! Where the user finds it: right-click a contact or button > Arrange > Contact in parallel..., or
//! Ctrl+K "contact in parallel", with the relay behind it (`contact in parallel K1`) at once.
//!
//! And a contact in series, the `edit.series` command: the contact of a relay in the selected wire,
//! such as the break contact that keeps two contactors apart. The work is `novo_editor::series`.
//! Where the user finds it: right-click a wire > More > Contact in series..., or Ctrl+K "contact in
//! series".

use eframe::egui;
use novo_core::{AnyId, DeviceTag, SymbolId, WireId};
use novo_editor::{parallel, series};

use super::{Level, NovoApp};

/// The state of the window while it is open.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ParallelContact {
    /// Break contact instead of make contact.
    breaks: bool,
    /// In the selected wire instead of beside the selected contact.
    series: bool,
}

fn key(breaks: bool) -> &'static str {
    match breaks {
        true => "iec/contacts/nc",
        false => "iec/contacts/no",
    }
}

/// The relay a person typed: `K1`, `-K1` or the full tag.
fn named(relays: &[(DeviceTag, bool)], typed: &str) -> Option<DeviceTag> {
    let wanted = typed.trim_start_matches('-').to_lowercase();
    let is = |tag: &DeviceTag| {
        let tag = tag.to_string().to_lowercase();
        tag.rsplit('-').next() == Some(&*wanted) || tag == typed.to_lowercase()
    };
    relays.iter().map(|r| &r.0).find(|t| is(t)).cloned()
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
        match named(&relays, typed) {
            Some(tag) => self.add_parallel_contact(&symbols, &tag, false),
            None => self.message(Level::Info, format!("No relay or contactor {typed}")),
        }
    }

    pub(super) fn open_series_contact(&mut self, argument: Option<&str>) {
        let Some(wire) = series::only_wire(&self.selection()) else {
            self.message(Level::Info, "Select one wire first");
            return;
        };
        let relays = self.parallel_relays(&[]);
        let typed = argument.map(str::trim).filter(|a| !a.is_empty());
        let Some(typed) = typed else {
            if relays.is_empty() {
                self.message(Level::Info, "Draw the coil of a relay or contactor first");
                return;
            }
            self.wb.engineering.parallel = Some(ParallelContact {
                breaks: true,
                series: true,
            });
            return;
        };
        match named(&relays, typed) {
            Some(tag) => self.add_series_contact(wire, &tag, true),
            None => self.message(Level::Info, format!("No relay or contactor {typed}")),
        }
    }

    fn add_series_contact(&mut self, wire: WireId, tag: &DeviceTag, breaks: bool) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let done = doc.transact("Contact in series", |tx| {
            series::add(tx, catalog, wire, key(breaks), tag)
        });
        match done {
            Ok((added, changes)) => {
                self.changed_outside_canvas(&changes);
                let pins = self.pin_names(added.symbol);
                let moved = match added.room > 0.0 {
                    true => format!("; what stands past it moved {:.0} mm on", added.room),
                    false => String::new(),
                };
                self.message(
                    Level::Info,
                    format!("{tag} contact {pins} in the wire{moved}"),
                );
            }
            Err(e) => self.message(Level::Info, e.to_string()),
        }
    }

    /// `13-14` of a drawn contact.
    fn pin_names(&self, symbol: SymbolId) -> String {
        let doc = self.backend.document();
        let symbol = doc.and_then(|d| d.project().symbol(symbol));
        symbol.map_or_else(String::new, |s| {
            let names: Vec<&str> = s.pins.iter().map(|p| p.name.as_str()).collect();
            names.join("-")
        })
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
                let pins = self.pin_names(new);
                let note = self.contact_note(new);
                self.message(
                    Level::Info,
                    format!("{tag} contact {pins} in parallel{note}"),
                );
            }
            Err(e) => self.message(Level::Info, e.to_string()),
        }
    }

    /// What to say about a contact just drawn: whether the device is known to have it.
    pub(super) fn contact_note(&self, symbol: SymbolId) -> String {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return String::new();
        };
        let kind =
            |s: &novo_core::SymbolInstance| novo_xref::ContactKind::classify(None, &s.symbol);
        let Some(s) = project.symbol(symbol) else {
            return String::new();
        };
        let Some(device) = s.device().and_then(|d| project.device(d)) else {
            return String::new();
        };
        let (key, name) = match kind(s) {
            novo_xref::ContactKind::NormallyOpen => ("contacts.no", "NO"),
            novo_xref::ContactKind::NormallyClosed => ("contacts.nc", "NC"),
            _ => return String::new(),
        };
        match device.properties.get(key) {
            Some(novo_core::Value::Int(n)) => {
                let drawn = project.symbols_of_device(device.id);
                let drawn = drawn.iter().filter(|o| kind(o) == kind(s)).count();
                if drawn as i64 > *n {
                    format!(
                        ". {} has only {n} {name} contacts: check the part",
                        device.tag
                    )
                } else {
                    String::new()
                }
            }
            _ => format!(". Check that the part of {} has this contact", device.tag),
        }
    }

    pub(super) fn parallel_contact_window(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.wb.engineering.parallel else {
            return;
        };
        let symbols = match state.series {
            true => Vec::new(),
            false => self.parallel_symbols(),
        };
        let wire = series::only_wire(&self.selection()).filter(|_| state.series);
        let fits = match state.series {
            true => wire.is_some(),
            false => {
                let doc = self.backend.document();
                doc.is_some_and(|d| parallel::possible(d.project(), &symbols))
            }
        };
        let relays = match fits {
            true => self.parallel_relays(&symbols),
            false => Vec::new(),
        };
        let mut open = true;
        let mut pick = None;
        let (title, help, ask) = match state.series {
            true => (
                "Contact in series",
                "Draws a contact in the selected wire. The break contact of the other contactor \
keeps two directions apart. Where the wire is too short, what stands past it moves on.",
                "Select one wire on the drawing",
            ),
            false => (
                "Contact in parallel",
                "Draws a contact beside the selected one and wires it to the lines above and below \
it. A make contact of the relay in the same circuit keeps that relay on after a start button is \
released.",
                "Select a contact or push button on the drawing",
            ),
        };
        super::panel::dialog(ctx, title, [300.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(ui.ctx(), help);
                if !fits {
                    ui.weak(ask);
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
            match wire {
                Some(wire) => self.add_series_contact(wire, &tag, state.breaks),
                None => self.add_parallel_contact(&symbols, &tag, state.breaks),
            }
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

    #[test]
    fn a_break_contact_comes_in_the_selected_wire() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        let coil = project
            .symbols()
            .find(|s| s.symbol.0.contains("/coils/"))
            .unwrap();
        let page = coil.page;
        let end = novo_core::Endpoint::pin(coil.id, 0);
        let wire = project.wires_at(end).next().unwrap();
        let count = project.symbols().count();
        d.app.show_page(page);
        d.frame();
        d.app.canvas.schematic().unwrap().select_ids(&[wire.into()]);
        d.frame();
        assert!(crate::app::workbench::app_runs("edit.series"));
        d.app.run_command(&ctx, "edit.series", Some("K1"));
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        assert_eq!(project.symbols().count(), count + 1);
        assert!(project.wires_at(end).next().is_some());
    }
}
