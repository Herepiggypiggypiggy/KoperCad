//! The window of an add-on wizard: the pages of a stepped wizard (or the one page of a plain
//! one), Back and Next, the review and Create.
//!
//! What the pages are, when Next is refused and what Create needs is `novo_addons::kit_content::
//! flow` (pure, tested there). This file keeps the state of the open window, lets the answers
//! change through one door ([`WizardWindow::set_answer`]) so a dependent choice is reset when the
//! choice it depends on changes, and draws it with the program's widgets.

use std::collections::BTreeMap;

use eframe::egui;
use novo_addons::kit_content::flow::{Ctx, Flow, Page, Place};
use novo_addons::kit_content::generators::GENERATORS;
use novo_addons::kit_content::wizard::{Answers, OptionDecl, PickProvider, Problem, Wizard};
use novo_parts::CatalogPart;
use novo_theme::widgets;
use serde_json::Value;

use super::content::field_row;

/// The kept answer that lists the fields still holding a preset's planning value, as
/// `{ param: label }`.
pub(super) const ESTIMATES_KEY: &str = "_estimates";

/// What "Undo preset" puts back, and what the preset reset.
struct Undo {
    answers: Answers,
    preset: Option<usize>,
    estimates: Answers,
    reset: Vec<String>,
}

/// The wizard that is open: a copy, so removing the add-on while it is open changes nothing.
pub(in crate::app) struct WizardWindow {
    pub(super) addon_name: String,
    pub(super) template_name: String,
    pub(super) wizard: Wizard,
    pub(super) answers: Answers,
    pub(super) flow: Flow,
    /// The preset the answers were last started from, by its place in the wizard.
    pub(super) preset: Option<usize>,
    /// The fields that started from a planning value, by id, with that value.
    estimates: Answers,
    undo: Option<Undo>,
    /// Set after a press of Next or Create that found problems: the page names them.
    pub(super) tried: bool,
    /// Tells this opening of the wizard from the last one, so its page starts at the top.
    serial: u64,
    /// Why the last Create was refused; cleared by the next edit.
    pub(super) refused: Option<String>,
    /// What the form changed by itself after the last edit (a choice that no longer fits).
    pub(super) notes: Vec<String>,
    /// The parts of the running add-ons, for `pick` fields.
    pub(super) parts: Vec<CatalogPart>,
    /// The standard profiles of the running add-ons (value = profile id), for the pick of the
    /// query `standard-profile`.
    pub(super) profiles: Vec<OptionDecl>,
    /// Set for the Crane project wizard: it is drawn as a workspace, not as steps.
    pub(super) workspace: Option<super::crane_workspace::Workspace>,
}

/// What the form can look up: parts, and the standard profiles that are installed.
pub(super) struct Lookup<'a> {
    pub parts: &'a [CatalogPart],
    pub profiles: &'a [OptionDecl],
}

impl WizardWindow {
    pub(super) fn new(
        addon_name: String,
        template_name: String,
        wizard: Wizard,
        parts: Vec<CatalogPart>,
        profiles: Vec<OptionDecl>,
        kept: &BTreeMap<String, Value>,
    ) -> WizardWindow {
        let mut w = WizardWindow {
            addon_name,
            template_name,
            answers: wizard.defaults(GENERATORS),
            wizard,
            flow: Flow::new(),
            preset: None,
            estimates: Answers::new(),
            undo: None,
            tried: false,
            serial: {
                static OPENED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                OPENED.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            },
            refused: None,
            notes: Vec::new(),
            parts,
            profiles,
            workspace: None,
        };
        let picks = CataloguePicks(Lookup {
            parts: &w.parts,
            profiles: &w.profiles,
        });
        w.wizard.reconcile(&mut w.answers, GENERATORS, &picks);
        w.restore(kept);
        w
    }

