//! The Quality tab of the Parts window: how complete each part's data is,
//! what is missing, and an export of that list. A thin view over
//! `novo_parts::quality` (lane PARTS-Q).
//!
//! The tab sits next to the part list: Parts window > Quality. Nothing here
//! changes the catalog; the score only reports what is recorded.

use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Instant, SystemTime};

use novo_parts::{
    Catalog, Criterion, DuplicateGroup, Fill, Grade, PartKey, PartQuality, QualityReport,
    QueueItem, ReviewLedger, Trust, assess, review_path_for,
};

use crate::app::revisions::today;

/// Which side of the Parts window is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Side {
    #[default]
    Parts,
    Quality,
    Duplicates,
    Review,
}

/// State of the Quality tab.
#[derive(Default)]
pub(crate) struct QualityTab {
    side: Side,
    /// Only parts with a gap on this line; `None` lists every incomplete part.
    filter: Option<Criterion>,
    picked: Option<PartKey>,
    /// The scores and the catalog size they were computed for.
    report: Option<(usize, QualityReport)>,
    /// Duplicate groups and the catalog size they were found for.
    dupes: Option<(usize, Vec<DuplicateGroup>)>,
    /// The group picked in the Duplicates view (index into the list).
    group: Option<usize>,
    /// Result of the last export, shown beside the button.
    note: Option<String>,
    review: ReviewState,
}

impl QualityTab {
    /// The Quality tab is filtered to the parts that have no price.
    pub(crate) fn shows_price_gap(&self) -> bool {
        self.side == Side::Quality && self.filter == Some(Criterion::Price)
    }

    /// A duplicate group is open for comparing.
    pub(crate) fn has_duplicate_picked(&self) -> bool {
        self.side == Side::Duplicates && self.group.is_some()
    }
}

/// State of the Review tab.
#[derive(Default)]
struct ReviewState {
    /// Decisions read from the file next to the catalog; loaded on first use.
    ledger: Option<ReviewLedger>,
    /// Why the file could not be read; decisions are blocked meanwhile, so a
    /// broken file is never overwritten.
    error: Option<String>,
    /// The queue and the catalog size it was built for.
    queue: Option<(usize, Vec<QueueItem>)>,
    picked: Option<PartKey>,
    /// Reason typed for a rejection.
    reject_note: String,
    /// Source file whose Approve all awaits a second click.
    confirm_file: Option<String>,
    /// Result of the last save.
    note: Option<String>,
}

impl ReviewState {
    fn load(&mut self, path: Option<&Path>) {
        if self.ledger.is_some() || self.error.is_some() {
            return;
        }
        match path.map(ReviewLedger::load) {
            Some(Err(e)) => self.error = Some(e.to_string()),
            Some(Ok(ledger)) => self.ledger = Some(ledger),
            None => self.ledger = Some(ReviewLedger::new()),
        }
    }

    fn ensure(&mut self, catalog: &Catalog, path: Option<&Path>) {
        self.load(path);
        let stale = self
            .queue
            .as_ref()
            .is_none_or(|(len, _)| *len != catalog.len());
        if stale {
            let ledger = self.ledger.clone().unwrap_or_default();
            self.queue = Some((catalog.len(), ledger.queue(catalog)));
        }
    }

    fn waiting(&self) -> usize {
        self.queue.as_ref().map_or(0, |(_, q)| q.len())
    }
}

impl QualityTab {
    /// Scores again when the catalog changed size or the user asked.
    fn ensure(&mut self, catalog: &Catalog) {
        let stale = self
            .report
            .as_ref()
            .is_none_or(|(len, _)| *len != catalog.len());
        if stale {
            self.report = Some((catalog.len(), novo_parts::quality_report(catalog)));
        }
    }
}

