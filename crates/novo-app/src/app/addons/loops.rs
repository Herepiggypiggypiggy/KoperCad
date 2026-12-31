//! The loops workspace of the PLC kit: every instrument loop of the project in one list, read from
//! and written to the instrument index, with what is wrong or missing next to each loop.

use eframe::egui;
use novo_examples::analog::{
    INDEX_KEY, IndexEntry, IndexSetpoint, IndexSignal, InstrumentIndex, Level,
};

use crate::app::NovoApp;
use crate::app::panel::{self, Panel, Side};

const PANEL: &str = "plc_loops";

/// The open workspace: which loop is being edited and what it holds before it is kept.
#[derive(Default)]
pub(in crate::app) struct Loops {
    pub(in crate::app) selected: Option<String>,
    pub(in crate::app) draft: Option<IndexEntry>,
    /// The project's entry the draft was taken from. When the project's differs from it (undo,
    /// redo, a wizard), the project is right.
    base: Option<IndexEntry>,
    note: String,
}

enum Ask {
    Add,
    Select(String),
    Remove,
    /// Run a tool on the list: the generator and its name.
    Make(&'static str, &'static str),
}

/// What can be made from the list with one press.
const MAKE: [(&str, &str); 3] = [
    ("generate.plc_setpoints", "Alarm and trip list"),
    ("generate.plc_junction_boxes", "Junction box schedule"),
    ("generate.plc_loop_checks", "Loop check sheets"),
];

fn mark(ui: &egui::Ui, level: Level) -> (&'static str, egui::Color32) {
    match level {
        Level::Ok => ("OK", ui.visuals().weak_text_color()),
        Level::Warn => ("Check", ui.visuals().warn_fg_color),
        Level::Fail => ("Wrong", ui.visuals().error_fg_color),
    }
}

fn number(ui: &mut egui::Ui, label: &str, value: &mut f64, unit: &str) {
    ui.label(label);
    let mut field = novo_theme::kit::NumberField::new(value).step(0.1);
    if !unit.is_empty() {
        field = field.unit(unit);
    }
    ui.horizontal(|ui| {
        ui.add(field);
    });
    ui.end_row();
}

fn form(ui: &mut egui::Ui, e: &mut IndexEntry) {
    let unit = e.unit.clone();
    egui::Grid::new("loop_form").num_columns(2).show(ui, |ui| {
        ui.label("Tag");
        ui.text_edit_singleline(&mut e.tag);
        ui.end_row();
        ui.label("Service");
        ui.text_edit_singleline(&mut e.service);
        ui.end_row();
        ui.label("Unit");
        ui.text_edit_singleline(&mut e.unit);
        ui.end_row();
        number(ui, "Range from", &mut e.low, &unit);
        number(ui, "Range to", &mut e.high, &unit);
    });
    limits(ui, e);
    egui::Grid::new("loop_wiring")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Signal");
            ui.horizontal_wrapped(|ui| {
                for s in IndexSignal::ALL {
                    ui.selectable_value(&mut e.signal, s, s.words());
                }
            });
            ui.end_row();
            ui.label("Wires");
            ui.horizontal(|ui| {
                for n in [2, 3, 4] {
                    ui.selectable_value(&mut e.wires, n, n.to_string());
                }
            });
            ui.end_row();
            number(ui, "Cable length", &mut e.length_m, "m");
            number(ui, "Cross section", &mut e.mm2, "mm2");
            number(ui, "Accuracy", &mut e.accuracy_pct, "%");
            ui.label("Junction box");
            ui.text_edit_singleline(&mut e.junction);
            ui.end_row();
        });
}

fn limits(ui: &mut egui::Ui, e: &mut IndexEntry) {
    let unit = e.unit.clone();
    ui.strong("Alarms and trips");
    let mut drop = None;
    for (i, s) in e.setpoints.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            for limit in ["LL", "L", "H", "HH"] {
                ui.selectable_value(&mut s.limit, limit.to_owned(), limit);
            }
            let mut field = novo_theme::kit::NumberField::new(&mut s.value).step(0.1);
            if !unit.is_empty() {
                field = field.unit(&unit);
            }
            ui.add(field);
            ui.checkbox(&mut s.trip, "Trip");
            if ui.button("Remove").clicked() {
                drop = Some(i);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Hysteresis");
            let mut field = novo_theme::kit::NumberField::new(&mut s.hysteresis)
                .range(0.0..=f64::MAX)
                .step(0.1);
            if !unit.is_empty() {
                field = field.unit(&unit);
            }
            ui.add(field);
            ui.label("Delay");
            ui.add(
                novo_theme::kit::NumberField::new(&mut s.delay_s)
                    .range(0.0..=f64::MAX)
                    .step(1.0)
                    .unit("s"),
            );
        });
    }
    if let Some(i) = drop {
        e.setpoints.remove(i);
    }
    if ui.button("Add a limit").clicked() {
        let span = e.high - e.low;
        e.setpoints.push(IndexSetpoint {
            limit: "H".into(),
            value: e.low + span * 0.8,
            hysteresis: span.abs() * 0.01,
            delay_s: 0.0,
            trip: false,
        });
    }
}

