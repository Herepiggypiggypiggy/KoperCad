//! Autopilot window: Edit > Autopilot, and the "Autopilot" button in the
//! Bench output's "Before you print" list.
//!
//! Shows what the program would fill in (sizes, colours, wire numbers), each
//! with the reason from the calculations, so the person accepts row by row or
//! all at once. Nothing is written until then, and what is written is one
//! undo step. The engine is `novo_reports::autopilot`.

use std::collections::BTreeSet;

use eframe::egui;
use novo_checks::calc::tables::TableSet;
use novo_core::Value;
use novo_numbering::{Mode, Reason, Scheme, Scope};
use novo_reports::autopilot::{self, Autopilot, Basis, Change, Group, Proposal, Ready};
use novo_reports::wire_rules::{self, ColourClass, Preset, WireRules};
use novo_reports::{FerruleStandard, wire_cut_jobs_with};

use super::{Level, NovoApp};

/// The window's state: the plan being reviewed and which rows are ticked.
pub(super) struct AutopilotState {
    plan: Autopilot,
    ready: Ready,
    ticked: BTreeSet<usize>,
    /// The plan grouped by protective device.
    groups: Vec<Group>,
    /// Where "Accept all" was drawn this frame, for the lesson pointer.
    accept_rect: Option<egui::Rect>,
}

/// The rows ticked when the list opens: everything but the assumed ones,
/// which a person has to tick on purpose.
pub(super) fn default_ticked(plan: &Autopilot) -> BTreeSet<usize> {
    plan.proposals
        .iter()
        .filter(|p| p.basis != Basis::Assumed)
        .map(|p| p.id)
        .collect()
}

/// Builds the plan for the project: sizes and colours from the calculations,
/// wire numbers from the project's numbering scheme.
pub(super) fn build(project: &novo_core::Project, has_plate: bool) -> (Autopilot, Ready) {
    let standard = FerruleStandard::of(project);
    let jobs = wire_cut_jobs_with(project, &standard);
    let mut plan = autopilot::plan(project, &TableSet::builtin(), &jobs);
    let scheme = Scheme::load(project);
    let numbers = novo_numbering::plan(project, &scheme, Mode::Fill, &Scope::Project);
    let extra: Vec<Proposal> = numbers
        .changed_groups()
        .filter_map(|g| {
            let new = g.new.clone()?;
            let potential = g
                .potential
                .as_deref()
                .map(|p| format!(" on {p}"))
                .unwrap_or_default();
            let why = match g.reason {
                Reason::New => format!(
                    "no number yet: the next free number of your {} scheme",
                    scheme.kind.label().to_lowercase()
                ),
                Reason::Healed => {
                    "the wires of this net carry different numbers: they follow the rest".to_owned()
                }
                Reason::Replaced => "the old number was used twice or is off the scheme".to_owned(),
                _ => "follows your numbering scheme".to_owned(),
            };
            Some(Proposal {
                id: 0,
                wires: g.wires.clone(),
                label: format!("{}{potential}", g.at),
                change: Change::Number(new),
                reason: why,
                basis: Basis::Rule,
            })
        })
        .collect();
    plan.extend(extra);
    let ready = autopilot::ready(&jobs, has_plate);
    (plan, ready)
}

impl NovoApp {
    /// Opens the Autopilot review list on the current drawing.
    pub(super) fn open_autopilot(&mut self) {
        let has_plate = self.view3d_has_cabinet();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let (plan, ready) = build(project, has_plate);
        let ticked = default_ticked(&plan);
        let groups = autopilot::groups(project, &plan);
        self.wb.modes.autopilot = Some(AutopilotState {
            plan,
            ready,
            ticked,
            groups,
            accept_rect: None,
        });
    }

    /// Writes the proposals with these ids as one undo step.
    pub(super) fn apply_autopilot(&mut self, plan: &Autopilot, ids: Option<&BTreeSet<usize>>) {
        let mut counts = (0, 0, 0, 0, 0);
        let unverified = plan.proposals.iter().any(|p| {
            ids.is_none_or(|set| set.contains(&p.id))
                && matches!(p.change, Change::Size(_))
                && matches!(p.basis, Basis::Planning | Basis::Assumed)
        });
        if !self.edit_project("Autopilot: complete the wires", |tx| {
            counts = plan.apply(tx, ids)?;
            Ok(())
        }) {
            return;
        }
        self.learn_signal("autopilot_applied");
        let (sized, coloured, numbered, cabled, entries) = counts;
        let mut parts = Vec::new();
        if sized > 0 {
            parts.push(if unverified {
                format!("{sized} sizes (planning values, check them)")
            } else {
                format!("{sized} sizes")
            });
        }
        if coloured > 0 {
            parts.push(format!("{coloured} colours"));
        }
        if numbered > 0 {
            parts.push(format!("{numbered} wire numbers"));
        }
        if cabled > 0 {
            parts.push(format!("{cabled} cables"));
        }
        if entries > 0 {
            parts.push(if entries == 1 {
                "1 cabinet entry point".to_owned()
            } else {
                format!("{entries} cabinet entry points")
            });
        }
        let text = if parts.is_empty() {
            "Autopilot had nothing to fill in".to_owned()
        } else {
            format!(
                "Autopilot filled in {} (Undo takes them back in one step)",
                parts.join(", ")
            )
        };
        self.message(Level::Info, text);
    }