    /// Takes the answers a project kept, and marks again the ones it kept as estimates.
    pub(super) fn restore(&mut self, kept: &BTreeMap<String, Value>) {
        if kept.is_empty() {
            return;
        }
        let picks = CataloguePicks(Lookup {
            parts: &self.parts,
            profiles: &self.profiles,
        });
        self.wizard.prefill(&mut self.answers, kept, &picks);
        self.wizard.reconcile(&mut self.answers, GENERATORS, &picks);
        self.restore_estimates(kept);
    }

    /// Marks the fields `kept` lists as estimates; call once the answers hold `kept`.
    pub(super) fn restore_estimates(&mut self, kept: &BTreeMap<String, Value>) {
        let named = kept.get(ESTIMATES_KEY).and_then(Value::as_object);
        self.estimates = self
            .wizard
            .fields
            .iter()
            .filter(|f| named.is_some_and(|n| n.contains_key(&f.param)))
            .filter_map(|f| Some((f.id.clone(), self.answers.get(&f.id)?.clone())))
            .collect();
    }

    pub(super) fn picks(&self) -> CataloguePicks<'_> {
        CataloguePicks(Lookup {
            parts: &self.parts,
            profiles: &self.profiles,
        })
    }

    /// Lays the window out as a workspace (the Crane project wizard).
    pub(super) fn with_workspace(mut self, content: novo_addons::Content) -> WizardWindow {
        self.workspace = Some(super::crane_workspace::Workspace::new(content));
        self
    }

    /// The generator's parameters for the answers as they are (complete or not), for the preview.
    pub(super) fn current_params(&self) -> BTreeMap<String, Value> {
        let mut params = self.wizard.params_unchecked(&self.answers, GENERATORS);
        let marked: serde_json::Map<String, Value> = self
            .estimated()
            .into_iter()
            .filter_map(|(id, label)| {
                let f = self.wizard.fields.iter().find(|f| f.id == id)?;
                Some((f.param.clone(), Value::from(label)))
            })
            .collect();
        if !marked.is_empty() {
            params.insert(ESTIMATES_KEY.into(), Value::Object(marked));
        }
        params
    }

    /// Everything wrong with the answers, in field order.
    pub(super) fn all_problems(&self) -> Vec<Problem> {
        self.wizard
            .problems_with(&self.answers, GENERATORS, &self.picks())
    }

    /// Opens the rail group that holds `field`.
    pub(super) fn open_group_of(&mut self, field: &str) {
        let pages = self.pages();
        let Some(n) = pages.iter().position(|p| {
            p.fields
                .iter()
                .any(|&i| self.wizard.fields.get(i).is_some_and(|f| f.id == field))
        }) else {
            return;
        };
        if let Some(ws) = self.workspace.as_mut() {
            ws.open = n;
            ws.scroll_to_open = true;
        }
    }

    /// Create from the workspace: the parameters when nothing is wrong.
    pub(super) fn create_workspace(&mut self) -> Option<BTreeMap<String, Value>> {
        if !self.all_problems().is_empty() {
            return None;
        }
        Some(self.current_params())
    }

    pub(super) fn place(&self) -> Place {
        self.flow.place(&self.wizard, &self.answers)
    }

    pub(super) fn pages(&self) -> Vec<Page> {
        self.wizard.pages(&self.answers)
    }

    /// The options a `choice` or `pick` field offers now.
    pub(super) fn options(&self, field: usize) -> Vec<OptionDecl> {
        self.wizard.options_of(field, &self.answers, &self.picks())
    }

    /// Problems among the shown fields of one page, for the parts known now.
    pub(super) fn page_problems(&self, page: &Page) -> Vec<Problem> {
        let picks = CataloguePicks(Lookup {
            parts: &self.parts,
            profiles: &self.profiles,
        });
        let ctx = Ctx {
            generators: GENERATORS,
            picks: &picks,
        };
        self.wizard.page_problems(page, &self.answers, &ctx)
    }

    /// Changes one answer, then resets every choice or pick that no longer fits and says so.
    #[cfg(test)]
    pub(super) fn set_answer(&mut self, field: &str, value: Value) {
        self.answers.insert(field.to_owned(), value);
        self.after_edit(field);
    }

    /// To call after any change to `answers` made by the form (`edited` is the field the person
    /// touched, which is never reported as reset).
    pub(super) fn after_edit(&mut self, edited: &str) {
        self.refused = None;
        // A later edit is the person's own: the one undo of a preset would take it back too.
        self.undo = None;
        let picks = CataloguePicks(Lookup {
            parts: &self.parts,
            profiles: &self.profiles,
        });
        let changed = self.wizard.reconcile(&mut self.answers, GENERATORS, &picks);
        self.notes = changed
            .iter()
            .filter(|id| id.as_str() != edited)
            .filter_map(|id| self.wizard.fields.iter().find(|f| &f.id == id))
            .map(|f| format!("{} was changed because an earlier answer changed", f.label))
            .collect();
    }

    /// Starts the form again from a preset: the defaults with the preset's answers over them.
    /// The project name the person typed is kept.
    pub(super) fn apply_preset(&mut self, index: usize) {
        let Some(preset) = self.wizard.presets.get(index).cloned() else {
            return;
        };
        let mut answers = self.wizard.defaults(GENERATORS);
        for (id, v) in &self.answers {
            if id.contains("name") {
                answers.insert(id.clone(), v.clone());
            }
        }
        answers.extend(preset.values.clone());
        let undo = Undo {
            reset: self.lost(&answers),
            answers: std::mem::replace(&mut self.answers, answers),
            preset: self.preset,
            estimates: std::mem::replace(
                &mut self.estimates,
                preset
                    .estimates
                    .iter()
                    .filter_map(|id| Some((id.clone(), preset.values.get(id)?.clone())))
                    .collect(),
            ),
        };
        self.preset = Some(index);
        self.after_edit("");
        self.undo = Some(undo);
    }

    /// The answers the person had set that `new` does not keep, as "Section: Label (old value)".
    fn lost(&self, new: &Answers) -> Vec<String> {
        let defaults = self.wizard.defaults(GENERATORS);
        // What the last preset put there is not the person's.
        let preset = self.preset.and_then(|i| self.wizard.presets.get(i));
        self.wizard
            .fields
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                let old = self.answers.get(&f.id)?;
                if !self.wizard.is_visible(i, &self.answers)
                    || defaults.get(&f.id) == Some(old)
                    || preset.and_then(|p| p.values.get(&f.id)) == Some(old)
                    || new.get(&f.id) == Some(old)
                {
                    return None;
                }
                let text = match old {
                    Value::String(t) => self
                        .options(i)
                        .iter()
                        .find(|o| &o.value == t)
                        .map_or_else(|| t.clone(), |o| o.label.clone()),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => (if *b { "on" } else { "off" }).to_owned(),
                    _ => "rows".to_owned(),
                };
                Some(format!("{} ({text})", full_label(&f.section, &f.label)))
            })
            .collect()
    }

    /// What the last preset reset, while it can still be undone.
    pub(super) fn reset_by_preset(&self) -> &[String] {
        self.undo.as_ref().map_or(&[], |u| &u.reset)
    }

    /// Puts back every answer as it was before the last preset.
    pub(super) fn undo_preset(&mut self) -> bool {
        let Some(undo) = self.undo.take() else {
            return false;
        };
        self.answers = undo.answers;
        self.preset = undo.preset;
        self.estimates = undo.estimates;
        self.refused = None;
        self.notes.clear();
        true
    }

    /// Whether a preset can be undone.
    pub(super) fn can_undo_preset(&self) -> bool {
        self.undo.is_some()
    }

    /// The fields that still hold the preset's planning value, as (id, label).
    pub(super) fn estimated(&self) -> Vec<(String, String)> {
        self.wizard
            .fields
            .iter()
            .enumerate()
            .filter(|(i, f)| {
                self.estimates.contains_key(&f.id)
                    && self.wizard.is_visible(*i, &self.answers)
                    && self.answers.get(&f.id) == self.estimates.get(&f.id)
            })
            .map(|(_, f)| (f.id.clone(), full_label(&f.section, &f.label)))
            .collect()
    }

    pub(super) fn next(&mut self) {
        let picks = CataloguePicks(Lookup {
            parts: &self.parts,
            profiles: &self.profiles,
        });
        let ctx = Ctx {
            generators: GENERATORS,
            picks: &picks,
        };
        self.tried = self.flow.next(&self.wizard, &self.answers, &ctx).is_err();
        if !self.tried {
            self.notes.clear();
        }
    }

    pub(super) fn back(&mut self) {
        self.flow.back(&self.wizard, &self.answers);
        self.tried = false;
        self.notes.clear();
    }

    pub(super) fn goto(&mut self, page: usize) {
        let picks = CataloguePicks(Lookup {
            parts: &self.parts,
            profiles: &self.profiles,
        });
        let ctx = Ctx {
            generators: GENERATORS,
            picks: &picks,
        };
        if self.flow.goto(&self.wizard, &self.answers, &ctx, page) {
            self.tried = false;
            self.notes.clear();
        }
    }

    /// Create: the generator's parameters when the person is on the review (or on the one page of
    /// a plain wizard) and nothing is wrong; otherwise the window moves on and says what is.
    pub(super) fn create(&mut self) -> Option<BTreeMap<String, Value>> {
        let picks = CataloguePicks(Lookup {
            parts: &self.parts,
            profiles: &self.profiles,
        });
        let ctx = Ctx {
            generators: GENERATORS,
            picks: &picks,
        };
        match self.flow.finish(&self.wizard, &self.answers, &ctx) {
            Ok(()) => self
                .wizard
                .params_with(&self.answers, GENERATORS, &picks)
                .ok(),
            Err(problems) => {
                self.tried = !problems.is_empty();
                None
            }
        }
    }
}