fn body(ui: &mut egui::Ui, state: &mut Loops, index: &InstrumentIndex) -> Option<Ask> {
    let mut ask = None;
    let findings = index.findings();
    if index.entries.is_empty() {
        ui.label("No loops yet. Add one here, or draw an instrument list with the PLC kit.");
    }
    egui::Grid::new("loop_list").striped(true).show(ui, |ui| {
        for e in &index.entries {
            let level = findings
                .iter()
                .filter(|f| f.tag == e.tag)
                .map(|f| f.level)
                .max()
                .unwrap_or(Level::Ok);
            let chosen = state.selected.as_deref() == Some(e.tag.as_str());
            if ui.selectable_label(chosen, &e.tag).clicked() {
                ask = Some(Ask::Select(e.tag.clone()));
            }
            ui.label(&e.service);
            ui.label(if e.signal == IndexSignal::Digital {
                e.signal.words().to_owned()
            } else {
                format!("{} to {} {}", e.low, e.high, e.unit)
            });
            let (word, color) = mark(ui, level);
            ui.colored_label(color, word);
            ui.end_row();
        }
    });
    ui.horizontal(|ui| {
        if ui.button("Add a loop").clicked() {
            ask = Some(Ask::Add);
        }
        if state.draft.is_some() && ui.button("Remove this loop").clicked() {
            ask = Some(Ask::Remove);
        }
    });
    if !index.entries.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Make:");
            for (id, name) in MAKE {
                if ui.button(name).clicked() {
                    ask = Some(Ask::Make(id, name));
                }
            }
        });
    }
    if !state.note.is_empty() {
        ui.colored_label(ui.visuals().warn_fg_color, &state.note);
    }
    if let Some(draft) = state.draft.as_mut() {
        ui.separator();
        for f in findings
            .iter()
            .filter(|f| Some(&f.tag) == state.selected.as_ref())
        {
            let (_, color) = mark(ui, f.level);
            ui.colored_label(color, &f.text);
        }
        form(ui, draft);
    }
    ask
}

/// A tag that no loop has yet: B1, B2 and so on.
fn free_tag(index: &InstrumentIndex) -> String {
    (1..)
        .map(|n| format!("B{n}"))
        .find(|t| index.entry(t).is_none())
        .unwrap_or_default()
}

impl NovoApp {
    /// The instrument index of the open project, or why it cannot be read.
    fn read_instrument_index(&self) -> Result<InstrumentIndex, String> {
        let Some(novo_core::Value::Text(t)) = self
            .backend
            .document()
            .and_then(|d| d.project().info().properties.get(INDEX_KEY))
        else {
            return Ok(InstrumentIndex::default());
        };
        InstrumentIndex::from_json(t).map_err(|e| e.to_string())
    }

    /// The instrument index of the open project; empty when there is none or it cannot be read.
    pub(in crate::app) fn instrument_index(&self) -> InstrumentIndex {
        self.read_instrument_index().unwrap_or_default()
    }

    /// Keeps the index in the open project, as one undo step. A list that cannot be read is left
    /// as it is.
    pub(in crate::app) fn keep_instrument_index(&mut self, label: &str, index: &InstrumentIndex) {
        if self.backend.document().is_none() {
            return;
        }
        match self.read_instrument_index() {
            Ok(kept) if *index == kept => {}
            Ok(_) => {
                let json = index.to_json();
                self.edit_project(label, |tx| {
                    novo_checks::standards::set_info_property(tx, INDEX_KEY, Some(json.into()))
                });
            }
            Err(e) => self.message(
                crate::app::Level::Error,
                format!("The loop list was left as it is: {e}"),
            ),
        }
    }

