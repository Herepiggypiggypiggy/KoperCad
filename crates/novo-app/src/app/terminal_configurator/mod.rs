//! The custom terminal configurator (`terminal.custom`): hold Q, Terminal,
//! item 8, or tap Q and pick "Custom terminal…" in the Terminals folder.
//!
//! The person picks a preset (bar, chain, comb, stack) or starts empty, then
//! shapes it: levels with a label, a potential and a colour, feed and output
//! counts, a name. The picture on the right is drawn from the draft, so every
//! edit shows at once. Saved blocks are project definitions
//! (`novo_core::TerminalBlockDef`, one undo step each) and are listed below
//! for editing and reuse; shrinking a block that terminals already use cuts
//! those terminals to fit in the same step and says so.
//!
//! The model is `novo_terminals::configurator`; this file only draws it.

mod preview;
#[cfg(test)]
mod tests;

use eframe::egui;
use novo_core::{BlockShape, PotentialKind, TerminalBlockDef, TerminalBlockId};
use novo_terminals::configurator::{Draft, PRESETS, Preset, unique_name};
use novo_theme::kit::DragUi as _;

use super::{Level, NovoApp};
use crate::theme::ui_palette;

/// State of the configurator window.
pub(crate) struct TerminalConfigUi {
    pub(super) open: bool,
    pub(super) draft: Draft,
    /// A saved block waiting for its second click on Remove.
    confirm_remove: Option<TerminalBlockId>,
    /// Fresh from a preset the name follows the shape until it is typed.
    name_typed: bool,
}

impl Default for TerminalConfigUi {
    fn default() -> Self {
        TerminalConfigUi {
            open: false,
            draft: Draft::from_preset(Preset::Bar(3)),
            confirm_remove: None,
            name_typed: false,
        }
    }
}

const POTENTIALS: [(Option<PotentialKind>, &str); 8] = [
    (None, "None"),
    (Some(PotentialKind::Line), "Line"),
    (Some(PotentialKind::Neutral), "N"),
    (Some(PotentialKind::ProtectiveEarth), "PE"),
    (Some(PotentialKind::Pen), "PEN"),
    (Some(PotentialKind::DcPositive), "+"),
    (Some(PotentialKind::DcNegative), "-"),
    (Some(PotentialKind::Signal), "Signal"),
];

fn shape_name(shape: BlockShape) -> &'static str {
    match shape {
        BlockShape::Bar => "Bar",
        BlockShape::Chain => "Chain",
        BlockShape::Comb => "Comb",
        BlockShape::Stack => "Stack",
    }
}

/// What the form changed this frame; applied after the form is drawn.
#[derive(Default)]
struct Action {
    preset: Option<Preset>,
    save: Option<bool>,
    edit: Option<TerminalBlockId>,
    remove: Option<TerminalBlockId>,
}

impl NovoApp {
    /// `terminal.custom`: opens the window with a fresh draft, or with the
    /// saved block named in `argument` when it matches one.
    pub(super) fn open_terminal_config(&mut self, argument: Option<&str>) {
        let existing: Vec<TerminalBlockDef> = self
            .backend
            .document()
            .map(|d| d.project().block_defs())
            .unwrap_or_default();
        let ui = &mut self.wb.terminal_config;
        if !ui.open {
            ui.draft = Draft::from_preset(Preset::Bar(3));
            ui.draft.set_name(unique_name("Bar 3", &existing));
            ui.name_typed = false;
        }
        if let Some(name) = argument.map(str::trim).filter(|a| !a.is_empty())
            && let Some(def) = existing.iter().find(|d| d.name.eq_ignore_ascii_case(name))
        {
            ui.draft = Draft::from_def(def.clone());
            ui.name_typed = true;
        }
        ui.open = true;
    }

    /// Picking a saved block in Q or Ctrl+K: its symbol goes on the pointer
    /// to be placed. A block whose symbol cannot be drawn opens in the
    /// configurator instead, where the problem is listed.
    pub(in crate::app) fn place_terminal_block(
        &mut self,
        _ctx: &egui::Context,
        id: TerminalBlockId,
    ) {
        let Some(def) = self
            .backend
            .document()
            .and_then(|d| d.project().block_def(id))
        else {
            return;
        };
        let symbol = novo_terminals::configurator::symbol_id_of(&def);
        let placing = self
            .canvas
            .schematic()
            .is_some_and(|view| view.editor.begin_place(&symbol, None));
        if !placing {
            self.open_terminal_config(Some(&def.name));
        }
    }