/// Draws the Parts / Quality switch. While Quality is showing it draws the
/// tab and returns `Some`; the Parts window then skips its own list. The
/// inner value is the part to open in the list when the user asked for one.
pub(crate) fn tab(
    ui: &mut egui::Ui,
    state: &mut QualityTab,
    catalog: &Catalog,
    review_path: Option<&Path>,
) -> Option<Option<PartKey>> {
    let mut at = match state.side {
        Side::Parts => 0,
        Side::Quality => 1,
        Side::Duplicates => 2,
        Side::Review => 3,
    };
    state.review.ensure(catalog, review_path);
    let review_label = match state.review.waiting() {
        0 => "Review".to_owned(),
        n => format!("Review ({n})"),
    };
    let (changed, rects) = novo_theme::widgets::tabs_with_rects(
        ui,
        &mut at,
        &["Parts", "Quality", "Duplicates", &review_label],
    );
    for (i, id, label) in [
        (0, "parts.tab_parts", "Parts tab"),
        (1, "parts.tab_quality", "Quality tab"),
        (2, "parts.tab_duplicates", "Duplicates tab"),
        (3, "parts.tab_review", "Review tab"),
    ] {
        if let Some(rect) = rects.get(i) {
            crate::app::cabinet::bar::note_rect(ui.ctx(), id, label, *rect, changed && at == i);
        }
    }
    state.side = [Side::Parts, Side::Quality, Side::Duplicates, Side::Review][at];
    ui.add_space(4.0);
    let jump = match state.side {
        Side::Parts => return None,
        Side::Quality => quality_ui(ui, state, catalog),
        Side::Duplicates => duplicates_ui(ui, state, catalog),
        Side::Review => review_ui(ui, &mut state.review, catalog, review_path),
    };
    if jump.is_some() {
        state.side = Side::Parts;
    }
    Some(jump)
}

/// The width of the detail beside a list, and how far it may be dragged. A docked window is
/// too narrow for the usual width, which left the list showing "..." for every part name.
fn detail_width(room: f32, usual: f32, least: f32) -> (f32, std::ops::RangeInclusive<f32>) {
    let most = (room * 0.6).max(80.0);
    let least = least.min(room * 0.35).max(80.0);
    (usual.min(room * 0.4).max(least), least..=most.max(least))
}