fn full_label(section: &str, label: &str) -> String {
    if section.is_empty() {
        label.to_owned()
    } else {
        format!("{section}: {label}")
    }
}

/// `pick` options from the running add-ons. Query `standard-profile`: the installed profiles.
/// Any other query: parts whose function (or a keyword) is the query, narrowed by the attributes
/// the field filters on; the value is `maker:order number`.
pub(super) struct CataloguePicks<'a>(pub Lookup<'a>);

impl PickProvider for CataloguePicks<'_> {
    fn pick(&self, query: &str, filters: &BTreeMap<String, Value>) -> Option<Vec<OptionDecl>> {
        if query == "standard-profile" {
            return Some(self.0.profiles.to_vec());
        }
        let of_kind: Vec<&CatalogPart> = self
            .0
            .parts
            .iter()
            .filter(|p| p.function == query || p.keywords.iter().any(|k| k == query))
            .collect();
        if of_kind.is_empty() {
            return None;
        }
        let power = |p: &CatalogPart| match p.data.get("rated_power_kw").or(p.data.get("power_kw"))
        {
            Some(novo_core::Value::Float(x)) => *x,
            Some(novo_core::Value::Int(n)) => *n as f64,
            _ => f64::MAX,
        };
        let mut hits: Vec<&CatalogPart> = of_kind
            .into_iter()
            .filter(|p| {
                filters
                    .iter()
                    .all(|(attr, want)| want.is_null() || matches(p, attr, want))
            })
            .collect();
        hits.sort_by(|a, b| {
            power(a)
                .total_cmp(&power(b))
                .then_with(|| a.order_number.cmp(&b.order_number))
        });
        Some(
            hits.into_iter()
                .map(|p| OptionDecl {
                    value: format!("{}:{}", p.manufacturer, p.order_number),
                    label: if p.description.is_empty() {
                        format!("{} {}", p.manufacturer, p.type_number)
                    } else {
                        p.description.clone()
                    },
                    when: None,
                })
                .collect(),
        )
    }
}

