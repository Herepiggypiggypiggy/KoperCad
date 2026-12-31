//! The wire panel: what the inspector shows when wires are selected. The
//! colour and cross-section are the facts the standards checks read; the
//! installation method, insulation and grouping are what a conductor's
//! current-carrying capacity depends on (IEC 60364-5-52). Each edit applies
//! to every selected wire and is one undo step.

use eframe::egui;
use novo_checks::calc_view::inputs as calc;
use novo_checks::standards::keys;
use novo_core::{Project, Tx, Value, Wire, WireId};
use novo_theme::widgets;

use crate::app::NovoApp;
use crate::app::inspector::INSPECTOR_WIDTH;

/// What the panel shows for one wire.
#[derive(Debug, Clone, PartialEq, Default)]
pub(in crate::app) struct WireFacts {
    pub number: String,
    pub colour: String,
    pub section: String,
    /// `B1`, `B2`, `C`, or empty for none stated.
    pub method: String,
    /// `PVC`, `XLPE`, or empty for the default.
    pub insulation: String,
    pub grouped: String,
    /// Run length in metres, empty when none stated.
    pub length: String,
    /// Design current in amperes, empty when none stated.
    pub load: String,
    /// Stated termination of end A and B (`ring M5`), empty for the proposal.
    pub term_a: String,
    pub term_b: String,
    /// Text printed on the sleeve, empty for the wire number.
    pub sleeve: String,
}

fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::Text(t)) => t.clone(),
        Some(Value::Int(i)) => i.to_string(),
        Some(Value::Float(f)) => f.to_string(),
        _ => String::new(),
    }
}

/// The facts of a wire as the model holds them (its own properties; a cable
/// core's values apply to the checks when the wire states none).
pub(in crate::app) fn facts(project: &Project, wire: WireId) -> Option<WireFacts> {
    let w = project.wire(wire)?;
    Some(WireFacts {
        number: w.number.clone().unwrap_or_default(),
        colour: w.color.clone().unwrap_or_default(),
        section: w
            .cross_section_mm2
            .map(|s| s.to_string())
            .unwrap_or_default(),
        method: text_of(w.properties.get(keys::INSTALLATION_METHOD)),
        insulation: text_of(w.properties.get(keys::INSULATION)),
        grouped: text_of(w.properties.get(keys::GROUPED_CIRCUITS)),
        length: text_of(w.properties.get(calc::LENGTH_M)),
        load: text_of(w.properties.get(calc::LOAD_CURRENT_A)),
        term_a: text_of(w.properties.get(novo_reports::TERMINATION_A_KEY)),
        term_b: text_of(w.properties.get(novo_reports::TERMINATION_B_KEY)),
        sleeve: text_of(w.properties.get(novo_reports::SLEEVE_TEXT_KEY)),
    })
}

/// One edit of the panel.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) enum WireEdit {
    Colour(String),
    /// Cross-section in mm²; empty clears it.
    Section(String),
    Method(String),
    Insulation(String),
    Grouped(String),
    /// Run length in metres; empty clears it.
    Length(String),
    /// Design (load) current in amperes; empty clears it.
    Load(String),
    /// Termination of end A or B as stored (`ring M5`); empty clears it.
    TerminationA(String),
    TerminationB(String),
    /// Sleeve text; empty prints the wire number again.
    Sleeve(String),
}

impl WireEdit {
    /// The id of the field this edit comes from.
    pub(in crate::app) fn field(&self) -> &'static str {
        match self {
            WireEdit::Colour(_) => "wire_colour",
            WireEdit::Section(_) => "wire_section",
            WireEdit::Method(_) => "wire_method",
            WireEdit::Insulation(_) => "wire_insulation",
            WireEdit::Grouped(_) => "wire_grouped",
            WireEdit::Length(_) => "wire_length",
            WireEdit::Load(_) => "wire_load",
            WireEdit::TerminationA(_) => "wire_size_a",
            WireEdit::TerminationB(_) => "wire_size_b",
            WireEdit::Sleeve(_) => "wire_sleeve",
        }
    }
}

