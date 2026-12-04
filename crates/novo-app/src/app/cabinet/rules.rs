//! Place rules and the rail and duct cut list in the Cabinet view.
//!
//! `Place all` follows the user's rules (`place-rules.txt` in the KoperCAD
//! folder under `%APPDATA%`, no admin rights; the standard rules when there is
//! none). The "Rules" window edits that file, the inspector says which rule
//! put a device where it is and which rules a hand edit broke, and the "Cut
//! list" window turns the rails and ducts into bars of stock to buy. The
//! numbers are practice values, not a standard: see
//! `docs/design/cabinet-layout.md` section 5b.1.

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_core::{Project, StructureId};
use novo_layout::check::Violation;
use novo_layout::model::{ducts, load};
use novo_layout::plan::Plan;
use novo_layout::rules::{Explanation, RuleSet, Spec, place_all_around};
use novo_layout::state::CabinetLayout;
use novo_layout::stock::{CutPlan, Piece, Stock, optimise, rail_pieces};

use crate::app::cabinet::Ask;
use crate::app::cabinet::inspector::Facts;

/// File name inside the KoperCAD folder under `%APPDATA%`.
pub const RULES_FILE: &str = "place-rules.txt";

/// `%APPDATA%\KoperCAD\place-rules.txt` (the platform's data folder elsewhere).
pub fn rules_path() -> Option<PathBuf> {
    Some(
        novo_storage::profile::data_dir()?
            .join(crate::DATA_DIR_NAME)
            .join(RULES_FILE),
    )
}

/// The rules in the file, and the reason when the file could not be used (the
/// standard rules are then used). A missing file is the standard rules.
pub fn load_rules(path: &Path) -> (RuleSet, Option<String>) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return (RuleSet::standard(), None);
    };
    match RuleSet::parse(&text) {
        Ok(rules) => (rules, None),
        Err(e) => (
            RuleSet::standard(),
            Some(format!("{RULES_FILE} {e}; the standard rules are used")),
        ),
    }
}

/// Writes the rule text to `path`, creating the folder.
pub fn save_rules(text: &str, path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text)
}

/// Rules, the last explanation and the two windows.
pub(in crate::app) struct RulesState {
    pub(in crate::app) rules: RuleSet,
    path: Option<PathBuf>,
    loaded: bool,
    /// Why the last `Place all` put things where it did.
    pub(in crate::app) explain: Option<Explanation>,
    pub(in crate::app) editor_open: bool,
    text: String,
    /// The rule text last written to (or read from) the file: what "Save"
    /// would not change.
    saved: String,
    /// Earlier rule sets, newest last, for Undo in the panel.
    history: Vec<(RuleSet, &'static str)>,
    /// When the last edit was made, to fold a drag into one undo step.
    last_edit: f64,
    /// One line for the editor: what the last save or check did.
    notice: Option<String>,
    pub(in crate::app) cut_open: bool,
}

impl RulesState {
    pub(in crate::app) fn new() -> Self {
        Self {
            rules: RuleSet::standard(),
            path: rules_path(),
            loaded: false,
            explain: None,
            editor_open: false,
            text: String::new(),
            saved: String::new(),
            history: Vec::new(),
            last_edit: f64::NEG_INFINITY,
            notice: None,
            cut_open: false,
        }
    }