    pub(super) fn terminal_config_window(&mut self, ctx: &egui::Context) {
        if !self.wb.terminal_config.open {
            return;
        }
        let existing: Vec<TerminalBlockDef> = self
            .backend
            .document()
            .map(|d| d.project().block_defs())
            .unwrap_or_default();
        let uses: Vec<usize> = match self.backend.document() {
            Some(d) => existing
                .iter()
                .map(|e| d.project().terminals_with_block(e.id).len())
                .collect(),
            None => Vec::new(),
        };
        let misfits = self
            .backend
            .document()
            .map(|d| self.wb.terminal_config.draft.misfits(d.project()))
            .unwrap_or_default();
        let has_project = self.backend.document().is_some();
        // The project's parts, for the article of the block.
        let parts: Vec<(novo_core::PartId, String)> = self
            .backend
            .document()
            .map(|d| {
                let mut v: Vec<_> = d
                    .project()
                    .parts()
                    .map(|p| (p.id, format!("{} {}", p.manufacturer, p.order_number)))
                    .collect();
                v.sort_by(|a, b| a.1.cmp(&b.1));
                v
            })
            .unwrap_or_default();
        let mut open = true;
        let mut act = Action::default();
        let palette = ui_palette();
        super::panel::dialog(ctx, "Custom terminal", [760.0, 560.0])
            .id(super::panel::keep_id(
                ctx,
                egui::Id::new("terminal_configurator"),
            ))
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "Build a terminal block: a bar with several clamps, a chain, a distribution comb or a stack of potential levels. Give each level a label, a potential and a colour. The block is saved in the project and can be placed again from Q.",
                );
                let state = &mut self.wb.terminal_config;
                let problems = state.draft.problems(&existing);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(430.0);
                        form(ui, state, &parts, &mut act);
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.set_width(250.0);
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(250.0, 200.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 4.0, palette.sunken);
                        ui.painter().rect_stroke(
                            rect,
                            4.0,
                            egui::Stroke::new(1.0, palette.border_subtle),
                            egui::StrokeKind::Inside,
                        );
                        preview::paint(
                            ui.painter(),
                            rect.shrink(8.0),
                            &state.draft,
                            palette.text_primary,
                            palette.text_secondary,
                            palette.sunken,
                        );
                        ui.add_space(6.0);
                        pins(ui, &state.draft);
                    });
                });
                ui.add_space(6.0);
                for p in &problems {
                    ui.colored_label(palette.error, p);
                }
                if !misfits.is_empty() && problems.is_empty() {
                    let n = misfits.len();
                    ui.colored_label(
                        palette.warning,
                        format!(
                            "{n} {} will be cut to {} {}",
                            if n == 1 { "terminal" } else { "terminals" },
                            misfits[0].allowed,
                            if misfits[0].allowed == 1 {
                                "position"
                            } else {
                                "positions"
                            }
                        ),
                    );
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let ok = problems.is_empty() && has_project;
                    let editing = !state.draft.is_new();
                    if ui
                        .add_enabled(ok, egui::Button::new(if editing { "Update" } else { "Save" }))
                        .clicked()
                    {
                        act.save = Some(false);
                    }
                    if editing
                        && ui
                            .add_enabled(ok, egui::Button::new("Save as new"))
                            .clicked()
                    {
                        act.save = Some(true);
                    }
                });
                if !existing.is_empty() {
                    ui.separator();
                    ui.strong("Saved blocks");
                    for (def, used) in existing.iter().zip(&uses) {
                        ui.horizontal(|ui| {
                            ui.label(&def.name);
                            ui.weak(novo_workflow::palette::block_detail(def));
                            if *used > 0 {
                                ui.weak(format!("{used} used"));
                            }
                            if ui.small_button("Edit").clicked() {
                                act.edit = Some(def.id);
                            }
                            let sure = state.confirm_remove == Some(def.id);
                            let label = if sure { "Sure?" } else { "Remove" };
                            if ui
                                .add_enabled(*used == 0, egui::Button::new(label).small())
                                .on_disabled_hover_text("Terminals still use it")
                                .clicked()
                            {
                                if sure {
                                    act.remove = Some(def.id);
                                } else {
                                    state.confirm_remove = Some(def.id);
                                }
                            }
                        });
                    }
                }
            });
        self.wb.terminal_config.open = open;
        self.apply_terminal_config(act, &existing);
    }

    fn apply_terminal_config(&mut self, act: Action, existing: &[TerminalBlockDef]) {
        if let Some(preset) = act.preset {
            let ui = &mut self.wb.terminal_config;
            // A preset starts a new block; a name the person typed for a
            // block not yet saved stays.
            let name = if ui.name_typed && ui.draft.is_new() && !ui.draft.def.name.trim().is_empty()
            {
                ui.draft.def.name.clone()
            } else {
                unique_name(&preset.name(), existing)
            };
            ui.draft = Draft::from_preset(preset);
            ui.draft.set_name(name);
            ui.name_typed = false;
        }
        if let Some(id) = act.edit
            && let Some(def) = existing.iter().find(|d| d.id == id)
        {
            let ui = &mut self.wb.terminal_config;
            ui.draft = Draft::from_def(def.clone());
            ui.name_typed = true;
            ui.confirm_remove = None;
        }
        if let Some(id) = act.remove {
            self.wb.terminal_config.confirm_remove = None;
            let result = self
                .backend
                .document_mut()
                .map(|d| d.transact("Remove terminal block", |tx| tx.remove_block_def(id)));
            match result {
                Some(Ok(((), changes))) => self.changed_outside_canvas(&changes),
                Some(Err(e)) => self.message(Level::Warning, e.to_string()),
                None => {}
            }
        }
        if let Some(as_new) = act.save {
            let mut draft = self.wb.terminal_config.draft.clone();
            if as_new {
                draft.def.id = TerminalBlockId(0);
                draft.set_name(unique_name(draft.def.name.trim(), existing));
            }
            let result = self
                .backend
                .document_mut()
                .map(|d| d.transact("Save terminal block", |tx| draft.save_and_fix(tx)));
            match result {
                Some(Ok(((id, fixed), changes))) => {
                    self.changed_outside_canvas(&changes);
                    if let Some(def) = self
                        .backend
                        .document()
                        .and_then(|d| d.project().block_def(id))
                    {
                        self.wb.terminal_config.draft = Draft::from_def(def);
                    }
                    self.wb.terminal_config.name_typed = true;
                    let name = self.wb.terminal_config.draft.def.name.clone();
                    let text = if fixed.is_empty() {
                        format!("Saved {name}")
                    } else {
                        format!(
                            "Saved {name}; {} {} cut to {}",
                            fixed.len(),
                            if fixed.len() == 1 {
                                "terminal"
                            } else {
                                "terminals"
                            },
                            fixed[0].allowed
                        )
                    };
                    self.message(Level::Info, text);
                }
                Some(Err(e)) => self.message(Level::Warning, e.to_string()),
                None => {}
            }
        }
    }
}