    pub(super) fn autopilot_window(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.wb.modes.autopilot.take() else {
            return;
        };
        let has_plate = self.view3d_has_cabinet();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        if state.plan.revision() != project.revision() {
            // The drawing changed under the list (an undo, an edit): plan again.
            let (plan, ready) = build(project, has_plate);
            state.ticked = default_ticked(&plan);
            state.groups = autopilot::groups(project, &plan);
            state.plan = plan;
            state.ready = ready;
        }
        let mut open = true;
        let mut apply: Option<(BTreeSet<usize>, bool)> = None;
        let mut rule_edits: Vec<(String, Option<Value>)> = Vec::new();
        state.accept_rect = None;
        let shown = super::panel::dialog(ctx, "Autopilot", [620.0, 640.0])
            // The group list scrolls itself: inside the pane's own scroll area it
            // got a few pixels (the area has no height to hand out).
            .scroll([false, false])
            // Opens as tall as the dock: a pane sized from its content locks at a
            // few rows when the content is a scroll area.
            .tall()
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "What the program would fill in (sizes, colours, wire numbers), each with its reason. \
Accept row by row or all at once. Nothing is written until you accept, and one Undo takes it all back.",
                );
                rules_section(ui, &WireRules::of(project), &mut rule_edits);
                body(ui, &mut state, &mut apply);
            });
        if let Some(shown) = shown {
            self.anchor("autopilot.window", shown.response.rect, "Autopilot");
        }
        if let Some(rect) = state.accept_rect {
            self.anchor("autopilot.accept_all", rect, "Accept all button");
        }
        if !rule_edits.is_empty() {
            self.edit_project("Wire rules", |tx| {
                for (key, value) in &rule_edits {
                    novo_checks::standards::set_info_property(tx, key, value.clone())?;
                }
                Ok(())
            });
        }
        if let Some((ids, finish)) = apply {
            // Accept all is the end of the job: close, so Bench output behind
            // it shows the new meter. Accepting some rows keeps the list.
            if finish {
                open = false;
            }
            let plan = state.plan.clone();
            self.apply_autopilot(&plan, Some(&ids));
            // The list is re-planned on the next frame, from the new drawing.
        }
        if open {
            self.wb.modes.autopilot = Some(state);
        }
    }
}

/// The meter used by the Bench output and this window.
pub(super) fn meter(ui: &mut egui::Ui, ready: Ready) {
    let fraction = ready.done as f32 / ready.total.max(1) as f32;
    novo_theme::widgets::progress_bar(
        ui,
        "Wires ready to build",
        &format!("{} %", ready.percent()),
        fraction,
        0.0,
    )
    .on_hover_text(ready.explanation());
    ui.weak(ready.caption());
}