    /// Reads the rules file once, when first needed.
    pub(in crate::app) fn ensure_loaded(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Some(path) = &self.path {
            let (rules, problem) = load_rules(path);
            self.rules = rules;
            self.notice = problem;
        }
        self.text = self.rules.to_text();
        self.saved = self.text.clone();
    }
}

/// The devices not yet placed, sorted by the structure's surface rules
/// (`surface_rules` property): `plate` stays here, `others` belong on the
/// door or another surface. Without an enclosure there is no other surface,
/// so everything stays on the plate and the problems say so.
pub(in crate::app) fn surface_split(
    project: &Project,
    structure: StructureId,
    layout: &CabinetLayout,
) -> novo_layout::surface_rules::Split {
    use novo_layout::surface_rules::{Split, split};
    let specs: Vec<Spec> = novo_layout::rules::model::specs(project, structure)
        .into_iter()
        .filter(|s| !layout.placements.iter().any(|p| p.id == s.id))
        .collect();
    let (rules, mut problems) = novo_layout::rules::model::surface_rules(project, structure);
    let Some(enclosure) = layout.enclosure.as_ref() else {
        if !rules.standard && !rules.rules.is_empty() {
            problems.push(
                "Surface rules need the inside size of the enclosure; every device stays on the plate"
                    .to_owned(),
            );
        } else if rules.standard {
            let wanting = specs
                .iter()
                .filter(|s| {
                    s.surface
                        .as_deref()
                        .or_else(|| rules.surface_for(&s.kind))
                        .is_some_and(|name| name != novo_layout::surfaces::MAIN_PLATE)
                })
                .count();
            if wanting > 0 {
                problems.push(format!(
                    "{wanting} pilot {} (push buttons, lamps, meters) belong on the door; \
                     {} stay on the plate until the enclosure has an inside size and a door (Cabinet, Door)",
                    if wanting == 1 { "device" } else { "devices" },
                    if wanting == 1 { "it" } else { "they" },
                ));
            }
        }
        return Split {
            plate: specs,
            others: Vec::new(),
            problems,
        };
    };
    let (surfaces, _) = novo_layout::surfaces::Surfaces::from_enclosure(
        enclosure,
        &layout.plate,
        &novo_layout::model::extra_surfaces(project, structure),
    );
    let mut out = split(&specs, &rules, &surfaces);
    problems.append(&mut out.problems);
    out.problems = problems;
    out
}

/// Plans for the devices the surface rules send to other surfaces, one per
/// surface, in the order of `split.others`. A surface the enclosure does
/// not have gets no plan.
pub(in crate::app) fn surface_plans(
    project: &Project,
    structure: StructureId,
    layout: &CabinetLayout,
    split: &novo_layout::surface_rules::Split,
) -> Vec<(String, Plan)> {
    let Some(enclosure) = layout.enclosure.as_ref() else {
        return Vec::new();
    };
    let (surfaces, _) = novo_layout::surfaces::Surfaces::from_enclosure(
        enclosure,
        &layout.plate,
        &novo_layout::model::extra_surfaces(project, structure),
    );
    split
        .others
        .iter()
        .filter_map(|(name, specs)| {
            novo_layout::surface_rules::plan_surface(&surfaces, name, specs)
                .map(|plan| (name.clone(), plan))
        })
        .collect()
}

/// The plan for the devices not yet placed, by the rules, below what is
/// already on the plate; with the reason for every decision.
pub(in crate::app) fn plan(
    project: &Project,
    structure: StructureId,
    layout: &CabinetLayout,
    rules: &RuleSet,
) -> (Plan, Explanation) {
    let specs = surface_split(project, structure, layout).plate;
    // Ducts and devices already on the plate are kept clear, not planned over:
    // what is left of the plate, wherever it is, takes the new devices.
    let blocked: Vec<_> = layout
        .ducts
        .iter()
        .map(|d| d.footprint())
        .chain(layout.placements.iter().map(|p| p.footprint()))
        .collect();
    let (mut plan, mut why) = place_all_around(
        &layout.plate,
        &specs,
        rules,
        layout.rails.iter().map(|r| r.id + 1).max().unwrap_or(1),
        0.0,
        &blocked,
    );
    // Rails the person added by hand and left empty take the rows planned
    // beside them instead of staying empty (CAB-210).
    let ducts: Vec<_> = layout.ducts.iter().map(|d| d.footprint()).collect();
    novo_layout::reuse::reuse_empty_rails(
        &mut plan,
        &mut why,
        &layout.rails,
        &layout.placements,
        &ducts,
        layout.plate.usable(),
        &specs,
    );
    (plan, why)
}

/// Largest side offered, mm.
pub(in crate::app) const MAX_PLATE_SIDE_MM: f64 = 2500.0;

/// The biggest plate Place all will make, in the shape of the current one;
/// `None` when the plate already is that big.
pub(in crate::app) fn biggest_plate(layout: &CabinetLayout) -> Option<novo_core::MountingPlate> {
    let side = layout.plate.width.max(layout.plate.height);
    let scale = MAX_PLATE_SIDE_MM / side;
    let round = |v: f64| (v * scale / 50.0).floor() * 50.0;
    let (width, height) = (round(layout.plate.width), round(layout.plate.height));
    (width > layout.plate.width || height > layout.plate.height).then_some(
        novo_core::MountingPlate {
            width,
            height,
            margin: layout.plate.margin,
        },
    )
}

/// The smallest plate, in the proportions of the current one, on which
/// `Place all` puts every device by the rules. Tried by planning on bigger
/// and bigger copies of the layout, so it is what Place all will really do
/// and not a sum of areas. `None` when the plate already holds everything or
/// no plate up to 2.5 m a side does (a device the rules never place).
pub(in crate::app) fn plate_that_holds(
    project: &Project,
    structure: StructureId,
    layout: &CabinetLayout,
    rules: &RuleSet,
) -> Option<novo_core::MountingPlate> {
    if plan(project, structure, layout, rules)
        .0
        .unplaced
        .is_empty()
    {
        return None;
    }
    let round = |side: f64| (side / 50.0).ceil() * 50.0;
    let mut trial = layout.clone();
    let mut last = (layout.plate.width, layout.plate.height);
    for step in 1..=40 {
        let scale = 1.0 + 0.05 * f64::from(step);
        let size = (
            round(layout.plate.width * scale),
            round(layout.plate.height * scale),
        );
        if size == last {
            continue;
        }
        if size.0.max(size.1) > MAX_PLATE_SIDE_MM {
            return None;
        }
        last = size;
        trial.plate.width = size.0;
        trial.plate.height = size.1;
        if plan(project, structure, &trial, rules)
            .0
            .unplaced
            .is_empty()
        {
            return Some(novo_core::MountingPlate {
                width: size.0,
                height: size.1,
                margin: layout.plate.margin,
            });
        }
    }
    None
}

/// What the rules say about the devices on the plate, ready for the
/// inspector.
pub(in crate::app) struct Judgement {
    pub violations: Vec<Violation>,
    pub specs: Vec<Spec>,
}

pub(in crate::app) fn judge(
    project: &Project,
    structure: StructureId,
    rules: &RuleSet,
) -> Judgement {
    let specs = novo_layout::rules::model::specs(project, structure);
    let violations = match load(project, structure) {
        Some(layout) => novo_layout::check::check(
            &layout.placements,
            &ducts(project, structure),
            &specs,
            rules,
        ),
        None => Vec::new(),
    };
    Judgement { violations, specs }
}

/// Adds, to every device the inspector shows, the rule that applies to it,
/// why `Place all` put it there, and the rules it breaks now.
pub(in crate::app) fn annotate(facts: &mut Facts, state: &RulesState, judged: &Judgement) {
    let Facts::Devices(devices) = facts else {
        return;
    };
    for d in devices {
        if let Some(spec) = judged.specs.iter().find(|s| s.id == d.id) {
            let (index, rule) = state.rules.rule_for_kind(&spec.kind);
            d.rule = Some(match index {
                Some(i) => format!("rule {}", state.rules.rule_text(i)),
                None => format!("no rule for {}, so the middle zone", rule.zone.as_str()),
            });
        }
        d.why = state
            .explain
            .as_ref()
            .filter(|e| e.decision(d.id).is_some())
            .map(|e| e.describe(d.id, &state.rules));
    }
}

/// The Place rules panel: the rules as cards in plain words, dockable at the
/// right. Changes apply to Place all at once and can be undone; "Save" keeps
/// them as the person's defaults. The file as text is under "Edit as text".
pub(in crate::app) fn show_rules_window(
    ctx: &egui::Context,
    state: &mut RulesState,
    canvas: egui::Rect,
    surface: Option<(StructureId, &novo_layout::surface_rules::SurfaceRules)>,
) -> Option<crate::app::cabinet::Ask> {
    if !state.editor_open {
        return None;
    }
    let mut ask = None;
    state.ensure_loaded();
    let now = ctx.input(|i| i.time);
    let before = state.rules.clone();
    let mut text_edit = false;
    crate::app::panel::Panel::new(
        "place_rules",
        "Place rules",
        canvas,
        crate::app::panel::Side::Right,
        380.0,
    )
    .closable()
    .dockable()
    .fixed_open()
    .scrolls()
    .height(canvas.height())
    .show(ctx, |ui| {
        ui.set_max_width(356.0);
        if let Some(n) = &state.notice {
            crate::app::dialog_ui::hint(ui, n);
        }
        let dirty = state.rules.to_text() != state.saved;
        ui.horizontal(|ui| {
            let save =
                ui.add_enabled_ui(dirty, |ui| novo_theme::widgets::primary_button(ui, "Save"));
            if !dirty {
                save.response
                    .on_disabled_hover_text("Nothing to save: the rules are already saved");
            }
            if save.inner.clicked() {
                let text = state.rules.to_text();
                state.notice = Some(match &state.path {
                    Some(path) => match save_rules(&text, path) {
                        Ok(()) => {
                            state.saved = text;
                            format!("Saved to {}", path.display())
                        }
                        Err(e) => format!("Could not save: {e}"),
                    },
                    None => "There is no folder to save to; used for this session".into(),
                });
            }
            let can_undo = !state.history.is_empty();
            if ui
                .add_enabled(can_undo, egui::Button::new("Undo"))
                .on_hover_text(match state.history.last() {
                    Some((_, name)) => format!("Undo: {name}"),
                    None => String::new(),
                })
                .on_disabled_hover_text("Nothing to undo yet in this panel")
                .clicked()
                && let Some((previous, _)) = state.history.pop()
            {
                state.rules = previous;
                state.text = state.rules.to_text();
                state.last_edit = f64::NEG_INFINITY;
            }
            let standard = RuleSet::standard();
            if crate::app::dialog_ui::confirm_button(
                ui,
                "standard_rules",
                "KoperCAD's default rules",
                "Replace all rules with KoperCAD's default rules?",
                state.rules != standard,
            ) {
                state.history.push((state.rules.clone(), "default rules"));
                state.rules = standard;
                state.text = state.rules.to_text();
                state.notice = None;
            }
        });
        ui.weak(if dirty { "Not saved" } else { "Saved" });
        crate::app::window_help::add(
            ui.ctx(),
            "Changes apply now. Save keeps the rules as your default.",
        );
        ui.separator();
        let (changed, surface_edit) =
            crate::app::cabinet::rules_panel::show(ui, &mut state.rules, surface.map(|(_, r)| r));
        if changed {
            state.text = state.rules.to_text();
        }
        if let (Some((s, _)), Some(text)) = (surface, surface_edit) {
            ask = Some(crate::app::cabinet::Ask::SetSurfaceRules(s, text));
        }
        egui::CollapsingHeader::new("Edit as text")
            .default_open(false)
            .show(ui, |ui| {
                dialog_ui_hint(ui);
                // A fixed id: the cards above come and go as the text is
                // typed, and an id taken from the position would lose focus.
                let r = ui.add(
                    egui::TextEdit::multiline(&mut state.text)
                        .id(egui::Id::new("place_rules_text"))
                        .code_editor()
                        .desired_rows(10)
                        .desired_width(f32::INFINITY),
                );
                // Text that names only some settings changes only those.
                match RuleSet::parse_over(&state.rules, &state.text) {
                    Ok(rules) => {
                        if r.changed() {
                            state.rules = rules;
                            text_edit = true;
                        }
                    }
                    Err(e) => {
                        ui.colored_label(ui.visuals().error_fg_color, e.to_string());
                    }
                }
            });
    });
    if state.rules != before && state.history.last().map(|(r, _)| r) != Some(&before) {
        // A drag changes the rules every frame: one undo step per burst.
        if now - state.last_edit > 0.8 {
            let name = if text_edit {
                "text edit"
            } else {
                change_name(&before, &state.rules)
            };
            state.history.push((before, name));
            if state.history.len() > 50 {
                state.history.remove(0);
            }
        }
        state.last_edit = now;
    }
    if text_edit {
        state.notice = None;
    }
    if crate::app::panel::take_closed(ctx, "place_rules") {
        state.editor_open = false;
    }
    ask
}

/// What changed between two rule sets, in a few words for the Undo hover.
fn change_name(before: &RuleSet, after: &RuleSet) -> &'static str {
    if before.rules.len() < after.rules.len() {
        "added a kind of device"
    } else if before.rules.len() > after.rules.len() {
        "removed a kind of device"
    } else if before.rules != after.rules {
        "changed a kind of device"
    } else if before.gap != after.gap || before.row_gap != after.row_gap {
        "spacing"
    } else if before.separation != after.separation
        || before.duct_width != after.duct_width
        || before.duct_height != after.duct_height
    {
        "wiring ducts"
    } else if before.hot != after.hot || before.hot_gap != after.hot_gap {
        "hot devices"
    } else {
        "heat-aware placement"
    }
}

