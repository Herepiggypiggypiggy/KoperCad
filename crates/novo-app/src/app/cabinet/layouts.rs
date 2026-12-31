//! Compare layouts: several complete plate layouts of the shown cabinet side by side, measured
//! before anything changes (`novo_reports::layout_options`). "Use" applies one as one undo step.

use eframe::egui;
use novo_core::StructureId;
use novo_layout::rules::RuleSet;
use novo_reports::{LayoutOption, apply_layout_option, layout_options_then, present_layout};

use crate::app::{Level, NovoApp};

/// The open comparison: the cabinet, project state and Place rules it was made for, and its
/// rows.
pub(in crate::app) struct Comparison {
    pub(in crate::app) structure: StructureId,
    pub(in crate::app) revision: u64,
    pub(in crate::app) rules: RuleSet,
    pub(in crate::app) rows: Vec<LayoutOption>,
    /// The plate as it is, to compare the choices with.
    pub(in crate::app) present: Option<LayoutOption>,
}

const COLUMNS: [&str; 11] = [
    "Layout",
    "Placed",
    "No place",
    "Wire (m)",
    "Free below (mm)",
    "Ducts",
    "Wire problems",
    "Full ducts",
    "Plate problems",
    "Power and signal apart",
    "Heat margin (K)",
];

/// What a heading counts, where the words alone do not say it.
fn column_help(head: &str) -> Option<&'static str> {
    match head {
        "Ducts" => {
            Some("Wiring ducts on the plate. A layout can drop ducts to make everything fit.")
        }
        "No place" => Some("Devices of the cabinet on no surface after this layout."),
        "Wire problems" => Some("Wires with no duct path or drawn across a device."),
        "Full ducts" => Some("Ducts filled over their limit, estimated from the routing."),
        "Plate problems" => {
            Some("Openings covered, devices off the plate or too close, broken Place rules.")
        }
        _ => None,
    }
}

/// The figures of one row, in the order of [`COLUMNS`] after the name.
fn cells(o: &LayoutOption) -> [String; 10] {
    let margin = match o.tightest_margin_k {
        Some(k) if o.over_limit > 0 => format!("{k:.1}, {} over limit", o.over_limit),
        Some(k) => format!("{k:.1}"),
        None => "no losses given".to_owned(),
    };
    [
        o.placed.to_string(),
        o.unplaced.to_string(),
        format!("{:.1}", o.wire_mm / 1000.0),
        format!("{:.0}", o.free_below_mm),
        o.ducts.to_string(),
        o.wire_problems.to_string(),
        o.overfull_ducts.to_string(),
        o.layout_problems.to_string(),
        if o.key == "present" {
            // How the ducts were planned is not stored with the plate.
            "-"
        } else if o.separation_relaxed {
            "given up"
        } else {
            "kept"
        }
        .to_owned(),
        margin,
    ]
}

impl NovoApp {
    /// Asks for the comparison of the shown plate, or closes it when it is open. The answer
    /// waits for the Cabinet's next frame: a command from another workspace runs before the
    /// Cabinet knows which plate it shows.
    pub(in crate::app) fn toggle_cabinet_layouts(&mut self) {
        if self.cabinet.layouts.take().is_none() {
            self.cabinet.layouts_asked = true;
        }
    }

    fn open_cabinet_layouts(&mut self) {
        let Some((structure, Some(_), _)) = self.cabinet_plate() else {
            self.message(
                Level::Info,
                "Set the size of the mounting plate first, then compare layouts.",
            );
            return;
        };
        self.compare_cabinet_layouts(structure);
    }

    fn compare_cabinet_layouts(&mut self, structure: StructureId) {
        self.cabinet.rules.ensure_loaded();
        let rules = self.cabinet.rules.rules.clone();
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let rows = layout_options_then(project, structure, &rules, &|tx, cab| {
            // A refusal shows in the row's figures and is said on Use.
            let _ = super::hinge_loops::add_loop_if_needed(tx, cab);
        });
        let present = present_layout(project, structure, &rules);
        self.cabinet.layouts = Some(Comparison {
            structure,
            revision: project.revision(),
            rules,
            present,
            rows,
        });
    }

