//! The Project rules window: the explicit rules a project carries in its
//! file (`ProjectInfo.rules`): what terminals with the same name mean, how
//! joined clamps are linked, whether a terminal named PE or N defines that
//! potential, and which generated pages the project wants.
//!
//! The window also holds the company pin templates (the usual pin names per
//! device class, `novo_symbols::parse_company_templates`) as TOML text in the
//! project property `pin.templates`, which the Pin names check reads.
//!
//! The company file `%APPDATA%\KoperCAD\pin-templates.toml` (the platform's
//! data folder elsewhere) is the same text shared by all of a person's
//! projects: "Load company file" fills the box from it, "Save as company file"
//! writes the box to it. The project keeps its own copy, so it travels with
//! the project file and the check stays a pure function of the project.
//!
//! Where the user finds it: Project > Rules, Ctrl+K "rules".

use eframe::egui;
use novo_core::{JoinLink, ProjectRules, SameName, Value};

use super::{Level, NovoApp};

/// Where the last company file error is kept, for the line under its buttons.
fn company_note_id() -> egui::Id {
    egui::Id::new("project_rules_company_note")
}

/// Set with a new company file error: the pane scrolls it into view once.
fn company_scroll_id() -> egui::Id {
    egui::Id::new("project_rules_company_scroll")
}

/// File name of the shared company pin templates in the KoperCAD data folder.
pub const PIN_TEMPLATES_FILE: &str = "pin-templates.toml";

/// `%APPDATA%\KoperCAD\pin-templates.toml`.
pub fn shared_pin_templates_path() -> Option<std::path::PathBuf> {
    Some(
        novo_storage::profile::data_dir()?
            .join(crate::DATA_DIR_NAME)
            .join(PIN_TEMPLATES_FILE),
    )
}

/// The text of the company file, or what is wrong with it in plain words.
fn read_shared_templates(path: &std::path::Path) -> Result<String, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("No company file to load ({}): {e}", path.display()))?;
    novo_symbols::parse_company_templates(&text)
        .map_err(|e| format!("The company file is not readable: {e}"))?;
    Ok(text)
}

/// Writes `text` (already checked to read) as the company file.
fn write_shared_templates(path: &std::path::Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, text).map_err(|e| e.to_string())
}

/// The report kinds a project can switch off, as (generator id, title).
fn generated_kinds() -> Vec<(String, String)> {
    novo_reports::standard_reports()
        .into_iter()
        .filter(|r| r.proposed_by_default())
        .map(|r| (r.id().to_owned(), r.title()))
        .collect()
}

impl NovoApp {
    /// The rules the project carries now.
    pub(super) fn project_rules(&self) -> ProjectRules {
        self.backend
            .document()
            .map(|d| d.project().info().rules.clone())
            .unwrap_or_default()
    }

    /// Stores changed rules as one undo step. A rule the model refuses (same
    /// name "Refuse" while a strip has two terminals of one name) is
    /// reported and leaves the project as it was. When a generated kind was
    /// switched back on, its page is added again if it has something to list.
    pub(super) fn set_project_rules(&mut self, rules: ProjectRules) {
        let before = self.project_rules();
        if before == rules {
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let result = doc.transact("Project rules", |tx| {
            novo_terminals::set_rules(tx, rules.terminals)?;
            tx.set_info(|i| {
                i.rules.potentials = rules.potentials;
                i.rules.generated_pages_off = rules.generated_pages_off.clone();
            })
        });
        match result {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                let back_on = before
                    .generated_pages_off
                    .iter()
                    .any(|k| !rules.generated_pages_off.contains(k));
                if back_on {
                    self.add_generated_pages();
                }
            }
            Err(e) => self.control_flag(
                "project_rules",
                "rules",
                false,
                "Rules not saved",
                format!("Project rules: {e}"),
                None,
            ),
        }
    }