/// The Duplicates view: groups of parts that look like one article, and
/// the values they disagree on. Returns the part to open in the list.
fn duplicates_ui(ui: &mut egui::Ui, state: &mut QualityTab, catalog: &Catalog) -> Option<PartKey> {
    let stale = state
        .dupes
        .as_ref()
        .is_none_or(|(len, _)| *len != catalog.len());
    if stale {
        state.dupes = Some((catalog.len(), novo_parts::duplicate_groups(catalog)));
        state.group = None;
    }
    let (_, groups) = state.dupes.as_ref()?;
    let mut jump = None;
    let mut picked = state.group.filter(|i| *i < groups.len());
    if groups.is_empty() {
        ui.weak("No duplicates found");
        crate::app::window_help::add(
            ui.ctx(),
            "Parts are compared by order number and type number.",
        );
        return None;
    }
    let mut refresh = false;
    ui.horizontal(|ui| {
        ui.weak(format!("{} groups", groups.len()));
        crate::app::window_help::add(
            ui.ctx(),
            "Only values both parts record are compared; a missing value is not a conflict.",
        );
        refresh = ui
            .small_button("Refresh")
            .on_hover_text("Find duplicates again after editing parts")
            .clicked();
    });
    ui.separator();
    let (width, range) = detail_width(ui.available_width(), 340.0, 260.0);
    egui::Panel::right("parts_duplicates_detail")
        .default_size(width)
        .size_range(range)
        .resizable(true)
        .show(ui, |ui| {
            let Some(group) = picked.and_then(|i| groups.get(i)) else {
                ui.weak("Pick a group to compare its parts.");
                return;
            };
            ui.strong(group.reason.label());
            ui.add_space(4.0);
            for key in &group.members {
                let name = catalog.get(key).map_or_else(String::new, |p| p.to_string());
                if ui.link(name).on_hover_text("Show in Parts").clicked() {
                    jump = Some(key.clone());
                }
            }
            ui.add_space(6.0);
            if group.conflicts.is_empty() {
                ui.weak("No recorded value differs.");
            }
            for c in &group.conflicts {
                ui.strong(&c.field);
                for (key, value) in group.members.iter().zip(&c.values) {
                    // Members of a type-number group share the maker, so name each
                    // by its order number (the maker when that is empty).
                    let who = catalog.get(key).map_or("", |p| {
                        if p.order_number.is_empty() {
                            p.manufacturer.as_str()
                        } else {
                            p.order_number.as_str()
                        }
                    });
                    ui.weak(format!(
                        "{who}: {}",
                        value.as_deref().unwrap_or("not recorded")
                    ));
                }
            }
        });
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show_rows(ui, 24.0, groups.len(), |ui, range| {
            for i in range {
                let group = &groups[i];
                let first = catalog
                    .get(&group.members[0])
                    .map_or_else(String::new, |p| p.order_number.clone());
                let text = format!(
                    "{}  {} parts  {}",
                    first,
                    group.members.len(),
                    group.reason.label()
                );
                let row = ui.add(egui::Button::selectable(picked == Some(i), text).truncate());
                if row.clicked() {
                    picked = Some(i);
                }
                if i == 0 {
                    crate::app::cabinet::bar::note_rect(
                        ui.ctx(),
                        "parts.duplicate_first",
                        "First duplicate group",
                        row.rect,
                        row.clicked(),
                    );
                }
            }
        });
    });
    state.group = picked;
    if refresh {
        state.dupes = None;
    }
    jump
}

