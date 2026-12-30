//! The Project settings window: what belongs to the project file, not to
//! the user. Today that is the drawing standard, which picks the symbol pack.

use eframe::egui;
use novo_core::Value;
use novo_symbols::Pack;

use super::NovoApp;

/// What the NFPA symbol set is called where it is offered. We hold no copy of
/// NFPA 79 or ANSI Y32.2, so it is not presented as either (CHW-202).
pub(crate) const NFPA_LABEL: &str = "NFPA-style (not verified)";

/// The same in running text and on buttons.
fn short_name(pack: Pack) -> &'static str {
    match pack {
        Pack::Iec => "IEC",
        Pack::Nfpa => "NFPA-style",
    }
}

impl NovoApp {
    /// The project's drawing standard; IEC when the project does not say.
    pub(super) fn standard(&self) -> Pack {
        self.backend
            .document()
            .and_then(|d| Pack::from_id(&d.project().info().rules.standard))
            .unwrap_or(Pack::Iec)
    }

    /// " · NFPA" for a project that is not IEC, else nothing: IEC is the
    /// default and needs no label.
    pub(super) fn standard_suffix(&self) -> String {
        match self.standard() {
            Pack::Iec => String::new(),
            pack => format!(" \u{b7} {}", pack.id().to_uppercase()),
        }
    }