    /// Stores the tag letter rules (contactors Q; breakers 0 by purpose, 1 Q,
    /// 2 F) as ONE undo step, however many of the two properties change.
    pub(super) fn set_letter_rules(&mut self, contactor_q: bool, breaker: usize) {
        let want_breaker = match breaker {
            1 => Some("q"),
            2 => Some("f"),
            _ => None,
        };
        let now_breaker = ["q", "f"]
            .into_iter()
            .find(|v| self.project_property_is("letter.breaker", v));
        if self.project_property_is("letter.contactor", "q") == contactor_q
            && now_breaker == want_breaker
        {
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let result = doc.transact("Tag letters", |tx| {
            tx.set_info(|i| {
                if contactor_q {
                    i.properties
                        .insert("letter.contactor".into(), Value::Text("q".into()));
                } else {
                    i.properties.remove("letter.contactor");
                }
                match want_breaker {
                    Some(v) => {
                        i.properties
                            .insert("letter.breaker".into(), Value::Text(v.into()));
                    }
                    None => {
                        i.properties.remove("letter.breaker");
                    }
                }
            })
        });
        match result {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.control_flag(
                "project_rules",
                "letters",
                false,
                "Tag letters not saved",
                format!("Tag letters: {e}"),
                None,
            ),
        }
    }

    /// The stored company pin templates text, empty when there is none.
    fn stored_pin_templates(&self) -> String {
        self.backend
            .document()
            .and_then(|d| {
                match d
                    .project()
                    .info()
                    .properties
                    .get(novo_checks::PIN_TEMPLATES_PROPERTY)
                {
                    Some(Value::Text(t)) => Some(t.clone()),
                    _ => None,
                }
            })
            .unwrap_or_default()
    }

    /// Stores the company pin templates as one undo step; empty text removes
    /// them. The text was read by `parse_company_templates` before.
    pub(super) fn set_pin_templates(&mut self, text: &str) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let text = text.trim().to_owned();
        let result = doc.transact("Company pin templates", |tx| {
            tx.set_info(|i| {
                if text.is_empty() {
                    i.properties.remove(novo_checks::PIN_TEMPLATES_PROPERTY);
                } else {
                    i.properties.insert(
                        novo_checks::PIN_TEMPLATES_PROPERTY.to_owned(),
                        Value::Text(text.clone()),
                    );
                }
            })
        });
        match result {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.control_flag(
                "project_rules",
                "pin_templates",
                false,
                "Pin names not saved",
                format!("Pin templates: {e}"),
                None,
            ),
        }
    }

    /// After File > New project: when the company file of pin names exists
    /// and reads, offers to use it in the new project.
    pub(super) fn offer_company_pin_names(&mut self) {
        let Some(path) = shared_pin_templates_path() else {
            return;
        };
        match read_shared_templates(&path) {
            Ok(text) if !text.trim().is_empty() => self.wb.parts_ui.company_pin_offer = Some(text),
            _ => {}
        }
    }