/// The Review tab: imported parts nobody has looked at. Imported data stays
/// untrusted until a person approves exactly what is in the catalog now.
/// Returns the part to open in the list.
fn review_ui(
    ui: &mut egui::Ui,
    state: &mut ReviewState,
    catalog: &Catalog,
    path: Option<&Path>,
) -> Option<PartKey> {
    let mut jump = None;
    let mut refresh = false;
    let mut decide: Option<(Vec<PartKey>, bool)> = None;
    let blocked = state.error.clone();
    // Taken out for the frame so the list is not copied; put back below.
    let held = state.queue.take();
    let queue: &[QueueItem] = held.as_ref().map_or(&[], |(_, q)| q.as_slice());
    let picked = state
        .picked
        .clone()
        .filter(|k| queue.iter().any(|q| &q.key == k));

    ui.horizontal_wrapped(|ui| {
        if queue.is_empty() {
            ui.weak("Nothing waits for review");
            crate::app::window_help::add(
                ui.ctx(),
                "Imported parts show up here until you approve them.",
            );
        } else {
            ui.strong(format!("{} imported parts not reviewed yet", queue.len()));
            crate::app::window_help::add(
                ui.ctx(),
                "Review is a record, not a gate: nothing else in KoperCAD reads it yet.",
            );
        }
        refresh = ui
            .small_button("Refresh")
            .on_hover_text("Build the queue again after editing parts")
            .clicked();
    });
    if let Some(e) = &blocked {
        let flag = crate::app::parts::flags::RowFlag::new(
            novo_flags::Severity::Red,
            "Decisions switched off",
            [format!(
                "{e}. Decisions are switched off so the file is not overwritten."
            )],
        );
        ui.horizontal(|ui| {
            crate::app::parts::flags::inline(ui, &flag);
            ui.label("Decisions switched off");
        });
    }
    // One button per source file, for approving a whole import after a spot check.
    let mut files: Vec<(String, Vec<PartKey>)> = Vec::new();
    for item in queue {
        match files.iter_mut().find(|(f, _)| *f == item.file) {
            Some((_, keys)) => keys.push(item.key.clone()),
            None => files.push((item.file.clone(), vec![item.key.clone()])),
        }
    }
    if files.len() > 1 || files.first().is_some_and(|(_, k)| k.len() > 1) {
        ui.horizontal_wrapped(|ui| {
            ui.weak("By file:");
            for (file, keys) in &files {
                let name = if file.is_empty() {
                    "unknown file"
                } else {
                    file
                };
                let confirming = state.confirm_file.as_deref() == Some(file.as_str());
                let text = if confirming {
                    format!("Approve all {} from {name}?", keys.len())
                } else {
                    format!("{name} ({})", keys.len())
                };
                let click = ui.add_enabled(blocked.is_none(), egui::Button::new(text));
                if click.clicked() {
                    if confirming {
                        decide = Some((keys.clone(), true));
                        state.confirm_file = None;
                    } else {
                        state.confirm_file = Some(file.clone());
                    }
                }
            }
        });
    }
    ui.separator();

    let (width, range) = detail_width(ui.available_width(), 320.0, 260.0);
    egui::Panel::right("parts_review_detail")
        .default_size(width)
        .size_range(range)
        .resizable(true)
        .show(ui, |ui| {
            let Some(item) = picked
                .as_ref()
                .and_then(|k| queue.iter().find(|q| &q.key == k))
            else {
                ui.weak("No part picked");
                crate::app::window_help::add(ui.ctx(), "Pick a part to look at what was imported.");
                return;
            };
            ui.heading(&item.order_number);
            ui.label(&item.manufacturer);
            if !item.description.is_empty() {
                ui.weak(&item.description);
            }
            ui.add_space(4.0);
            let flag = crate::app::parts::flags::RowFlag::new(
                novo_flags::Severity::Yellow,
                item.trust.label(),
                [trust_tooltip(&item.trust)],
            );
            ui.horizontal(|ui| {
                crate::app::parts::flags::inline(ui, &flag);
                ui.label(item.trust.label());
            });
            if let Some(part) = catalog.get(&item.key) {
                if let Some(p) = &part.provenance {
                    ui.weak(format!("From {} {}", p.source, p.file));
                    if !p.imported.is_empty() {
                        ui.weak(format!("Imported {}", p.imported));
                    }
                }
                ui.add_space(4.0);
                let done = assess(part);
                ui.label(format!("{} % complete", done.percent));
                for f in done.gaps() {
                    ui.weak(format!("{}: {}", f.criterion.label(), f.note));
                }
            }
            ui.add_space(8.0);
            ui.add_enabled_ui(blocked.is_none(), |ui| {
                if ui.button("Approve").clicked() {
                    decide = Some((vec![item.key.clone()], true));
                }
                ui.add(
                    egui::TextEdit::singleline(&mut state.reject_note)
                        .hint_text("Why not (optional)")
                        .desired_width(f32::INFINITY),
                );
                if ui.button("Reject").clicked() {
                    decide = Some((vec![item.key.clone()], false));
                }
            });
            if ui.button("Show in Parts").clicked() {
                jump = Some(item.key.clone());
            }
        });
    let mut pick = None;
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show_rows(ui, 24.0, queue.len(), |ui, range| {
            for item in &queue[range] {
                let text = format!(
                    "{:>3} %  {}  {}  {}",
                    item.percent, item.manufacturer, item.order_number, item.description
                );
                let marker = if item.trust == novo_parts::Trust::ChangedSinceReview {
                    " (changed)"
                } else {
                    ""
                };
                let on = picked.as_ref() == Some(&item.key);
                if ui
                    .add(egui::Button::selectable(on, format!("{text}{marker}")).truncate())
                    .clicked()
                {
                    pick = Some(item.key.clone());
                }
            }
        });
    });
    state.queue = held;
    if let Some(k) = pick {
        state.picked = Some(k);
    }
    if let Some((keys, approve)) = decide {
        apply_decision(state, catalog, path, &keys, approve);
    }
    if refresh {
        state.queue = None;
    }
    if let Some(note) = &state.note {
        ui.weak(note);
    }
    jump
}