fn body(
    ui: &mut egui::Ui,
    state: &mut AutopilotState,
    apply: &mut Option<(BTreeSet<usize>, bool)>,
) {
    meter(ui, state.ready);
    ui.add_space(6.0);
    let total = state.plan.proposals.len();
    // The accept buttons come first, so a short window (a lesson card above it)
    // still shows them.
    if total > 0 {
        ui.add_space(6.0);
        // Wraps: in a dock 300 points wide the buttons go on a second line
        // instead of running off the edge.
        ui.horizontal_wrapped(|ui| {
            let ticked = state.ticked.len();
            let sure = default_ticked(&state.plan);
            let label = if sure.len() < total {
                format!("Accept all except assumed ({})", sure.len())
            } else {
                format!("Accept all ({total})")
            };
            let accept = ui.add_enabled_ui(!sure.is_empty(), |ui| {
                novo_theme::widgets::primary_button(ui, &label).clicked()
            });
            state.accept_rect = Some(accept.response.rect);
            let go = accept.inner;
            if go {
                *apply = Some((sure, true));
            }
            if ui
                .add_enabled(
                    ticked > 0,
                    egui::Button::new(format!("Accept ticked ({ticked})")),
                )
                .clicked()
            {
                *apply = Some((state.ticked.clone(), false));
            }
            if ui.small_button("Tick none").clicked() {
                state.ticked.clear();
            }
            if ui.small_button("Tick all").clicked() {
                state.ticked = state.plan.proposals.iter().map(|p| p.id).collect();
            }
        });
    }
    if total == 0 {
        novo_theme::widgets::banner(
            ui,
            novo_theme::widgets::Level::Success,
            "Nothing left to fill in: every wire has a size, a colour and a number",
            |_| {},
        );
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} sizes, {} colours, {} wire numbers, {} cables and {} can be filled in",
                state.plan.count("Size"),
                state.plan.count("Colour"),
                state.plan.count("Number"),
                state.plan.count("Cable"),
                match state.plan.count("Entry point") {
                    1 => "1 cabinet entry point".to_owned(),
                    n => format!("{n} cabinet entry points"),
                },
            ));
        });
    }
    {
        let mut caveats = Vec::new();
        if state.plan.planning_values && state.plan.count("Size") > 0 {
            caveats.push("Sizes use planning values: the built-in tables are not checked against the standard.");
        }
        if state
            .plan
            .proposals
            .iter()
            .any(|p| p.reason.contains("IEC "))
        {
            caveats.push("The IEC clause numbers in the reasons are unverified: read them in your licensed copy.");
        }
        if !caveats.is_empty() {
            ui.horizontal(|ui| {
                ui.weak("Planning values, not verified");
                super::window_help::add(ui.ctx(), caveats.join("\n\n"));
            });
        }
    }
    if !state.plan.left_to_you.is_empty() {
        ui.add_space(4.0);
        novo_theme::widgets::banner(
            ui,
            novo_theme::widgets::Level::Info,
            &format!("{} left to you", state.plan.left_to_you.len()),
            |ui| {
                super::window_help::add(
                    ui.ctx(),
                    format!(
                        "Left to you:\n{}",
                        state
                            .plan
                            .left_to_you
                            .iter()
                            .map(|l| first_sentence(l))
                            .collect::<Vec<_>>()
                            .join("\n")
                    ),
                )
            },
        );
    }
    if !state.plan.unresolved.is_empty() {
        ui.add_space(4.0);
        novo_theme::widgets::section_label(ui, "Needs your decision");
        for line in &state.plan.unresolved {
            ui.label(line);
        }
    }
    if total > 0 {
        ui.add_space(6.0);
        // The list takes the height the window has left and scrolls inside it.
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let groups = state.groups.clone();
                for g in &groups {
                    group_view(ui, state, g, apply);
                }
            });
    }
}

/// One protective device (or "Cabinet") with its proposals.
fn group_view(
    ui: &mut egui::Ui,
    state: &mut AutopilotState,
    g: &Group,
    apply: &mut Option<(BTreeSet<usize>, bool)>,
) {
    let pal = crate::theme::ui_palette();
    let ticked = g.ids.iter().filter(|i| state.ticked.contains(i)).count();
    let header = format!(
        "{}  ·  {} {}",
        g.title,
        g.ids.len(),
        if g.ids.len() == 1 {
            "change"
        } else {
            "changes"
        }
    );
    egui::CollapsingHeader::new(egui::RichText::new(header).strong())
        .id_salt(("autopilot-group", &g.title))
        .default_open(false)
        .show(ui, |ui| {
            // The sizes and colours of the group: too long for the header.
            ui.add(egui::Label::new(egui::RichText::new(&g.summary).weak()).wrap());
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        ticked > 0,
                        egui::Button::new(format!("Accept ticked in this group ({ticked})")),
                    )
                    .clicked()
                {
                    *apply = Some((
                        g.ids
                            .iter()
                            .copied()
                            .filter(|i| state.ticked.contains(i))
                            .collect(),
                        false,
                    ));
                }
                if ui.small_button("Tick group").clicked() {
                    state.ticked.extend(g.ids.iter().copied());
                }
                if ui.small_button("Untick group").clicked() {
                    for i in &g.ids {
                        state.ticked.remove(i);
                    }
                }
            });
            for p in state
                .plan
                .proposals
                .iter()
                .filter(|p| g.ids.contains(&p.id))
            {
                let mut on = state.ticked.contains(&p.id);
                ui.horizontal_wrapped(|ui| {
                    if ui.checkbox(&mut on, "").changed() {
                        if on {
                            state.ticked.insert(p.id);
                        } else {
                            state.ticked.remove(&p.id);
                        }
                    }
                    ui.strong(format!("{}  {}", p.change.kind(), p.change.value()));
                    ui.label(egui::RichText::new(&p.label).color(pal.text_secondary));
                    let tone = match p.basis {
                        Basis::Rule | Basis::Calculated => pal.success,
                        Basis::Planning | Basis::Assumed => pal.warning,
                    };
                    ui.label(egui::RichText::new(p.basis.label()).small().color(tone));
                });
                ui.indent(("autopilot-reason", p.id), |ui| {
                    ui.label(
                        egui::RichText::new(&p.reason)
                            .small()
                            .color(pal.text_secondary),
                    );
                });
                ui.add_space(2.0);
            }
        });
}