/// The IEC 60757 colour codes of a conductor.
const COLOUR_CODES: [&str; 13] = [
    "BK", "BN", "RD", "OG", "YE", "GN", "BU", "VT", "GY", "WH", "PK", "TQ", "GNYE",
];

/// A conductor colour as IEC 60757 codes (`BK`, `GNYE`, a two-colour mix
/// such as `BNWH`): upper-cased, or an error naming what is accepted.
/// Empty clears the colour.
fn colour_code(text: &str) -> Result<String, String> {
    let code = text
        .trim()
        .to_ascii_uppercase()
        .replace(['/', '-', ' '], "");
    let mut rest = code.as_str();
    while !rest.is_empty() {
        // GNYE first: it starts like GN.
        let Some(found) = COLOUR_CODES.iter().rev().find(|c| rest.starts_with(**c)) else {
            return Err(format!(
                "\"{}\" is not a colour code; use {}",
                text.trim(),
                COLOUR_CODES.join(", ")
            ));
        };
        rest = &rest[found.len()..];
    }
    Ok(code)
}

/// A decimal number typed as `12`, `12.5` or `12,5`; empty is `None`.
/// "1,000" is refused: it reads as one thousand to some people and as one
/// to others.
pub(in crate::app) fn decimal(text: &str) -> Result<Option<f64>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if let Some((whole, frac)) = text.split_once(',')
        && !text.contains('.')
        && !whole.is_empty()
        && frac.len() == 3
        && frac.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(format!(
            "\"{text}\" could be {whole}.{frac} or {whole}{frac}: write the decimal point as a dot"
        ));
    }
    match text.replace(',', ".").parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(Some(v)),
        _ => Err(format!("\"{text}\" is not a number")),
    }
}

/// A number from `min` to `max` as a float; empty clears it. The range keeps
/// a typo (1e9, 0.0001) from being stored as a real value.
fn in_range(text: &str, what: &str, min: f64, max: f64) -> Result<Option<f64>, String> {
    match decimal(text)? {
        None => Ok(None),
        Some(v) if (min..=max).contains(&v) => Ok(Some(v)),
        Some(_) => Err(format!(
            "\"{}\" is not {what}: between {min} and {max}",
            text.trim()
        )),
    }
}

/// A positive number as a property value; empty clears it.
fn positive(text: &str, what: &str, max: f64) -> Result<Option<Value>, String> {
    Ok(in_range(text, what, f64::MIN_POSITIVE, max)?.map(Value::Float))
}

/// The longest free text a field takes (sleeve text, a termination size).
const MAX_TEXT: usize = 64;