/// The left side: presets, shape, name and the level rows.
fn form(
    ui: &mut egui::Ui,
    state: &mut TerminalConfigUi,
    parts: &[(novo_core::PartId, String)],
    act: &mut Action,
) {
    ui.horizontal_wrapped(|ui| {
        for p in PRESETS {
            if ui.button(p.name()).clicked() {
                act.preset = Some(p);
            }
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("Shape");
        let mut shape = state.draft.def.shape;
        egui::ComboBox::from_id_salt("terminal_shape")
            .selected_text(shape_name(shape))
            .show_ui(ui, |ui| {
                for s in [
                    BlockShape::Bar,
                    BlockShape::Chain,
                    BlockShape::Comb,
                    BlockShape::Stack,
                ] {
                    ui.selectable_value(&mut shape, s, shape_name(s));
                }
            });
        if shape != state.draft.def.shape {
            state.draft.set_shape(shape);
        }
        ui.label("Name");
        let mut name = state.draft.def.name.clone();
        if ui
            .add(egui::TextEdit::singleline(&mut name).desired_width(150.0))
            .changed()
        {
            state.draft.set_name(name);
            state.name_typed = true;
        }
    });
    if !parts.is_empty() {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("Article");
            let current = state.draft.def.part;
            let shown = current
                .and_then(|id| parts.iter().find(|p| p.0 == id))
                .map_or("none", |p| p.1.as_str());
            let mut pick = current;
            egui::ComboBox::from_id_salt("terminal_block_part")
                .selected_text(shown)
                .width(260.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut pick, None, "none");
                    for (id, name) in parts {
                        ui.selectable_value(&mut pick, Some(*id), name);
                    }
                });
            if pick != current {
                state.draft.set_part(pick);
            }
        });
    }
    ui.add_space(6.0);
    let stack = state.draft.def.shape == BlockShape::Stack;
    let comb = state.draft.def.shape == BlockShape::Comb;
    let chain = state.draft.def.shape == BlockShape::Chain;
    let count = state.draft.def.levels.len();
    let mut remove = None;
    let mut up = None;
    let mut down = None;
    egui::Grid::new("terminal_levels")
        .num_columns(7)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            ui.weak("Level");
            ui.weak("Potential");
            ui.weak("Colour");
            ui.weak(if chain { "" } else { "Feeds" });
            ui.weak(if chain { "Clamps" } else { "Outputs" });
            ui.weak("");
            ui.weak("");
            ui.end_row();
            for i in 0..count {
                let mut label = state.draft.def.levels[i].label.clone();
                if ui
                    .add(egui::TextEdit::singleline(&mut label).desired_width(54.0))
                    .changed()
                {
                    state.draft.set_label(i, label);
                }
                let current = state.draft.def.levels[i].potential;
                let mut chosen = current;
                egui::ComboBox::from_id_salt(("terminal_potential", i))
                    .width(70.0)
                    .selected_text(
                        POTENTIALS
                            .iter()
                            .find(|(p, _)| *p == current)
                            .map_or("None", |(_, n)| *n),
                    )
                    .show_ui(ui, |ui| {
                        for (p, name) in POTENTIALS {
                            ui.selectable_value(&mut chosen, p, name);
                        }
                    });
                if chosen != current {
                    state.draft.set_potential(i, chosen);
                }
                let mut rgb = state.draft.def.levels[i].colour.unwrap_or([128, 128, 128]);
                let had = state.draft.def.levels[i].colour.is_some();
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    state.draft.set_colour(i, Some(rgb));
                } else if had && ui.small_button("none").on_hover_text("No colour").clicked() {
                    state.draft.set_colour(i, None);
                }
                if chain {
                    ui.label("");
                } else {
                    let mut inputs = state.draft.def.levels[i].inputs;
                    ui.add_enabled_ui(!comb, |ui| {
                        ui.add_drag(
                            egui::DragValue::new(&mut inputs).range(0..=novo_core::MAX_OUTPUTS),
                        );
                    });
                    if inputs != state.draft.def.levels[i].inputs {
                        state.draft.set_inputs(i, inputs);
                    }
                }
                let mut outputs = state.draft.def.levels[i].outputs;
                let min = if chain { 2 } else { 1 };
                ui.add_drag(egui::DragValue::new(&mut outputs).range(min..=novo_core::MAX_OUTPUTS));
                if outputs != state.draft.def.levels[i].outputs {
                    state.draft.set_outputs(i, outputs, false);
                }
                if stack {
                    ui.horizontal(|ui| {
                        if ui.small_button("▲").clicked() {
                            up = Some(i);
                        }
                        if ui.small_button("▼").clicked() {
                            down = Some(i);
                        }
                        if count > 2 && ui.small_button("-").clicked() {
                            remove = Some(i);
                        }
                    });
                } else {
                    ui.label("");
                }
                ui.end_row();
            }
        });
    if let Some(i) = up {
        state.draft.move_level(i, -1);
    }
    if let Some(i) = down {
        state.draft.move_level(i, 1);
    }
    if let Some(i) = remove {
        state.draft.remove_level(i);
    }
    if stack {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(count < novo_core::MAX_LEVELS, egui::Button::new("+ Level"))
                .clicked()
            {
                state.draft.add_level();
            }
            if ui.button("Equal outputs").clicked() {
                let n = state.draft.def.levels[0].outputs;
                state.draft.set_outputs(0, n, true);
            }
        });
    }
}

/// The pin names the block will have, under the picture.
fn pins(ui: &mut egui::Ui, draft: &Draft) {
    for level in draft.pin_names("X1") {
        let outs = level
            .outputs
            .iter()
            .map(|p| p.rsplit(':').next().unwrap_or(p))
            .collect::<Vec<_>>()
            .join(" ");
        let head = if level.label.is_empty() {
            String::new()
        } else {
            format!("{}  ", level.label)
        };
        ui.weak(format!("{head}{outs}"));
    }
}