fn dialog_ui_hint(ui: &mut egui::Ui) {
    crate::app::window_help::add(
        ui.ctx(),
        "The same rules as a file: one per line. Letter codes, then zone=, rail=, class=, \
         gap=, above=, below= in mm. `heat on` / `heat off`. Edits here apply once the text reads. \
         A line you leave out keeps its current value.",
    );
}

/// The bars to buy for the rails and ducts of the plate.
pub(in crate::app) struct CutLists {
    pub rails: Option<(CutPlan, Vec<Piece>)>,
    /// One list per duct cross-section; the pieces are the duct rail ids.
    pub ducts: Vec<(f64, f64, CutPlan)>,
    /// The short name of every duct (`D1`): the name the wire production
    /// report and the bench sheets print as a wire's track.
    pub duct_names: std::collections::BTreeMap<u64, String>,
    /// `R1`... by rail id and `D1`... by duct id: the marks of the plate
    /// drawing, the drill plan, the assembly checklist and the kitting list.
    pub marks: std::collections::BTreeMap<u64, String>,
    /// The rails with no room to spare beyond their devices.
    pub tight: Vec<u64>,
}

pub(in crate::app) fn cut_lists(project: &Project, structure: StructureId) -> Option<CutLists> {
    let layout = load(project, structure)?;
    let stock = Stock::default();
    let rails = (!layout.rails.is_empty()).then(|| {
        let pieces = rail_pieces(&layout.rails, &layout.placements);
        (optimise(&pieces, stock), pieces)
    });
    let all = ducts(project, structure);
    // `ducts` lists the plate's duct rails in model order: the same order here.
    let rail_ids: Vec<u64> = project
        .all::<novo_core::Rail>()
        .filter(|r| r.structure == structure && r.kind == novo_core::RailKind::Duct)
        .map(|r| r.id.raw())
        .collect();
    let mut sections: Vec<(f64, f64, Vec<Piece>)> = Vec::new();
    for (n, d) in all.iter().enumerate() {
        let piece = Piece {
            id: rail_ids.get(n).copied().unwrap_or(n as u64 + 1),
            min: d.length,
            max: d.length,
        };
        match sections
            .iter_mut()
            .find(|(w, h, _)| *w == d.width && *h == d.height)
        {
            Some((_, _, pieces)) => pieces.push(piece),
            None => sections.push((d.width, d.height, vec![piece])),
        }
    }
    let mut marks = novo_layout::marks::rail_marks(&layout.rails);
    let planned: Vec<novo_layout::Duct> = all
        .iter()
        .enumerate()
        .map(|(n, d)| novo_layout::Duct {
            id: rail_ids.get(n).copied().unwrap_or(n as u64 + 1),
            x: d.x,
            y: d.y,
            length: d.length,
            width: d.width,
            vertical: d.vertical,
        })
        .collect();
    marks.extend(novo_layout::marks::duct_marks(&planned));
    let tight = novo_layout::stock::tight_rails(&layout.rails, &layout.placements);
    Some(CutLists {
        marks,
        tight,
        rails,
        ducts: sections
            .into_iter()
            .map(|(w, h, pieces)| (w, h, optimise(&pieces, stock)))
            .collect(),
        duct_names: novo_reports::duct_names(project),
    })
}