    pub(super) fn company_pin_offer_dialog(&mut self, ctx: &egui::Context) {
        if self.wb.parts_ui.company_pin_offer.is_none() {
            return;
        }
        if self.backend.document().is_none() {
            self.wb.parts_ui.company_pin_offer = None;
            return;
        }
        let (mut use_it, mut not_now) = (false, false);
        let modal = super::panel::modal(
            ctx,
            "company_pin_offer",
            "Use your company pin names?",
            [480.0, 170.0],
            |ui| {
                ui.label(
                    "You have a company file of usual pin names. Use it in this project, so \
                     Check > Issues flags devices that differ from it?",
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    use_it = novo_theme::widgets::primary_button(ui, "Use the company pin names")
                        .clicked();
                    not_now = novo_theme::widgets::ghost_button(ui, "Not now")
                        .on_hover_text("Project > Rules, Usual pin names, has Load company file.")
                        .clicked();
                });
            },
        );
        if use_it {
            if let Some(text) = self.wb.parts_ui.company_pin_offer.take() {
                self.set_pin_templates(&text);
                self.message(Level::Info, "Using the company pin names in this project");
            }
        } else if not_now || modal.should_close() {
            self.wb.parts_ui.company_pin_offer = None;
        }
    }

    pub(super) fn project_rules_dialog(&mut self, ctx: &egui::Context) {
        if !self.wb.project.rules {
            return;
        }
        if self.backend.document().is_none() {
            self.wb.project.rules = false;
            return;
        }
        let stored = self.project_rules();
        let mut rules = stored.clone();
        let stored_templates = self.stored_pin_templates();
        let mut templates = self
            .wb
            .project
            .pin_templates_text
            .take()
            .unwrap_or_else(|| stored_templates.clone());
        let mine = self.control_flags("project_rules");
        let mut page_kind_rect = None;
        let reveal_page_kinds = std::mem::take(&mut self.learn.rules_reveal);
        let mut flag_asked = None;
        let mut save_templates = false;
        let (mut load_shared, mut save_shared) = (false, false);
        let mut contactor = usize::from(self.project_property_is("letter.contactor", "q"));
        let mut breaker = if self.project_property_is("letter.breaker", "q") {
            1
        } else {
            usize::from(self.project_property_is("letter.breaker", "f")) * 2
        };
        let stored_offer = self.pin_offer_wanted();
        let mut offer = stored_offer;
        let kinds = generated_kinds();
        let width = novo_theme::dialog_width::MEDIUM;
        // The body scrolls and the Done button stays in view at every window
        // size (the window is taller than the screen with the pin names box).
        let modal = super::panel::modal_fill(
            ctx,
            "project_rules",
            "Project rules",
            [width, 640.0],
            |ui| {
                super::panel::fill_above(ui, 44.0, |ui| {
                    super::dialog_ui::note(
                        ui,
                        "Saved in the project file. Every rule is explicit; undo takes one back.",
                    );
                    super::dialog_ui::section(ui, "Terminals with the same name on a strip", true);
                    let mut same_name = rules.terminals.same_name;
                    super::dialog_ui::choice(
                        ui,
                        "Same name",
                        "Join: two -X2:1 are one electrical point, built from several clamps. Refuse: join duplicates first, a strip with two of one name blocks this. Off: keep them separate and list them as a finding.",
                        &mut same_name,
                        &[
                            (SameName::Join, "Join them"),
                            (SameName::Refuse, "Refuse a second"),
                            (SameName::Off, "No rule"),
                        ],
                    );
                    rules.terminals.same_name = same_name;
                    ui.add_enabled_ui(rules.terminals.same_name == SameName::Join, |ui| {
                        super::dialog_ui::choice(
                            ui,
                            "Clamps of a joined terminal are linked by",
                            "",
                            &mut rules.terminals.join_link,
                            &[
                                (JoinLink::Connector, "Connector"),
                                (JoinLink::Jumper, "Jumper"),
                            ],
                        );
                    });
                    super::dialog_ui::section(ui, "Supply potentials", false);
                    ui.checkbox(
                        &mut rules.potentials.from_terminal_names,
                        "A terminal named PE, N or L1 defines that potential",
                    )
                    .on_hover_text("-X4:PE puts PE on its net without any other action");
                    super::dialog_ui::section(ui, "Tag letters", false);
                    super::dialog_ui::choice(
                        ui,
                        "Contactors",
                        "K is what most panel builders use. Q follows IEC 81346-2:2019, where a power contactor switches energy. Relay coils and auxiliary contacts stay K. Applies to devices placed from now on.",
                        &mut contactor,
                        &[(0, "K"), (1, "Q")],
                    );
                    super::dialog_ui::choice(
                        ui,
                        "Circuit breakers",
                        "By purpose: F protects a circuit, Q switches a feeder. Always Q or always F is a company choice, not the standard.",
                        &mut breaker,
                        &[(0, "By purpose"), (1, "Always Q"), (2, "Always F")],
                    );
                    super::dialog_ui::section(ui, "Generated pages", false);
                    super::dialog_ui::note(
                        ui,
                        "Pages the project adds and keeps current. Deleting one switches it off here.",
                    );
                    ui.add_space(4.0);
                    for (id, title) in &kinds {
                        let mut wanted = rules.wants_generated(id);
                        let row = ui.checkbox(&mut wanted, title.as_str());
                        if reveal_page_kinds && page_kind_rect.is_none() {
                            row.scroll_to_me(Some(egui::Align::TOP));
                        }
                        page_kind_rect.get_or_insert(row.rect);
                        if row.changed() {
                            if wanted {
                                rules.generated_pages_off.remove(id);
                            } else {
                                rules.generated_pages_off.insert(id.clone());
                            }
                        }
                    }
                    super::dialog_ui::section(ui, "Usual pin names", false);
                    super::dialog_ui::note(
                        ui,
                        "Your own pin names per device class, as TOML. A class replaces the built-in \
                     names for the symbol functions it lists; Check > Issues then flags \
                     devices that differ (kind \"Pin names\"). Leave empty for the built-in names.",
                    );
                    ui.checkbox(
                        &mut offer,
                        "Offer to rename a part's terminals after a part is assigned",
                    )
                    .on_hover_text(
                        "When the terminals of the part differ from the usual pin names of the \
                         device's class.",
                    );
                    ui.add(
                    egui::TextEdit::multiline(&mut templates)
                        .code_editor()
                        .desired_rows(5)
                        .desired_width(f32::INFINITY)
                        .hint_text("[[class]]\nid = \"motor.brake\"\nfunctions = [\"motor.ac3\"]\n[[class.set]]\nname = \"with brake\"\nrequired = [\"U1\", \"V1\", \"W1\", \"BD1\", \"BD2\"]"),
                );
                    let p = crate::theme::ui_palette();
                    let parsed = novo_symbols::parse_company_templates(&templates);
                    match &parsed {
                        Ok(_) if templates.trim().is_empty() => {
                            ui.label(
                                egui::RichText::new("Built-in names only").color(p.text_secondary),
                            );
                        }
                        Ok(classes) => {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} read",
                                    if classes.len() == 1 {
                                        "1 class".to_owned()
                                    } else {
                                        format!("{} classes", classes.len())
                                    }
                                ))
                                .color(p.success),
                            );
                        }
                        Err(e) => {
                            super::flags::shell::inline_flag(
                                ui,
                                true,
                                false,
                                "Pin names not valid",
                                e.as_str(),
                            );
                        }
                    }
                    let changed = templates.trim() != stored_templates.trim();
                    if ui
                        .add_enabled(
                            parsed.is_ok() && changed,
                            egui::Button::new("Save pin names"),
                        )
                        .clicked()
                    {
                        save_templates = true;
                    }
                    ui.horizontal(|ui| {
                        load_shared = ui
                            .button("Load company file")
                            .on_hover_text(
                                "Fills the box from the pin names file shared by all your projects \
                                 (in the KoperCAD data folder). Save pin names keeps it in this project.",
                            )
                            .clicked();
                        save_shared = ui
                            .add_enabled(parsed.is_ok(), egui::Button::new("Save as company file"))
                            .on_hover_text("Makes the text above the pin names of all your projects.")
                            .clicked();
                    });
                    // The answer sits under the buttons that asked for it: at the
                    // top of a scrolled body it was out of sight.
                    flag_asked = super::flags::shell::flag_row(ui, &mine);
                    let note = ui.ctx().data(|d| d.get_temp::<String>(company_note_id()));
                    if let Some(note) = note.filter(|_| !mine.is_empty()) {
                        let line = ui.label(egui::RichText::new(note).color(p.text_secondary));
                        // The answer just came in: bring it into view.
                        if ui
                            .ctx()
                            .data_mut(|d| d.remove_temp::<bool>(company_scroll_id()))
                            == Some(true)
                        {
                            line.scroll_to_me(Some(egui::Align::BOTTOM));
                        }
                    }
                });
                super::dialog_ui::done(ui)
            },
        );
        if offer != stored_offer {
            self.set_pin_offer_wanted(offer);
        }
        if save_templates {
            self.set_pin_templates(&templates);
        }
        if load_shared {
            match shared_pin_templates_path()
                .ok_or_else(|| "No data folder for the company file".to_owned())
                .and_then(|p| read_shared_templates(&p))
            {
                Ok(text) => {
                    templates = text;
                    ctx.data_mut(|d| d.remove::<String>(company_note_id()));
                    self.message(
                        Level::Info,
                        "Loaded the company pin names; Save pin names keeps them in this project",
                    );
                }
                Err(e) => {
                    ctx.data_mut(|d| {
                        d.insert_temp(company_note_id(), e.clone());
                        d.insert_temp(company_scroll_id(), true);
                    });
                    self.control_flag(
                        "project_rules",
                        "company_file",
                        false,
                        "Company file not loaded",
                        e,
                        None,
                    );
                }
            }
        }
        if save_shared {
            match shared_pin_templates_path()
                .ok_or_else(|| "No data folder for the company file".to_owned())
                .and_then(|p| write_shared_templates(&p, &templates))
            {
                Ok(()) => self.message(Level::Info, "Saved as the company pin names file"),
                Err(e) => {
                    let detail = format!("Could not save the file: {e}");
                    ctx.data_mut(|d| {
                        d.insert_temp(company_note_id(), detail.clone());
                        d.insert_temp(company_scroll_id(), true);
                    });
                    self.control_flag(
                        "project_rules",
                        "company_file",
                        true,
                        "Company file not saved",
                        detail,
                        None,
                    );
                }
            }
        }
        if !(modal.inner || modal.should_close()) {
            self.wb.project.pin_templates_text = Some(templates);
        }
        if let Some(rect) = page_kind_rect {
            self.anchor("rules.page_kind", rect, "Generated page kind");
        }
        // A lesson asks for a page kind to be ticked or unticked, not only for the window (B7-462).
        let page_kind_switched = rules.generated_pages_off != stored.generated_pages_off;
        self.set_project_rules(rules);
        if page_kind_switched {
            self.learn_signal("page_kind_switched");
        }
        self.set_letter_rules(contactor == 1, breaker);
        if flag_asked.is_some() {
            self.wb.flags.open = flag_asked;
        }
        if modal.inner || modal.should_close() {
            self.wb.project.rules = false;
            self.control_clear_all("project_rules");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "[[class]]\nid = 'motor.brake'\nfunctions = ['motor.ac3']\n[[class.set]]\nname = 'with brake'\nrequired = ['U1', 'V1', 'W1', 'BD1', 'BD2']\n";

    #[test]
    fn changing_the_breaker_rule_is_one_undo_step() {
        use crate::app::gate1_tests::Drive;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, crate::app::Action::NewProject);
        d.frame();
        d.app.set_letter_rules(true, 1);
        d.app.set_letter_rules(true, 2);
        assert!(d.app.project_property_is("letter.breaker", "f"));
        assert!(!d.app.project_property_is("letter.breaker", "q"));
        d.app.run(&ctx, crate::app::Action::Undo);
        assert!(d.app.project_property_is("letter.breaker", "q"));
        assert!(!d.app.project_property_is("letter.breaker", "f"));
    }

    #[test]
    fn the_company_file_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("KoperCAD").join(PIN_TEMPLATES_FILE);
        write_shared_templates(&path, GOOD).unwrap();
        assert_eq!(read_shared_templates(&path).unwrap(), GOOD);
    }

    #[test]
    fn a_missing_or_unreadable_company_file_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(PIN_TEMPLATES_FILE);
        assert!(
            read_shared_templates(&path)
                .unwrap_err()
                .contains("No company file")
        );
        std::fs::write(&path, "[[class]]\nid = ").unwrap();
        assert!(
            read_shared_templates(&path)
                .unwrap_err()
                .contains("not readable")
        );
    }
}