fn matches(p: &CatalogPart, attr: &str, want: &Value) -> bool {
    use novo_core::Value as V;
    match (p.data.get(attr), want) {
        (Some(V::Text(t)), Value::String(w)) => t == w,
        (Some(V::Bool(b)), Value::Bool(w)) => b == w,
        (Some(V::Int(n)), w) => w.as_f64().is_some_and(|w| *n as f64 == w),
        (Some(V::Float(x)), w) => w.as_f64().is_some_and(|w| *x == w),
        _ => false,
    }
}

/// Draws the window; returns the generator's parameters when Create was pressed and is allowed.
pub(super) fn draw(
    ctx: &egui::Context,
    window: &mut WizardWindow,
) -> (bool, Option<BTreeMap<String, Value>>) {
    if window.workspace.is_some() {
        return super::crane_workspace::draw(ctx, window);
    }
    let stepped = !window.wizard.steps.is_empty();
    let title = window.wizard.title.clone();
    let size = if stepped {
        [novo_theme::dialog_width::MEDIUM, 560.0]
    } else {
        [novo_theme::dialog_width::MEDIUM, 0.0]
    };
    let refused = window.refused.clone();
    ctx.data_mut(|d| {
        let id = super::content::refusal_id();
        match refused {
            Some(why) => {
                d.insert_temp(id, why);
            }
            None => d.remove::<String>(id),
        }
    });
    let mut done = None;
    let mut run = |ui: &mut egui::Ui| draw_body(ctx, ui, window, &mut done);
    let modal = if stepped {
        super::super::panel::modal_fill(ctx, "addon_wizard", title, size, &mut run)
    } else {
        super::super::panel::modal(ctx, "addon_wizard", title, size, &mut run)
    };
    (!modal.should_close_keeping_clicks_outside(), done)
}