/// Records the decision, saves the ledger and rebuilds the queue.
fn apply_decision(
    state: &mut ReviewState,
    catalog: &Catalog,
    path: Option<&Path>,
    keys: &[PartKey],
    approve: bool,
) {
    let Some(ledger) = state.ledger.as_mut() else {
        return;
    };
    let date = today();
    if approve {
        let n = ledger.approve_all(catalog, keys, &date);
        state.note = Some(format!(
            "Approved {n} part{}",
            if n == 1 { "" } else { "s" }
        ));
    } else {
        for part in keys.iter().filter_map(|k| catalog.get(k)) {
            ledger.reject(part, &date, state.reject_note.trim());
        }
        state.reject_note.clear();
        state.note = Some(
            "Rejected. Recorded in parts-review.json; parts are not blocked anywhere yet.".into(),
        );
    }
    if let Some(path) = path
        && let Err(e) = ledger.save(path)
    {
        state.note = Some(e.to_string());
    }
    state.queue = None;
}

// ---------------------------------------------------------------------
// Trust marks for the part picker and the Parts list
// ---------------------------------------------------------------------

/// How long the ledger file is trusted to be unchanged before it is looked
/// at again, so a list that draws every frame does not touch the disk.
const LEDGER_RECHECK: std::time::Duration = std::time::Duration::from_secs(1);

/// The review ledger of one catalog, read again when its file changes.
struct LedgerCache {
    path: PathBuf,
    stamp: Option<SystemTime>,
    checked: Instant,
    ledger: ReviewLedger,
}

static LEDGER: Mutex<Option<LedgerCache>> = Mutex::new(None);

/// Whether `part` is trusted, from the review file next to the catalog at
/// `catalog_path`. A missing or unreadable file reads as no decisions, so an
/// imported part shows as not reviewed. Without a catalog folder there are
/// no decisions either.
pub(crate) fn trust_at(catalog_path: Option<&Path>, part: &novo_parts::CatalogPart) -> Trust {
    let Some(catalog_path) = catalog_path else {
        return ReviewLedger::new().trust_of(part);
    };
    let path = review_path_for(catalog_path);
    let Ok(mut guard) = LEDGER.lock() else {
        return ReviewLedger::new().trust_of(part);
    };
    let fresh = guard
        .as_ref()
        .is_some_and(|c| c.path == path && c.checked.elapsed() < LEDGER_RECHECK);
    if !fresh {
        let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let same = guard
            .as_ref()
            .is_some_and(|c| c.path == path && c.stamp == stamp);
        if same {
            if let Some(c) = guard.as_mut() {
                c.checked = Instant::now();
            }
        } else {
            *guard = Some(LedgerCache {
                ledger: ReviewLedger::load(&path).unwrap_or_default(),
                path,
                stamp,
                checked: Instant::now(),
            });
        }
    }
    guard.as_ref().map_or_else(
        || ReviewLedger::new().trust_of(part),
        |c| c.ledger.trust_of(part),
    )
}

/// The trust of `part` in the user's own catalog.
pub(crate) fn user_trust(part: &novo_parts::CatalogPart) -> Trust {
    trust_at(novo_parts::user_catalog_path().as_deref(), part)
}

/// A short tag for a part that nobody has vouched for; `None` when there is
/// nothing to say (authored, reviewed, or no recorded origin).
pub(crate) fn trust_tag(trust: &Trust) -> Option<&'static str> {
    match trust {
        Trust::Unreviewed => Some("Unreviewed"),
        Trust::ChangedSinceReview => Some("Changed since review"),
        Trust::Rejected { .. } => Some("Rejected"),
        Trust::Authored | Trust::Reviewed { .. } | Trust::Unrecorded => None,
    }
}