fn summary(ui: &mut egui::Ui, plan: &CutPlan) {
    ui.label(format!(
        "{} bar{} of {:.0} mm; {:.0} mm to keep, {:.0} mm scrap",
        plan.bars_needed(),
        if plan.bars_needed() == 1 { "" } else { "s" },
        plan.stock.length,
        plan.reusable(),
        plan.scrap()
    ));
    if plan.budget_hit {
        crate::app::window_help::add(
            ui.ctx(),
            "The search stopped early; fewer bars may be possible.",
        );
    }
}

/// The floating "Rails and ducts" cut list. Returns the rail lengths to set
/// when the person asks to trim the rails.
pub(in crate::app) fn show_cut_window(
    ctx: &egui::Context,
    state: &mut RulesState,
    lists: Option<&CutLists>,
) -> Option<Ask> {
    if !state.cut_open {
        return None;
    }
    let mut open = true;
    let mut ask = None;
    crate::app::panel::dialog(ctx, "Cut list: rails and ducts", [460.0, 0.0])
        .open(crate::app::panel::esc(ctx, &mut open))
        .show(ctx, |ui| {
            let Some(lists) = lists else {
                ui.label("Nothing to cut: no mounting plate yet.");
                crate::app::window_help::add(ui.ctx(), "This panel has no mounting plate yet.");
                return;
            };
            crate::app::dialog_ui::explained(ui, "Stock bars", "Stock bars of 2000 mm, 2 mm saw cut. Rails are cut shorter than the plate only when that saves a bar.");
            ui.add_space(4.0);
            if let Some((plan, pieces)) = &lists.rails {
                ui.strong("DIN rail");
                summary(ui, plan);
                let label = |id: u64| {
                    lists
                        .marks
                        .get(&id)
                        .cloned()
                        .unwrap_or_else(|| format!("Rail {id}"))
                };
                for (n, bar) in plan.bars.iter().enumerate() {
                    ui.label(format!("{}. {}", n + 1, bar.line(&plan.stock, &label)));
                }
                if !lists.tight.is_empty() {
                    let names: Vec<String> = lists.tight.iter().map(|id| label(*id)).collect();
                    ui.label(format!(
                        "{} {} shorter than its devices plus 10 mm at each end",
                        names.join(", "),
                        if names.len() == 1 { "is" } else { "are" }
                    ));
                }
                let changes: Vec<(u64, f64)> = plan
                    .lengths
                    .iter()
                    .filter(|(id, len)| {
                        pieces
                            .iter()
                            .find(|p| p.id == *id)
                            .is_some_and(|p| (p.max - len).abs() > 0.5)
                    })
                    .copied()
                    .collect();
                let label = if changes.is_empty() {
                    "Apply lengths".to_owned()
                } else {
                    format!("Apply lengths ({} rails)", changes.len())
                };
                if ui
                    .add_enabled(!changes.is_empty(), egui::Button::new(label))
                    .on_hover_text(if changes.is_empty() {
                        "The rails already have these lengths"
                    } else {
                        "Shortens the rails on the plate to the lengths above; one undo step"
                    })
                    .clicked()
                {
                    ask = Some(Ask::SetRailLengths(changes));
                }
                ui.add_space(6.0);
            }
            for (w, h, plan) in &lists.ducts {
                ui.strong(format!("Duct {w:.0} x {h:.0}"));
                summary(ui, plan);
                // The mark of the drawing; where the wire production report
                // calls the same duct something else, that name follows.
                let label = |id: u64| match (lists.marks.get(&id), lists.duct_names.get(&id)) {
                    (Some(mark), Some(wire)) if mark != wire => format!("{mark} (wires: {wire})"),
                    (Some(mark), _) => mark.clone(),
                    (None, Some(wire)) => wire.clone(),
                    (None, None) => "duct ?".to_owned(),
                };
                for (n, bar) in plan.bars.iter().enumerate() {
                    ui.label(format!("{}. {}", n + 1, bar.line(&plan.stock, &label)));
                }
                ui.add_space(6.0);
            }
            if lists.rails.is_none() && lists.ducts.is_empty() {
                ui.label("Nothing to cut: no rails or ducts on the plate yet.");
                crate::app::window_help::add(ui.ctx(), "No rails or ducts on the plate yet. Place all adds them.");
            }
        });
    state.cut_open = open;
    ask
}