fn draw_body(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    window: &mut WizardWindow,
    done: &mut Option<BTreeMap<String, Value>>,
) {
    let pal = crate::theme::ui_palette();
    if !window.wizard.help.is_empty() {
        super::super::window_help::add(ctx, window.wizard.help.clone());
    }
    ui.label(
        egui::RichText::new(format!("From {}", window.addon_name))
            .small()
            .color(pal.text_tertiary),
    );
    let pages = window.pages();
    let place = window.place();
    let stepped = !window.wizard.steps.is_empty();
    let on_review = place == Place::Review;
    let last_page = matches!(place, Place::Page(i) if i + 1 == pages.len());
    let (mut next, mut back, mut create) = (false, false, false);
    // The action row sits at the bottom of the window, below the page.
    egui::Panel::bottom("addon_wizard_actions")
        .frame(egui::Frame::NONE)
        .show_separator_line(false)
        .show(ui, |ui| {
            ui.add_space(8.0);
            if let Some(why) = &window.refused {
                ui.label(egui::RichText::new(why).color(pal.error));
            } else if window.tried
                && let Place::Page(i) = place
                && let Some(page) = pages.get(i)
                && let problems = window.page_problems(page)
                && let Some(first) = problems.first()
            {
                // Beside the button, so a mark that is scrolled out of sight is not the only
                // answer to a press (PW-B-012).
                let more = match problems.len() - 1 {
                    0 => String::new(),
                    n => format!(" (and {n} more)"),
                };
                ui.label(egui::RichText::new(format!("{}{more}", first.why)).color(pal.error));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if on_review || !stepped {
                    create = widgets::primary_button(ui, &window.wizard.submit).clicked();
                } else {
                    let text = if last_page { "Review" } else { "Next" };
                    next = widgets::primary_button(ui, text).clicked();
                }
                if stepped && place != Place::Page(0) {
                    back = widgets::ghost_button(ui, "Back").clicked();
                }
            });
        });
    if stepped {
        steps_header(ui, window, &pages, place);
        ui.add_space(4.0);
    }
    match place {
        Place::Review => review_page(ui, window),
        Place::Page(i) => {
            if let Some(page) = pages.get(i) {
                field_page(ctx, ui, window, page);
            }
        }
    }
    if back {
        window.back();
    }
    if next {
        window.next();
    }
    if create {
        *done = window.create();
    }
}