    /// Applies the layout called `key` to the compared cabinet and closes the comparison.
    pub(in crate::app) fn use_cabinet_layout(&mut self, key: &str) {
        let Some(found) = self.cabinet.layouts.take() else {
            return;
        };
        // A plan still waiting for Accept was made for the plate as it was.
        self.cabinet.preview = None;
        self.cabinet.surface_preview.clear();
        self.cabinet.view.selection.clear();
        let structure = found.structure;
        let rules = found.rules;
        let mut looped = Ok(false);
        let done = self.cabinet_edit("Use compared layout", |tx| {
            apply_layout_option(tx, structure, key, &rules)?;
            looped = super::hinge_loops::add_loop_if_needed(tx, structure);
            Ok(())
        });
        if done {
            self.say_hinge_loop(looped);
        }
    }

    /// What happened to the door wires' way across, after devices went to the door.
    pub(in crate::app) fn say_hinge_loop(&mut self, looped: Result<bool, String>) {
        match looped {
            Ok(true) => self.message(
                Level::Info,
                "Added a hinge loop so the wires reach the door. Move or split it under Cable entries.",
            ),
            Ok(false) => {}
            Err(why) => self.message(Level::Warning, why),
        }
    }

    pub(in crate::app) fn show_cabinet_layouts(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.cabinet.layouts_asked) {
            self.open_cabinet_layouts();
        }
        // A comparison of a cabinet that is no longer shown would apply to the wrong one.
        let shown = self.cabinet_plate().map(|p| p.0);
        if self
            .cabinet
            .layouts
            .as_ref()
            .is_some_and(|c| Some(c.structure) != shown)
        {
            self.cabinet.layouts = None;
        }
        // Figures of an older project or older rules would no longer be true.
        let now = self.backend.document().map(|d| d.project().revision());
        let stale = self
            .cabinet
            .layouts
            .as_ref()
            .is_some_and(|c| Some(c.revision) != now || c.rules != self.cabinet.rules.rules);
        if stale && let Some(structure) = self.cabinet.layouts.as_ref().map(|c| c.structure) {
            self.compare_cabinet_layouts(structure);
        }
        let Some(found) = &self.cabinet.layouts else {
            return;
        };
        let mut open = true;
        let mut chosen = None;
        crate::app::panel::dialog(ctx, "Compare layouts", [960.0, 0.0])
            .open(crate::app::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Each row places every device again with its own rules. Nothing changes until you choose one. Use replaces the rails and ducts of the plate, also those you placed by hand; Undo brings them back.",
                );
                egui::Grid::new("cabinet.layouts.grid")
                    .striped(true)
                    .show(ui, |ui| {
                        for head in COLUMNS {
                            let label = ui.strong(head);
                            if let Some(help) = column_help(head) {
                                label.on_hover_text(help);
                            }
                        }
                        ui.end_row();
                        if let Some(o) = &found.present {
                            ui.label(o.name).on_hover_text(o.what);
                            for cell in cells(o) {
                                ui.label(cell);
                            }
                            ui.end_row();
                        }
                        for o in &found.rows {
                            ui.label(o.name).on_hover_text(o.what);
                            for cell in cells(o) {
                                ui.label(cell);
                            }
                            if ui.button("Use").clicked() {
                                chosen = Some(o.key);
                            }
                            ui.end_row();
                        }
                    });
                ui.weak(
                    format!(
                        "Wire lengths come from the routing and heat margins from the heat model; both are estimates. Margins are for {:.0} °C around the cabinet, without its fans or coolers.",
                        novo_thermal::bridge::DEFAULT_AMBIENT_C
                    ),
                );
            });
        if let Some(key) = chosen {
            self.use_cabinet_layout(key);
        } else if !open {
            self.cabinet.layouts = None;
        }
    }
}