    /// Saves the standard in the project (one undo step).
    pub(super) fn set_standard(&mut self, pack: Pack) {
        if pack == self.standard() {
            return;
        }
        let id = if pack == Pack::Iec { "" } else { pack.id() };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Drawing standard", |tx| {
            tx.set_info(|i| i.rules.standard = id.to_owned())
        }) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.control_flag(
                "project_settings",
                "standard",
                true,
                "Standard not changed",
                format!("Drawing standard: {e}"),
                None,
            ),
        }
    }

    /// Whether a project property (`tag.rule`, `structure.list`) holds this
    /// text. Both are opt-in design-check rules (docs/design/eplan-nets.md).
    pub(super) fn project_property_is(&self, key: &str, value: &str) -> bool {
        self.backend.document().is_some_and(|d| {
            matches!(d.project().info().properties.get(key), Some(Value::Text(t)) if t == value)
        })
    }

    /// Switches an opt-in check rule on (the property is `value`) or off
    /// (the property is removed), one undo step.
    pub(super) fn set_project_property(&mut self, key: &str, value: &str, on: bool) {
        if self.project_property_is(key, value) == on {
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let result = doc.transact("Check rules", |tx| {
            tx.set_info(|i| {
                if on {
                    i.properties
                        .insert(key.to_owned(), Value::Text(value.to_owned()));
                } else {
                    i.properties.remove(key);
                }
            })
        });
        match result {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.control_flag(
                "project_settings",
                "check_rules",
                true,
                "Check rules not saved",
                format!("Check rules: {e}"),
                None,
            ),
        }
    }

    /// Re-keys the placed symbols to the project's drawing standard, in one
    /// undo step; symbols with no drawing there stay as they are.
    pub(super) fn switch_placed_symbols(&mut self) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let plan = novo_workflow::switch::plan(
            doc.project(),
            novo_workflow::switch::current(doc.project()),
        );
        if plan.rekey.is_empty() {
            return;
        }
        match doc.execute(plan.command()) {
            Ok(out) => self.changed_outside_canvas(&out.changes),
            Err(e) => self.control_flag(
                "project_settings",
                "standard",
                true,
                "Standard not changed",
                format!("Drawing standard: {e}"),
                None,
            ),
        }
    }

    /// The text of each Project information field, in the order of
    /// `novo_reports::front_keys::FIELDS`.
    pub(super) fn project_info_fields(&self) -> Vec<String> {
        let props = self
            .backend
            .document()
            .map(|d| &d.project().info().properties);
        novo_reports::front_keys::FIELDS
            .iter()
            .map(|(key, _)| match props.and_then(|p| p.get(*key)) {
                Some(Value::Text(t)) => t.clone(),
                Some(v) => v.to_string(),
                None => String::new(),
            })
            .collect()
    }

    /// Saves the typed Project information fields as one undo step; a field
    /// left empty is removed, and nothing is stored when nothing changed.
    pub(super) fn set_project_info(&mut self, fields: &[String]) {
        if fields == self.project_info_fields().as_slice() {
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let result = doc.transact("Project information", |tx| {
            tx.set_info(|info| {
                for ((key, _), text) in novo_reports::front_keys::FIELDS.iter().zip(fields) {
                    let text = text.trim();
                    if text.is_empty() {
                        info.properties.remove(*key);
                    } else {
                        info.properties
                            .insert((*key).to_owned(), Value::Text(text.to_owned()));
                    }
                }
            })
        });
        match result {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.control_flag(
                "project_settings",
                "info",
                true,
                "Information not saved",
                format!("Project information: {e}"),
                None,
            ),
        }
    }

    pub(super) fn project_settings_dialog(&mut self, ctx: &egui::Context) {
        if !self.wb.project.settings {
            return;
        }
        if self.backend.document().is_none() {
            self.wb.project.settings = false;
            return;
        }
        let mut pack = self.standard();
        let plan = self
            .backend
            .document()
            .map(|d| novo_workflow::switch::plan(d.project(), pack));
        let stored = self
            .backend
            .document()
            .map(|d| d.project().info().rules.standard.clone())
            .unwrap_or_default();
        let mine = self.control_flags("project_settings");
        let mut flag_asked = None;
        let mut apply = false;
        let mut tag_rule = self.project_property_is("tag.rule", "page-column");
        let mut structure_complete = self.project_property_is("structure.list", "complete");
        let mut neutral_rule = self.project_property_is("neutral.rule", "supply-and-external");
        let mut info = self
            .wb
            .project
            .info
            .take()
            .unwrap_or_else(|| self.project_info_fields());
        let mut info_changed = false;
        let crane_fields = self.backend.document().is_none_or(|d| {
            novo_reports::front_keys::shows_crane_fields(&d.project().info().properties)
        });
        let mut group_prefix = self.settings.group_prefix.clone();
        let mut cabinet_prefix = self.settings.cabinet_prefix.clone();
        // The preview uses what is typed now, over this project's names.
        let preview = self.backend.document().map(|d| {
            let n = super::outline::tree::Naming::from_prefixes(&group_prefix, &cabinet_prefix);
            (
                format!("={}", n.next_group(d.project())),
                format!("+{}", n.next_cabinet(d.project())),
            )
        });
        // Controls the lessons point at, registered once the window is drawn.
        let mut marks: Vec<(&'static str, egui::Rect, &'static str, bool)> = Vec::new();
        let modal = super::panel::modal_fill(
            ctx,
            "project_settings",
            "Project settings",
            [novo_theme::dialog_width::MEDIUM, 640.0],
            |ui| {
                super::panel::fill_above(ui, 56.0, |ui| {
                    super::dialog_ui::section(ui, "Drawing standard", true);
                    super::dialog_ui::setting(
                        ui,
                        "Symbol pack",
                        "Picks the symbol pack for new symbols.",
                    );
                    let mut index = usize::from(pack == Pack::Nfpa);
                    let (changed, segments) = novo_theme::widgets::segmented_with_rects(
                        ui,
                        &mut index,
                        &["IEC 60617", NFPA_LABEL],
                    );
                    if changed {
                        pack = if index == 1 { Pack::Nfpa } else { Pack::Iec };
                    }
                    if let Some((rect, clicked)) = segments.get(1) {
                        marks.push(("settings.standard.nfpa", *rect, NFPA_LABEL, *clicked));
                    }
                    ui.add_space(8.0);
                    flag_asked = super::flags::shell::flag_row(ui, &mine);
                    if !stored.is_empty() && Pack::from_id(&stored).is_none() {
                        super::flags::shell::inline_flag(
                            ui,
                            false,
                            false,
                            "Unknown standard",
                            &format!(
                                "This project says \"{stored}\", which this version does not know. It is shown as IEC."
                            ),
                        );
                    }
                    if let Some(plan) = &plan {
                        apply = switch_section(ui, plan, &mut marks);
                    }
                    super::dialog_ui::section(ui, "Project information", false);
                    super::dialog_ui::note(
                        ui,
                        "Printed on the cover pages (Front matter). Leave a field empty and the page shows a dash.",
                    );
                    ui.add_space(4.0);
                    // Docked beside a panel the window is narrow: beside its label a field would be
                    // too short to read a value (F13-3), so the label then goes above it.
                    let width = ui.clip_rect().right() - ui.cursor().left();
                    let stacked = width < 390.0;
                    let field_width = if stacked {
                        (width - 20.0).clamp(100.0, 360.0)
                    } else {
                        (width - 170.0).clamp(100.0, 360.0)
                    };
                    for ((key, label), text) in
                        novo_reports::front_keys::FIELDS.iter().zip(info.iter_mut())
                    {
                        if !crane_fields && novo_reports::front_keys::CRANE_ONLY.contains(key) {
                            continue;
                        }
                        let mut field = |ui: &mut egui::Ui| {
                            let response =
                                ui.add(egui::TextEdit::singleline(text).desired_width(field_width));
                            info_changed |= response.lost_focus();
                            // Tab can land on a field below the edge of the window.
                            if response.gained_focus() {
                                response.scroll_to_me(None);
                            }
                        };
                        if stacked {
                            ui.label(egui::RichText::new(*label).weak());
                            field(ui);
                        } else {
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(146.0, ui.spacing().interact_size.y),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.set_min_width(146.0);
                                        ui.label(egui::RichText::new(*label).weak());
                                    },
                                );
                                field(ui);
                            });
                        }
                    }
                    super::dialog_ui::section(ui, "Names for new groups and cabinets", false);
                    super::dialog_ui::note(
                        ui,
                        "Nothing to set up: a new group or cabinet continues the names this project \
already has. These letters only start a project that has none yet. Yours, for every project.",
                    );
                    ui.add_space(4.0);
                    egui::Grid::new("naming_prefixes")
                        .num_columns(2)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("Page group starts with").weak());
                            ui.add(
                                egui::TextEdit::singleline(&mut group_prefix)
                                    .hint_text("G")
                                    .desired_width(80.0),
                            );
                            ui.end_row();
                            ui.label(egui::RichText::new("Cabinet starts with").weak());
                            ui.add(
                                egui::TextEdit::singleline(&mut cabinet_prefix)
                                    .hint_text("CAB")
                                    .desired_width(80.0),
                            );
                            ui.end_row();
                        });
                    if let Some((group, cabinet)) = &preview {
                        super::dialog_ui::hint(
                            ui,
                            &format!("Next page group {group}, next cabinet {cabinet}"),
                        );
                    }
                    super::dialog_ui::section(ui, "Extra design checks", false);
                    super::dialog_ui::help(ui, "Off until you ask. Findings appear under Issues.");
                    ui.add_space(4.0);
                    ui.checkbox(&mut tag_rule, "Device names follow page and column")
                        .on_hover_text(
                            "A name is its letters, the two-digit page and the column of its main \
symbol: K031 on page 3, column 1; K031.2 for a repeat.",
                        );
                    ui.checkbox(&mut structure_complete, "My structure list is complete")
                        .on_hover_text(
                            "Report function and location codes on devices and pages that no \
structure node names.",
                        );
                    ui.checkbox(
                        &mut neutral_rule,
                        "Neutral only to supply and external devices",
                    )
                    .on_hover_text(
                        "Report a device on a neutral conductor unless it is a terminal or plug, \
or its Supply or External property is set.",
                    );
                });
                super::dialog_ui::done(ui)
            },
        );
        for (id, rect, label, clicked) in marks {
            self.anchor_clicked(id, rect, label, clicked);
        }
        let closing = modal.inner || modal.should_close();
        if info_changed || closing {
            self.set_project_info(&info);
        }
        self.wb.project.info = (!closing).then_some(info);
        self.set_standard(pack);
        self.set_project_property("tag.rule", "page-column", tag_rule);
        self.set_project_property("structure.list", "complete", structure_complete);
        self.set_project_property("neutral.rule", "supply-and-external", neutral_rule);
        self.settings.group_prefix = group_prefix.trim().to_owned();
        self.settings.cabinet_prefix = cabinet_prefix.trim().to_owned();
        if apply {
            self.switch_placed_symbols();
        }
        if flag_asked.is_some() {
            self.wb.flags.open = flag_asked;
        }
        if modal.inner || modal.should_close() {
            self.wb.project.settings = false;
            self.control_clear_all("project_settings");
        }
    }
}

