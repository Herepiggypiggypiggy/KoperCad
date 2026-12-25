//! Compare layouts: several complete plate layouts of the shown cabinet side by side, measured
//! before anything changes (`novo_reports::layout_options`). "Use" applies one as one undo step.

use eframe::egui;
use novo_core::StructureId;
use novo_reports::{LayoutOption, apply_layout_option, layout_options};

use crate::app::{Level, NovoApp};

/// The open comparison: the cabinet it was made for and its rows.
pub(in crate::app) struct Comparison {
    pub(in crate::app) structure: StructureId,
    pub(in crate::app) rows: Vec<LayoutOption>,
}

const COLUMNS: [&str; 7] = [
    "Layout",
    "Placed",
    "No place",
    "Wire (m)",
    "Free below (mm)",
    "Wire problems",
    "Heat margin (K)",
];

/// The figures of one row, in the order of [`COLUMNS`] after the name.
fn cells(o: &LayoutOption) -> [String; 6] {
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
        o.wire_problems.to_string(),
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
        let Some(doc) = self.backend.document() else {
            return;
        };
        let rows = layout_options(doc.project(), structure);
        self.cabinet.layouts = Some(Comparison { structure, rows });
    }

    /// Applies the layout called `key` to the compared cabinet and closes the comparison.
    pub(in crate::app) fn use_cabinet_layout(&mut self, key: &str) {
        let Some(found) = self.cabinet.layouts.take() else {
            return;
        };
        self.cabinet.preview = None;
        self.cabinet.view.selection.clear();
        let structure = found.structure;
        self.cabinet_edit("Use compared layout", |tx| {
            apply_layout_option(tx, structure, key)?;
            super::hinge_loops::add_loop_if_needed(tx, structure);
            Ok(())
        });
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
        let Some(found) = &self.cabinet.layouts else {
            return;
        };
        let mut open = true;
        let mut chosen = None;
        crate::app::panel::dialog(ctx, "Compare layouts", [760.0, 0.0])
            .open(crate::app::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Each row places every device again with its own rules. Nothing changes until you choose one.",
                );
                egui::Grid::new("cabinet.layouts.grid")
                    .striped(true)
                    .show(ui, |ui| {
                        for head in COLUMNS {
                            ui.strong(head);
                        }
                        ui.end_row();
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
                    "Wire lengths come from the routing and heat margins from the heat model; both are estimates.",
                );
            });
        if let Some(key) = chosen {
            self.use_cabinet_layout(key);
        } else if !open {
            self.cabinet.layouts = None;
        }
    }
}