/// What a blank minimum means: the program's own smallest size.
fn default_min(control: bool) -> String {
    if control {
        "program default (0.75 mm²)".to_owned()
    } else {
        "program default (1.5 mm²)".to_owned()
    }
}

/// Smallest sections a house rule can name, mm².
const MIN_CHOICES: [f64; 6] = [0.5, 0.75, 1.0, 1.5, 2.5, 4.0];

/// The "Wire rules" part of the window: which colour and minimum-size rules
/// the Autopilot follows in this project. Stored in the project, one undo
/// step per change.
fn rules_section(ui: &mut egui::Ui, rules: &WireRules, edits: &mut Vec<(String, Option<Value>)>) {
    let title = format!("Wire rules: {}", rules.preset.label());
    egui::CollapsingHeader::new(egui::RichText::new(title).strong())
        .id_salt("autopilot-wire-rules")
        .default_open(false)
        .show(ui, |ui| {
            super::dialog_ui::explained(ui, "Wire colours and sections", "Colours and smallest sections the Autopilot proposes. IEC 60204-1 is the default; House rules let this project use its own. Rules only change what the Autopilot proposes from now on; wires that already have a colour or size are not touched, and the ones that break the house rules are listed in Issues. Under either setting a neutral or 0 V wire that is not blue is listed too. A wire's class (power, control, neutral, ...) is worked out from its circuit; a wire whose class is a guess is not reported, and protective earth and PEN colours are not checked. Ampacity sizing stays on planning values either way.");
            ui.horizontal(|ui| {
                let presets = [Preset::Iec60204, Preset::House];
                let labels = [presets[0].label(), presets[1].label()];
                let mut at = presets.iter().position(|p| *p == rules.preset).unwrap_or(0);
                if novo_theme::widgets::segmented(ui, &mut at, &labels) {
                    let preset = presets[at];
                    if rules.preset != preset {
                        let text = if preset == Preset::House { "house" } else { "iec60204" };
                        edits.push((
                            wire_rules::PRESET.to_owned(),
                            Some(Value::Text(text.to_owned())),
                        ));
                    }
                }
            });
            if rules.preset != Preset::House {
                return;
            }
            super::dialog_ui::explained(ui, "Rule classes", "A class left on \"IEC 60204-1\" keeps the colour of the standard. Protective earth and PEN are always green-yellow (IEC 60204-1, IEC 60445): a house rule cannot change them.");
            // Two columns (name, picker), one rule per row: a pair of pairs is
            // wider than the docked pane and its right half was cut off.
            egui::Grid::new("autopilot-house-colours")
                .num_columns(2)
                .show(ui, |ui| {
                    for class in ColourClass::EDITABLE {
                        ui.label(class.label());
                        let current = rules.house_colour(class).map(str::to_owned);
                        let mut pick = current.clone();
                        let colours: Vec<(Option<String>, String)> =
                            std::iter::once((None, "IEC 60204-1".to_owned()))
                                .chain(
                                    wire_rules::CODES
                                        .iter()
                                        .map(|c| (Some((*c).to_owned()), (*c).to_owned())),
                                )
                                .collect();
                        novo_theme::kit::dropdown_of(ui, ("house-colour", class.key()), &mut pick, &colours);
                        if pick != current {
                            edits.push((class.key(), pick.map(Value::Text)));
                        }
                        ui.end_row();
                    }
                    for (label, key, control) in [
                        ("Smallest power wire", wire_rules::MIN_POWER_MM2, false),
                        ("Smallest control wire", wire_rules::MIN_CONTROL_MM2, true),
                    ] {
                        ui.label(label);
                        let current = rules.min_mm2(control);
                        let mut pick = current;
                        let mins: Vec<(Option<f64>, String)> =
                            std::iter::once((None, default_min(control)))
                                .chain(MIN_CHOICES.iter().map(|v| (Some(*v), format!("{v} mm²"))))
                                .collect();
                        novo_theme::kit::dropdown_of(ui, ("house-min", key), &mut pick, &mins);
                        if pick != current {
                            edits.push((key.to_owned(), pick.map(Value::Float)));
                        }
                        ui.end_row();
                    }
                });
        });
}

#[cfg(test)]
mod tests;

/// The first sentence of an engine caveat: the "?" says what is left to you,
/// the full reason sits with the proposals.
fn first_sentence(line: &str) -> String {
    match line.find(". ") {
        Some(at) => line[..=at].to_owned(),
        None => line.to_owned(),
    }
}