/// What the tag means. The part still works: nothing is blocked.
pub(crate) fn trust_tooltip(trust: &Trust) -> String {
    match trust {
        Trust::Unreviewed => {
            "Imported from a maker file and not looked at yet. The part still works; \
            check its data in Parts > Review."
                .to_owned()
        }
        Trust::ChangedSinceReview => "Reviewed once, but its data changed since. The part still \
            works; look at it again in Parts > Review."
            .to_owned(),
        Trust::Rejected { date, note } => {
            let why = if note.is_empty() {
                String::new()
            } else {
                format!(" ({note})")
            };
            format!(
                "Rejected on {date}{why}. The part is not blocked, but someone decided its data should not be used."
            )
        }
        _ => String::new(),
    }
}

/// Draws the tag as a small coloured label; nothing for a trusted part.
pub(crate) fn trust_badge(ui: &mut egui::Ui, trust: &Trust) {
    let Some(tag) = trust_tag(trust) else {
        return;
    };
    let severity = match trust {
        Trust::Rejected { .. } => novo_flags::Severity::Red,
        _ => novo_flags::Severity::Yellow,
    };
    let flag = crate::app::parts::flags::RowFlag::new(severity, tag, [trust_tooltip(trust)]);
    crate::app::parts::flags::inline(ui, &flag);
    ui.small(tag);
}

fn grade_color(grade: Grade) -> egui::Color32 {
    match grade {
        Grade::Good => crate::theme::ui_palette().success,
        Grade::Fair => crate::theme::ui_palette().warning,
        Grade::Poor => crate::theme::ui_palette().error,
    }
}

fn fill_color(fill: Fill) -> egui::Color32 {
    match fill {
        Fill::Complete => crate::theme::ui_palette().success,
        Fill::Partial => crate::theme::ui_palette().warning,
        Fill::Missing => crate::theme::ui_palette().error,
    }
}