    /// Writes the loop being edited into the index. A tag that is empty or taken is not kept.
    fn keep_loop_draft(&mut self, state: &mut Loops) {
        let (Some(old), Some(draft)) = (state.selected.clone(), state.draft.clone()) else {
            return;
        };
        let mut index = self.instrument_index();
        let Some(i) = index.entries.iter().position(|e| e.tag == old) else {
            // undone or removed elsewhere
            state.selected = None;
            state.draft = None;
            return;
        };
        if state.base.as_ref() != Some(&index.entries[i]) {
            // changed elsewhere since the draft was taken: do not write the old one over it
            state.draft = Some(index.entries[i].clone());
            state.base = state.draft.clone();
            return;
        }
        if index.entries[i] == draft {
            state.note.clear();
            return;
        }
        if draft.tag.trim().is_empty() || (draft.tag != old && index.entry(&draft.tag).is_some()) {
            state.note = "Not kept: the tag is empty or another loop has it.".into();
            return;
        }
        state.note.clear();
        state.selected = Some(draft.tag.clone());
        state.base = Some(draft.clone());
        index.entries[i] = draft;
        self.keep_instrument_index("Edit loop", &index);
    }

    /// Opens the loop `tag`, keeping what was typed into the one open before.
    pub(in crate::app) fn select_loop(&mut self, state: &mut Loops, tag: &str) {
        // a tag that cannot be kept must not take the other typed fields with it
        let index = self.instrument_index();
        if let (Some(old), Some(draft)) = (&state.selected, &mut state.draft)
            && (draft.tag.trim().is_empty()
                || (draft.tag != *old && index.entry(&draft.tag).is_some()))
        {
            draft.tag = old.clone();
        }
        self.keep_loop_draft(state);
        if let Some(e) = self.instrument_index().entry(tag) {
            state.selected = Some(e.tag.clone());
            state.draft = Some(e.clone());
            state.base = Some(e.clone());
        }
    }

    /// Draws the loops workspace while it is open.
    pub(super) fn draw_loops(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.wb.addons.loops.take() else {
            return;
        };
        if panel::take_closed(ctx, PANEL) {
            return;
        }
        let has_project = self.backend.document().is_some();
        let readable = self.read_instrument_index();
        let index = readable.clone().unwrap_or_default();
        // while nothing is being typed or dragged, the draft follows the project (undo, redo)
        let busy = ctx.egui_wants_keyboard_input() || ctx.input(|i| i.pointer.any_down());
        if !busy && let Some(tag) = &state.selected {
            match (index.entry(tag), &state.draft) {
                (None, _) => {
                    state.selected = None;
                    state.draft = None;
                }
                (Some(kept), draft) => {
                    if draft.is_none() || state.base.as_ref() != Some(kept) {
                        state.draft = Some(kept.clone());
                        state.base = Some(kept.clone());
                    }
                }
            }
        }
        let mut ask = None;
        Panel::new(
            PANEL,
            "Instrument loops",
            ctx.content_rect(),
            Side::BottomRight,
            520.0,
        )
        .closable()
        .scrolls()
        .show(ctx, |ui| {
            if let Err(e) = &readable {
                ui.colored_label(ui.visuals().error_fg_color, e);
            } else if has_project {
                ask = body(ui, &mut state, &index);
            } else {
                ui.label("Open or start a project to keep a list of loops.");
            }
        });
        let mut index = index;
        match ask {
            Some(Ask::Select(tag)) => self.select_loop(&mut state, &tag),
            Some(Ask::Add) => {
                self.keep_loop_draft(&mut state);
                index = self.instrument_index();
                let tag = free_tag(&index);
                let new = IndexEntry {
                    tag: tag.clone(),
                    high: 100.0,
                    unit: "%".into(),
                    wires: 2,
                    length_m: 50.0,
                    mm2: 0.75,
                    ..IndexEntry::default()
                };
                index.entries.push(new.clone());
                self.keep_instrument_index("Add loop", &index);
                state.selected = Some(tag);
                state.base = Some(new.clone());
                state.draft = Some(new);
            }
            Some(Ask::Remove) => {
                if let Some(tag) = state.selected.take() {
                    index.entries.retain(|e| e.tag != tag);
                    state.draft = None;
                    self.keep_instrument_index("Remove loop", &index);
                }
            }
            Some(Ask::Make(id, name)) => {
                self.keep_loop_draft(&mut state);
                self.run_generator(id, &Default::default(), name);
            }
            None => {
                let busy = ctx.egui_wants_keyboard_input() || ctx.input(|i| i.pointer.any_down());
                if !busy {
                    self.keep_loop_draft(&mut state);
                }
            }
        }
        self.wb.addons.loops = Some(state);
    }
}