/// The row of pages: passed pages can be clicked, the current one is marked, later ones wait.
fn steps_header(ui: &mut egui::Ui, window: &mut WizardWindow, pages: &[Page], place: Place) {
    let pal = crate::theme::ui_palette();
    let reached = window.flow.reached();
    let mut jump = None;
    ui.horizontal_wrapped(|ui| {
        for (n, page) in pages.iter().enumerate() {
            let here = place == Place::Page(n);
            let open = n <= reached;
            let label = egui::RichText::new(format!("{}  {}", n + 1, page.title));
            let label = if here {
                label.strong()
            } else if open {
                label
            } else {
                label.color(pal.text_tertiary)
            };
            if ui
                .add_enabled(open && !here, egui::Button::selectable(here, label))
                .clicked()
            {
                jump = Some(n);
            }
        }
        let on_review = place == Place::Review;
        let label = egui::RichText::new("Review");
        let label = if on_review {
            label.strong()
        } else {
            label.color(pal.text_tertiary)
        };
        ui.add_enabled(false, egui::Button::selectable(on_review, label));
    });
    if let Some(n) = jump {
        window.goto(n);
    }
}

fn field_page(ctx: &egui::Context, ui: &mut egui::Ui, window: &mut WizardWindow, page: &Page) {
    let pal = crate::theme::ui_palette();
    if !page.help.is_empty() {
        super::super::window_help::add(ctx, format!("{}: {}", page.title, page.help));
    }
    let problems = if window.tried {
        window.page_problems(page)
    } else {
        Vec::new()
    };
    let notes = window.notes.clone();
    egui::ScrollArea::vertical()
        .id_salt(("wizard_page", window.serial, &page.title))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for note in &notes {
                ui.label(egui::RichText::new(note).small().color(pal.text_tertiary));
            }
            let before = window.answers.clone();
            let mut section = String::new();
            let mut first = true;
            for &i in &page.fields {
                let f = window.wizard.fields[i].clone();
                if (f.section != section || first) && !f.section.is_empty() {
                    super::super::dialog_ui::section(ui, &f.section, first);
                }
                section.clone_from(&f.section);
                first = false;
                let offered = window.options(i);
                field_row(ui, ctx, &f, &offered, &mut window.answers);
                for p in problems.iter().filter(|p| p.field == f.id) {
                    ui.label(egui::RichText::new(&p.why).small().color(pal.error));
                }
            }
            if before != window.answers {
                let edited: Vec<String> = before
                    .iter()
                    .filter(|(k, v)| window.answers.get(*k) != Some(*v))
                    .map(|(k, _)| k.clone())
                    .collect();
                window.after_edit(edited.first().map_or("", String::as_str));
            }
        });
}

fn review_page(ui: &mut egui::Ui, window: &mut WizardWindow) {
    let pal = crate::theme::ui_palette();
    let picks = window.picks();
    let lines = window.wizard.review(&window.answers, &picks);
    let pages = window.pages();
    let problems = window
        .wizard
        .problems_with(&window.answers, GENERATORS, &picks);
    let mut jump = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label("Check your answers, then create the project.");
            ui.add_space(6.0);
            let mut shown_page = usize::MAX;
            for line in &lines {
                if line.page != shown_page {
                    shown_page = line.page;
                    let title = pages.get(line.page).map_or("", |p| p.title.as_str());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(title).strong());
                        if ui.small_button("Change").clicked() {
                            jump = Some(line.page);
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&line.label).color(pal.text_secondary));
                    let tag = if line.estimate { " (estimate)" } else { "" };
                    ui.label(format!("{}{tag}", line.value));
                });
            }
            for p in &problems {
                ui.label(egui::RichText::new(&p.why).small().color(pal.error));
            }
        });
    if let Some(n) = jump {
        window.goto(n);
    }
}