fn quality_ui(ui: &mut egui::Ui, state: &mut QualityTab, catalog: &Catalog) -> Option<PartKey> {
    let mut refresh = false;
    let mut export = false;
    let mut jump = None;
    state.ensure(catalog);
    let (_, report) = state.report.as_ref()?;
    let filter = state.filter;
    let mut next_filter = filter;
    let mut picked = state.picked.clone();
    crate::app::window_help::add(
        ui.ctx(),
        "Each part is scored on what the catalog records for it: dimensions, terminals, power loss, 3D model, price and origin. A gap is a missing value, not a wrong one.",
    );
    crate::app::window_help::add(
        ui.ctx(),
        "Export missing data saves a CSV that opens in Excel.",
    );

    ui.horizontal_wrapped(|ui| {
        if report.is_empty() {
            ui.weak("The catalog has no parts.");
        } else {
            let avg = report.average_percent().unwrap_or(0.0);
            ui.strong(format!("{avg:.0} % complete on average"));
            for grade in [Grade::Good, Grade::Fair, Grade::Poor] {
                ui.colored_label(
                    grade_color(grade),
                    format!(
                        "{} {}",
                        report.count_grade(grade),
                        grade.label().to_lowercase()
                    ),
                );
            }
            ui.weak(format!("of {} parts", report.len()));
        }
        // In the line's own flow: laid out from the right they were drawn over the counts
        // once the line wrapped (CHW-98).
        if ui.small_button("Refresh").clicked() {
            refresh = true;
        }
        if ui
            .small_button("Export missing data")
            .on_hover_text("Saves a CSV of every part with a gap and what is missing")
            .clicked()
        {
            export = true;
        }
    });
    let chips = ui.horizontal_wrapped(|ui| {
        ui.weak("Gaps:");
        if ui
            .add(egui::Button::selectable(filter.is_none(), "All"))
            .clicked()
        {
            next_filter = None;
        }
        for c in Criterion::ALL {
            let text = format!("{} {}", c.label(), report.count_gaps(c));
            let chip = ui.add(egui::Button::selectable(filter == Some(c), text));
            if chip.clicked() {
                next_filter = Some(c);
            }
            if c == Criterion::Price {
                crate::app::cabinet::bar::note_rect(
                    ui.ctx(),
                    "parts.quality_price",
                    "Price chip",
                    chip.rect,
                    chip.clicked(),
                );
            }
        }
    });
    crate::app::cabinet::bar::note_rect_in(
        ui,
        "parts.quality_chips",
        "Gaps chips",
        chips.response.rect,
        false,
    );
    ui.separator();

    let rows: Vec<&PartQuality> = match filter {
        Some(c) => report.with_gap(c),
        None => report.incomplete(),
    };
    let detail = picked
        .as_ref()
        .and_then(|k| report.rows.iter().find(|r| &r.key == k));
    let (width, range) = detail_width(ui.available_width(), 300.0, 240.0);
    egui::Panel::right("parts_quality_detail")
        .default_size(width)
        .size_range(range)
        .resizable(true)
        .show(ui, |ui| match detail {
            Some(row) => {
                if let Some(key) = detail_ui(ui, row) {
                    jump = Some(key);
                }
            }
            None => {
                ui.weak("Pick a part to see what is missing.");
            }
        });
    egui::CentralPanel::default().show(ui, |ui| {
        if rows.is_empty() {
            ui.weak(if report.is_empty() {
                ""
            } else {
                "Nothing is missing here."
            });
            return;
        }
        egui::ScrollArea::vertical().show_rows(ui, 24.0, rows.len(), |ui, range| {
            for row in &rows[range] {
                let done = &row.completeness;
                ui.horizontal(|ui| {
                    ui.colored_label(grade_color(done.grade()), format!("{:>3} %", done.percent));
                    let selected = picked.as_ref() == Some(&row.key);
                    let text = format!(
                        "{}  {}  {}",
                        row.manufacturer, row.order_number, row.description
                    );
                    if ui
                        .add(egui::Button::selectable(selected, text).truncate())
                        .clicked()
                    {
                        picked = Some(row.key.clone());
                    }
                });
            }
        });
    });

    if export {
        state.note = Some(export_csv(&report.missing_csv()));
    }
    state.filter = next_filter;
    state.picked = picked;
    if refresh {
        state.report = None;
    }
    if let Some(note) = &state.note {
        ui.weak(note);
    }
    jump
}

/// The right-hand panel: one line per criterion with the reason, and the
/// button that opens the part in the list. Returns the part to open.
fn detail_ui(ui: &mut egui::Ui, row: &PartQuality) -> Option<PartKey> {
    let mut open = None;
    ui.heading(&row.order_number);
    ui.label(&row.manufacturer);
    if !row.description.is_empty() {
        ui.weak(&row.description);
    }
    ui.add_space(6.0);
    ui.colored_label(
        grade_color(row.completeness.grade()),
        format!("{} % complete", row.completeness.percent),
    );
    ui.add_space(6.0);
    for f in &row.completeness.findings {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(fill_color(f.fill), format!("{:<10}", f.fill.label()));
            ui.strong(f.criterion.label());
        });
        if !f.note.is_empty() {
            ui.weak(&f.note);
        }
    }
    ui.add_space(8.0);
    if ui.button("Show in Parts").clicked() {
        open = Some(row.key.clone());
    }
    open
}

/// Asks where to save and writes the report; returns the line to show.
fn export_csv(csv: &str) -> String {
    let Some(path) = crate::dialogs::FileDialog::new()
        .set_title("Save the missing-data report")
        .set_file_name("parts-missing-data.csv")
        .add_filter("CSV", &["csv"])
        .save_file()
    else {
        return "Export cancelled".into();
    };
    // The byte order mark makes Excel read the accents as UTF-8.
    match std::fs::write(&path, with_bom(csv)) {
        Ok(()) => format!("Saved {}", path.display()),
        Err(e) => format!("Could not save {}: {e}", path.display()),
    }
}