/// Applies an edit to wires. Errors name what could not be read.
pub(in crate::app) fn apply(
    tx: &mut Tx<'_>,
    wires: &[WireId],
    edit: &WireEdit,
) -> Result<(), String> {
    for &wire in wires {
        match edit {
            WireEdit::Colour(text) => {
                let text = colour_code(text)?;
                tx.update::<Wire>(wire, |w| w.color = (!text.is_empty()).then(|| text.clone()))
                    .map_err(|e| e.to_string())?;
            }
            WireEdit::Section(text) => {
                let value = in_range(text, "a cross-section in mm²", 0.05, 1000.0)?;
                tx.update::<Wire>(wire, |w| w.cross_section_mm2 = value)
                    .map_err(|e| e.to_string())?;
            }
            WireEdit::TerminationA(text) => {
                set_text(tx, wire, novo_reports::TERMINATION_A_KEY, text)?;
            }
            WireEdit::TerminationB(text) => {
                set_text(tx, wire, novo_reports::TERMINATION_B_KEY, text)?;
            }
            WireEdit::Sleeve(text) => set_text(tx, wire, novo_reports::SLEEVE_TEXT_KEY, text)?,
            WireEdit::Method(text) => set_text(tx, wire, keys::INSTALLATION_METHOD, text)?,
            WireEdit::Insulation(text) => set_text(tx, wire, keys::INSULATION, text)?,
            WireEdit::Length(text) => {
                let value = positive(text, "a length in metres", 5000.0)?;
                tx.set_property(wire, calc::LENGTH_M, value)
                    .map_err(|e| e.to_string())?;
            }
            WireEdit::Load(text) => {
                let value = positive(text, "a current in amperes", 10_000.0)?;
                tx.set_property(wire, calc::LOAD_CURRENT_A, value)
                    .map_err(|e| e.to_string())?;
            }
            WireEdit::Grouped(text) => {
                let text = text.trim();
                let value = if text.is_empty() {
                    None
                } else {
                    match text.parse::<i64>() {
                        Ok(n) if (1..=100).contains(&n) => Some(Value::Int(n)),
                        _ => {
                            return Err(format!(
                                "\"{text}\" is not a number of circuits: 1 to 100"
                            ));
                        }
                    }
                };
                tx.set_property(wire, keys::GROUPED_CIRCUITS, value)
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

fn set_text(tx: &mut Tx<'_>, wire: WireId, key: &str, text: &str) -> Result<(), String> {
    let text = text.trim();
    if text.chars().count() > MAX_TEXT {
        return Err(format!("at most {MAX_TEXT} characters"));
    }
    tx.set_property(
        wire,
        key,
        (!text.is_empty()).then(|| Value::Text(text.to_owned())),
    )
    .map_err(|e| e.to_string())
}

/// The panel's text fields while they are edited.
#[derive(Debug, Default)]
pub(in crate::app) struct WirePanel {
    pub(in crate::app) wire: Option<WireId>,
    pub(in crate::app) number: String,
    colour: String,
    section: String,
    grouped: String,
    length: String,
    load: String,
    sleeve: String,
    size_a: String,
    size_b: String,
    /// The fields whose last edit was refused, each with its flag.
    pub(in crate::app) errors: crate::app::flags::wiring::FieldFlags,
}

const METHODS: [(&str, &str); 4] = [
    ("", "Not stated"),
    ("B1", "B1: single cores in conduit"),
    ("B2", "B2: multicore in conduit"),
    ("C", "C: clipped or on a tray"),
];

/// The size part of a stored termination (`ring M5` gives `M5`).
fn term_size(stored: &str) -> String {
    novo_reports::Termination::parse(stored)
        .map(|t| t.size)
        .unwrap_or_default()
}

/// One end's termination: the kind from a list ("Proposed" clears it) and
/// the size beside it. Either change stores `kind size`.
#[allow(clippy::too_many_arguments)]
fn termination_row(
    ui: &mut egui::Ui,
    edits: &mut Vec<WireEdit>,
    label: &str,
    id: &str,
    stored: &str,
    size: &mut String,
    end_b: bool,
    fields: &mut crate::app::flags::wiring::Fields,
) {
    use novo_reports::{Termination, TerminationKind};
    let wrap = move |text: String| {
        if end_b {
            WireEdit::TerminationB(text)
        } else {
            WireEdit::TerminationA(text)
        }
    };
    let current = Termination::parse(stored);
    ui.horizontal(|ui| {
        ui.label(label);
        let mut names: Vec<&str> = vec!["Proposed"];
        names.extend(TerminationKind::PICKABLE.iter().map(|k| k.label()));
        let mut at = current.as_ref().map_or(0, |t| {
            TerminationKind::PICKABLE
                .iter()
                .position(|k| *k == t.kind)
                .map_or(0, |i| i + 1)
        });
        if novo_theme::kit::dropdown_sized(ui, format!("{id}_kind"), &mut at, &names, 110.0).1 {
            match at
                .checked_sub(1)
                .and_then(|i| TerminationKind::PICKABLE.get(i))
            {
                None => {
                    size.clear();
                    edits.push(wrap(String::new()));
                }
                Some(kind) => edits.push(wrap(Termination::new(*kind, size).stored())),
            }
        }
        if let Some(t) = current.as_ref().filter(|t| t.kind != TerminationKind::Bare) {
            let hint = match t.kind {
                TerminationKind::Ferrule => "A1.5-10",
                TerminationKind::Spade => "6.3",
                _ => "M5",
            };
            let r = ui.add(
                egui::TextEdit::singleline(size)
                    .id(egui::Id::new(id))
                    .hint_text(format!("e.g. {hint}"))
                    .desired_width(70.0),
            );
            if should_commit(r.lost_focus(), size, &term_size(stored)) {
                edits.push(wrap(Termination::new(t.kind, size).stored()));
            }
        }
        fields.mark(ui, id);
    });
    fields.why(ui, id);
}

/// Whether leaving a field commits: only when its text really changed, so
/// tabbing through never overwrites other selected wires or makes an empty
/// undo step.
pub(in crate::app) fn should_commit(lost_focus: bool, value: &str, shown: &str) -> bool {
    lost_focus && value.trim() != shown.trim()
}

/// A labelled text field whose edit is committed when it loses focus.
#[allow(clippy::too_many_arguments)]
fn text_row(
    ui: &mut egui::Ui,
    edits: &mut Vec<WireEdit>,
    label: &str,
    id: &str,
    value: &mut String,
    shown: &str,
    hint: &str,
    edit: fn(String) -> WireEdit,
    fields: &mut crate::app::flags::wiring::Fields,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        let r = ui.add(
            egui::TextEdit::singleline(value)
                .id(egui::Id::new(id))
                // An example, worded as one: a bare grey "20" reads as a default.
                .hint_text(format!("e.g. {hint}"))
                .desired_width(130.0),
        );
        let anchor = match id {
            "wire_length" => Some("wire.length"),
            "wire_section" => Some("wire.section"),
            "wire_load" => Some("wire.load"),
            _ => None,
        };
        if let Some(anchor) = anchor {
            crate::app::field_anchors::note(ui.ctx(), anchor, r.rect);
        }
        if should_commit(r.lost_focus(), value, shown) {
            edits.push(edit(value.clone()));
        }
        fields.mark(ui, id);
    });
    fields.why(ui, id);
}

impl NovoApp {
    /// Draws the wire panel for the selected wires; false when no wire is
    /// selected.
    pub(in crate::app) fn wire_panel(&mut self, ctx: &egui::Context, canvas: egui::Rect) -> bool {
        let mut wires = self.selected_wires();
        // A click on a wire's line picks one run of it (never the whole wire), and the panel
        // still shows that wire: otherwise the wire Inspector would open only from the number
        // or a double click (lesson walk AC-18, pump station wire 16).
        // Not while the net class overlay is on: its own panel works on the picked run.
        if wires.is_empty()
            && !self.wb.emc_sch.on
            && self.selection().is_empty()
            && let Some(w) = self
                .canvas
                .schematic_ref()
                .and_then(|view| view.picked_wire_part())
        {
            wires.push(w);
        }
        let Some(&first) = wires.first() else {
            self.wire_fields_clear();
            return false;
        };
        let Some(shown) = self
            .backend
            .document()
            .and_then(|d| facts(d.project(), first))
        else {
            return false;
        };
        if self.wb.wire_panel.wire != Some(first) {
            self.wire_fields_clear();
        }
        let panel = &mut self.wb.wire_panel;
        // Another wire: every box is filled afresh, whatever was in it.
        let fresh = panel.wire != Some(first);
        if fresh {
            *panel = WirePanel {
                wire: Some(first),
                ..WirePanel::default()
            };
        }
        let locked = self
            .backend
            .document()
            .is_some_and(|d| novo_numbering::is_locked(d.project(), first));
        let panel = &mut self.wb.wire_panel;
        for (id, field, value) in [
            ("wire_number", &mut panel.number, &shown.number),
            ("wire_colour", &mut panel.colour, &shown.colour),
            ("wire_section", &mut panel.section, &shown.section),
            ("wire_grouped", &mut panel.grouped, &shown.grouped),
            ("wire_length", &mut panel.length, &shown.length),
            ("wire_load", &mut panel.load, &shown.load),
            ("wire_sleeve", &mut panel.sleeve, &shown.sleeve),
            ("wire_size_a", &mut panel.size_a, &term_size(&shown.term_a)),
            ("wire_size_b", &mut panel.size_b, &term_size(&shown.term_b)),
        ] {
            if fresh || !crate::app::inspector::still_typing(ctx, egui::Id::new(id)) {
                field.clone_from(value);
            }
        }
        let mut edits: Vec<WireEdit> = Vec::new();
        let mut number = panel.number.clone();
        let mut number_edit: Option<Option<String>> = None;
        let (mut colour, mut section, mut grouped, mut length, mut load) = (
            panel.colour.clone(),
            panel.section.clone(),
            panel.grouped.clone(),
            panel.length.clone(),
            panel.load.clone(),
        );
        let (mut sleeve, mut size_a, mut size_b) = (
            panel.sleeve.clone(),
            panel.size_a.clone(),
            panel.size_b.clone(),
        );
        let mut method = shown.method.clone();
        let mut insulation = shown.insulation.clone();
        let mut fields =
            crate::app::flags::wiring::Fields::of(&self.wb.flags.store, &self.wb.wire_panel.errors);
        crate::app::panel::Panel::new(
            "inspector",
            "Inspector",
            canvas,
            crate::app::panel::Side::Right,
            INSPECTOR_WIDTH,
        )
        .above_card()
        .dockable()
        .fixed_open()
        .show(ctx, |ui| {
                    crate::app::window_help::add(
                        ui.ctx(),
                        "The selected wire or wires: number, cross-section, colour, insulation and \
route. A change applies to everything selected and is one undo step.",
                    );
                    ui.heading(if wires.len() > 1 {
                        crate::app::count_words::wires(wires.len())
                    } else if shown.number.is_empty() {
                        "Wire".to_owned()
                    } else {
                        format!("Wire {}", shown.number)
                    });
                    if wires.len() == 1 {
                        widgets::section_label(ui, "Number");
                        ui.horizontal(|ui| {
                            ui.label("Wire number");
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut number)
                                    .id(egui::Id::new("wire_number"))
                                    .hint_text("e.g. 105")
                                    .desired_width(90.0),
                            );
                            if should_commit(r.lost_focus(), &number, &shown.number) {
                                number_edit = Some(Some(number.clone()));
                            }
                            if locked
                                && ui
                                    .small_button("Unlock")
                                    .on_hover_text("Numbering runs may change this number again")
                                    .clicked()
                            {
                                number_edit = Some(None);
                            }
                        });
                        ui.weak(if locked {
                            "Fixed by hand: numbering runs leave it alone."
                        } else {
                            "Type a number to fix it; numbering runs then leave it alone."
                        });
                    }
                    widgets::section_label(ui, "Conductor");
                    text_row(ui, &mut edits, "Colour", "wire_colour", &mut colour, &shown.colour, "BK, BU, GNYE", WireEdit::Colour, &mut fields);
                    text_row(ui, &mut edits, "Section mm²", "wire_section", &mut section, &shown.section, "2.5", WireEdit::Section, &mut fields);
                    widgets::section_label(ui, "Wire ends");
                    for (label, id, stored, size, end_b) in [
                        ("End A", "wire_size_a", &shown.term_a, &mut size_a, false),
                        ("End B", "wire_size_b", &shown.term_b, &mut size_b, true),
                    ] {
                        termination_row(ui, &mut edits, label, id, stored, size, end_b, &mut fields);
                    }
                    text_row(ui, &mut edits, "Sleeve text", "wire_sleeve", &mut sleeve, &shown.sleeve, "L1.1", WireEdit::Sleeve, &mut fields);
                    crate::app::dialog_ui::explained(ui, "Termination and sleeve text", "How each end is finished: ferrule, ring, fork, spade, pin or bare, and its size (M5, 6.3). Blank is what the bench proposes: a ferrule when the size is known. The crimp list in Reports > Bench output counts them. Sleeve text is printed on the sleeve instead of the wire number; the wire number stays in the schedules. End A is the end the wire list names first.");
                    widgets::section_label(ui, "Current-carrying capacity");
                    ui.horizontal(|ui| {
                        ui.label("Installation");
                        let choices: Vec<(String, &str)> =
                            METHODS.iter().map(|(k, l)| ((*k).to_owned(), *l)).collect();
                        if novo_theme::kit::dropdown_of_sized(ui, "wire_method", &mut method, &choices, 200.0) {
                            edits.push(WireEdit::Method(method.clone()));
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Insulation");
                        let choices = [(String::new(), "PVC (default)"), ("XLPE".to_owned(), "XLPE")];
                        if novo_theme::kit::dropdown_of_sized(ui, "wire_insulation", &mut insulation, &choices, 140.0) {
                            edits.push(WireEdit::Insulation(insulation.clone()));
                        }
                    });
                    text_row(ui, &mut edits, "Grouped circuits", "wire_grouped", &mut grouped, &shown.grouped, "1", WireEdit::Grouped, &mut fields);
                    widgets::section_label(ui, "Calculation inputs");
                    text_row(ui, &mut edits, "Length m", "wire_length", &mut length, &shown.length, "20", WireEdit::Length, &mut fields);
                    text_row(ui, &mut edits, "Load current A", "wire_load", &mut load, &shown.load, "14", WireEdit::Load, &mut fields);
                    crate::app::dialog_ui::explained(ui, "Blank means unknown, never guessed", "Voltage drop, cable rating and disconnection time are calculated from these (Check > Calculations). Blank means unknown, never guessed.");
                    crate::app::dialog_ui::explained(ui, "No installation method: not rated, never guessed", "The standards check reads these. A wire with no installation method is not rated, never guessed; set a default for the project in Standards check.");


            });
        self.flush_field_anchors(ctx);
        let panel = &mut self.wb.wire_panel;
        (panel.number, panel.colour, panel.section, panel.grouped) =
            (number, colour, section, grouped);
        (panel.length, panel.load) = (length, load);
        (panel.sleeve, panel.size_a, panel.size_b) = (sleeve, size_a, size_b);
        match number_edit {
            Some(Some(text)) => {
                self.learn_command("wires.set_number");
                self.set_wire_number(Some(&text));
            }
            Some(None) => {
                self.learn_command("wires.unlock_number");
                self.unlock_wire_number();
            }
            None => {}
        }
        for edit in edits {
            let Some(doc) = self.backend.document_mut() else {
                break;
            };
            match doc.transact("Edit wires", |tx| {
                apply(tx, &wires, &edit).map_err(novo_core::ModelError::Format)
            }) {
                Ok(((), changes)) => {
                    self.wire_field_clear(edit.field());
                    self.changed_outside_canvas(&changes);
                }
                // The refusal is a triangle on the field, not a toast.
                Err(e) => self.wire_field_flag(edit.field(), "Wire edit refused", e.to_string()),
            }
        }
        if let Some(asked) = fields.asked {
            self.wb.flags.open = Some(asked);
        }
        true
    }
}

#[cfg(test)]
mod colour_tests {
    use super::colour_code;

    #[test]
    fn a_colour_is_an_iec_code_or_a_mix_of_them() {
        assert_eq!(colour_code("bk").unwrap(), "BK");
        assert_eq!(colour_code(" GNYE ").unwrap(), "GNYE");
        assert_eq!(colour_code("bn/wh").unwrap(), "BNWH");
        assert_eq!(colour_code("").unwrap(), "");
        let err = colour_code("xx").unwrap_err();
        assert!(err.contains("\"xx\"") && err.contains("BU"), "{err}");
        assert!(colour_code("BKX").is_err());
    }
}

#[cfg(test)]
mod range_tests {
    use super::{decimal, in_range};

    #[test]
    fn typed_magnitudes_stay_in_a_believable_range() {
        assert_eq!(in_range("2,5", "a section", 0.05, 1000.0), Ok(Some(2.5)));
        assert_eq!(in_range("", "a section", 0.05, 1000.0), Ok(None));
        for bad in ["1e9", "0.0001", "99999", "-1", "0", "abc", "NaN", "inf"] {
            assert!(in_range(bad, "a section", 0.05, 1000.0).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_thousands_comma_is_not_guessed() {
        assert!(decimal("1,000").is_err());
        assert_eq!(decimal("1,5"), Ok(Some(1.5)));
        assert_eq!(decimal("1,0000"), Ok(Some(1.0)));
        assert_eq!(decimal("1.000"), Ok(Some(1.0)));
    }
}