/// The preview and the button that re-keys placed symbols to the pack the
/// project is set to. Returns whether the button was pressed.
fn switch_section(
    ui: &mut egui::Ui,
    plan: &novo_workflow::switch::SwitchPlan,
    marks: &mut Vec<(&'static str, egui::Rect, &'static str, bool)>,
) -> bool {
    if plan.rekey.is_empty() && plan.without_counterpart.is_empty() {
        return false;
    }
    let name = match plan.pack {
        Pack::Nfpa => NFPA_LABEL,
        Pack::Iec => plan.pack.standard(),
    };
    super::dialog_ui::section(ui, "Placed symbols", false);
    let mut pressed = false;
    if !plan.rekey.is_empty() {
        ui.label(format!(
            "{} placed symbols are drawn in another symbol set.",
            plan.rekey.len()
        ));
        let button = ui
            .button(format!(
                "Switch {} placed symbols to {}",
                plan.rekey.len(),
                short_name(plan.pack)
            ))
            .on_hover_text(format!(
                "One undo step. Connections and positions stay. Target: {name}."
            ));
        marks.push((
            "settings.standard.switch",
            button.rect,
            "Switch placed symbols",
            button.clicked(),
        ));
        pressed = button.clicked();
    }
    if !plan.without_counterpart.is_empty() {
        let devices = plan.devices_without_counterpart();
        let list = devices
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let n = plan.without_counterpart.len();
        let (noun, verb) = if n == 1 {
            ("symbol has", "stays")
        } else {
            ("symbols have", "stay")
        };
        let pack = short_name(plan.pack);
        let text = if list.is_empty() {
            format!("{n} {noun} no {pack} drawing and {verb} as drawn.")
        } else {
            format!("{n} {noun} no {pack} drawing and {verb} as drawn: {list}.")
        };
        ui.weak(text);
    }
    pressed
}