/// The CSV as bytes with a UTF-8 byte order mark in front.
fn with_bom(csv: &str) -> Vec<u8> {
    let mut bytes = b"\xEF\xBB\xBF".to_vec();
    bytes.extend_from_slice(csv.as_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_parts::CatalogPart;

    #[test]
    fn the_saved_csv_starts_with_a_byte_order_mark_for_excel() {
        let bytes = with_bom("Manufacturer,Ä\n");
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
        assert_eq!(&bytes[3..], "Manufacturer,Ä\n".as_bytes());
    }

    #[test]
    fn the_scores_follow_the_catalog_size() {
        let mut catalog = Catalog::new();
        let mut tab = QualityTab::default();
        tab.ensure(&catalog);
        assert!(tab.report.as_ref().unwrap().1.is_empty());
        catalog.upsert(CatalogPart::new("ABB", "S201-B16"));
        tab.ensure(&catalog);
        assert_eq!(tab.report.as_ref().unwrap().1.len(), 1);
    }

    #[test]
    fn tags_name_only_the_parts_nobody_vouched_for() {
        assert_eq!(trust_tag(&Trust::Unreviewed), Some("Unreviewed"));
        assert_eq!(
            trust_tag(&Trust::ChangedSinceReview),
            Some("Changed since review")
        );
        assert_eq!(trust_tag(&Trust::Authored), None);
        assert_eq!(trust_tag(&Trust::Unrecorded), None);
        assert!(trust_tooltip(&Trust::Unreviewed).contains("still works"));
    }

    #[test]
    fn the_ledger_cache_follows_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let catalog_path = dir.path().join("parts.json");
        let catalog = imported_catalog();
        let part = &catalog.parts()[0];
        assert_eq!(trust_at(Some(&catalog_path), part), Trust::Unreviewed);
        let mut ledger = ReviewLedger::new();
        ledger.approve(part, "2026-10-17");
        ledger.save(&review_path_for(&catalog_path)).unwrap();
        // Within the recheck interval the old answer may stand; wait it out.
        std::thread::sleep(LEDGER_RECHECK + std::time::Duration::from_millis(50));
        assert!(matches!(
            trust_at(Some(&catalog_path), part),
            Trust::Reviewed { .. }
        ));
    }

    fn imported_catalog() -> Catalog {
        let mut c = Catalog::new();
        let mut p = CatalogPart::new("WAGO", "2002-1201");
        p.provenance = Some(novo_parts::Provenance {
            source: "import:bmecat".into(),
            file: "wago.xml".into(),
            ..Default::default()
        });
        c.upsert(p);
        c
    }

    #[test]
    fn approving_saves_the_ledger_and_empties_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("parts-review.json");
        let catalog = imported_catalog();
        let mut state = ReviewState::default();
        state.ensure(&catalog, Some(&path));
        assert_eq!(state.waiting(), 1);
        let keys = vec![catalog.parts()[0].key()];
        apply_decision(&mut state, &catalog, Some(&path), &keys, true);
        state.ensure(&catalog, Some(&path));
        assert_eq!(state.waiting(), 0);
        // A fresh start reads the decision back.
        let mut again = ReviewState::default();
        again.ensure(&catalog, Some(&path));
        assert_eq!(again.waiting(), 0);
    }

    #[test]
    fn a_broken_review_file_blocks_decisions_and_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("parts-review.json");
        std::fs::write(&path, "garbage").unwrap();
        let catalog = imported_catalog();
        let mut state = ReviewState::default();
        state.ensure(&catalog, Some(&path));
        assert!(state.error.is_some());
        let keys = vec![catalog.parts()[0].key()];
        apply_decision(&mut state, &catalog, Some(&path), &keys, true);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "garbage");
    }
}
