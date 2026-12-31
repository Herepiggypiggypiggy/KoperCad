//! The part picker: search the catalog and give a device or a cable its
//! part. It is one list used in two places: the inspector's Part row
//! (select a device, Part > Choose part) and the cable controls of the
//! Cables drawer (Ctrl+4, pick a cable). The Parts window has its own
//! "Use for selected device" button for the part it shows.
//!
//! A device's rows show how well each part matches the device (its kind, the
//! coil voltage of its circuit, its rating) and rank by it; every row also
//! shows how complete the part's data is (the Quality score of the Parts
//! window), so a poorly described part is visible before it is used.
//! An assignment is one undo step.

use super::{Level, NovoApp};
use eframe::egui;
use novo_core::{AnyId, Command, DeviceId, Project, Record};
use novo_parts::{
    AssignMode, Catalog, CatalogPart, Fill, Fit, Grade, PartKey, assess, assign_part,
    suggestions_for_device_loaded,
};

/// How many rows the list shows; the search narrows it.
const LIMIT: usize = 30;

/// The catalog the pickers search: loaded the first time one opens, and again whenever the
/// person's catalog file has changed on disk (an import in the Parts window adds parts the
/// pickers must find without a restart).
#[derive(Default)]
pub(super) struct PickerCatalog {
    catalog: Option<Catalog>,
    /// Size, modification time and the count of catalog writes in this process when `catalog`
    /// was read. The count catches a write that left size and time as they were.
    stamp: Option<Stamp>,
}

type Stamp = (u64, std::time::SystemTime, u64);

/// What identifies the catalog file at `path` as it is now, `None` when there is none.
fn catalog_stamp(path: Option<&std::path::Path>) -> Option<Stamp> {
    let meta = std::fs::metadata(path?).ok()?;
    Some((
        meta.len(),
        meta.modified().ok()?,
        novo_parts::catalog_saves(path?),
    ))
}

impl PickerCatalog {
    /// The catalog, loaded on first use and read again when the catalog file changed since.
    /// A catalog file that cannot be read falls back to the starter set; the reason is returned
    /// once (the file is not read again until it changes).
    pub(super) fn ensure(&mut self) -> Option<String> {
        self.ensure_at(novo_parts::user_catalog_path().as_deref())
    }

    /// [`PickerCatalog::ensure`] for the user's catalog file at `path`.
    fn ensure_at(&mut self, path: Option<&std::path::Path>) -> Option<String> {
        let stamp = catalog_stamp(path);
        if self.catalog.is_some() && self.stamp == stamp {
            return None;
        }
        self.stamp = stamp;
        let loaded = (|| {
            let mut catalog = Catalog::starter();
            if let Some(path) = path.filter(|p| p.exists()) {
                catalog.merge(Catalog::load(path)?);
            }
            Ok::<_, novo_parts::CatalogError>(catalog)
        })();
        match loaded {
            Ok(catalog) => {
                self.catalog = Some(catalog);
                None
            }
            Err(e) => {
                self.catalog = Some(Catalog::starter());
                Some(format!("Parts catalog: {e}"))
            }
        }
    }

    pub(super) fn get(&self) -> Option<&Catalog> {
        self.catalog.as_ref()
    }

    #[cfg(test)]
    pub(super) fn set_for_test(&mut self, catalog: Catalog) {
        self.catalog = Some(catalog);
        self.stamp = catalog_stamp(novo_parts::user_catalog_path().as_deref());
    }
}

/// Whether a picker is showing, and what is typed in its search.
#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct PartPicker {
    pub(super) open: bool,
    pub(super) query: String,
    /// The rows for the last `(scope, query)`, so a picker that stays open
    /// does not search a large catalog again every frame.
    cache: Option<(String, String, Vec<Candidate>)>,
    /// The search field takes the keyboard on the first frame after opening,
    /// so a part number typed straight away lands in it and not on the drawing.
    focus_search: bool,
}

impl PartPicker {
    /// Opens or closes the list; each opening searches afresh.
    pub(super) fn toggle(&mut self) {
        self.open = !self.open;
        self.focus_search = self.open;
        self.cache = None;
    }

    pub(super) fn close(&mut self) {
        self.open = false;
        self.cache = None;
    }

    /// The rows for `scope` (what is being searched for: a device, the
    /// cables) and the current query. `build` runs only when either changed.
    pub(super) fn rows(
        &mut self,
        scope: &str,
        build: impl FnOnce(&str) -> Vec<Candidate>,
    ) -> Vec<Candidate> {
        if let Some((s, q, rows)) = &self.cache
            && s == scope
            && *q == self.query
        {
            return rows.clone();
        }
        let rows = build(&self.query);
        self.cache = Some((scope.to_owned(), self.query.clone(), rows.clone()));
        rows
    }
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Candidate {
    pub(super) key: PartKey,
    /// `Manufacturer order-number`.
    pub(super) title: String,
    pub(super) detail: String,
    pub(super) percent: u8,
    pub(super) grade: Grade,
    /// What the part's catalog entry lacks, one phrase per gap, for the
    /// tooltip of the data tag.
    pub(super) gaps: Vec<String>,
    /// How well the part suits the device; `None` in lists with no device
    /// (cable parts).
    pub(super) fit: Option<Fit>,
    /// Whether anyone vouched for the part's imported data.
    pub(super) trust: novo_parts::Trust,
    /// The library symbol that pictures the part (its id), when a word of
    /// the part names one; the list shows it as a thumbnail.
    pub(super) symbol: Option<String>,
}

impl Candidate {
    fn of(part: &CatalogPart) -> Self {
        let quality = assess(part);
        let detail = if part.description.is_empty() {
            part.type_number.clone()
        } else {
            part.description.clone()
        };
        Candidate {
            key: part.key(),
            title: format!("{} {}", part.manufacturer, part.order_number),
            detail,
            percent: quality.percent,
            grade: quality.grade(),
            gaps: quality
                .gaps()
                .map(|f| {
                    let what = f.criterion.label();
                    match (f.fill, f.note.is_empty()) {
                        (Fill::Missing, _) => format!("{what}: missing"),
                        (_, true) => format!("{what}: incomplete"),
                        (_, false) => format!("{what}: {}", f.note),
                    }
                })
                .collect(),
            fit: None,
            trust: super::parts::quality::user_trust(part),
            symbol: crate::place_palette::symbol_for_part(
                novo_symbols::Library::shared(novo_symbols::Pack::Iec),
                part,
            )
            .map(|s| s.id.clone()),
        }
    }
}

/// Parts that suit a device: its letter code first, then whatever the
/// search finds.
pub(super) fn device_candidates(
    catalog: &Catalog,
    project: &Project,
    device: DeviceId,
    query: &str,
) -> Vec<Candidate> {
    let loads = novo_checks::motor_loads(project);
    suggestions_for_device_loaded(catalog, project, device, query, LIMIT, &loads)
        .into_iter()
        .map(|s| Candidate {
            fit: Some(s.fit),
            ..Candidate::of(s.part)
        })
        .collect()
}

/// Cable parts: the catalog parts that list cores, narrowed by the search.
pub(super) fn cable_candidates(catalog: &Catalog, query: &str) -> Vec<Candidate> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    catalog
        .parts()
        .iter()
        .filter(|p| !p.cores().is_empty())
        .filter(|p| {
            let text = format!(
                "{} {} {} {} {}",
                p.manufacturer,
                p.order_number,
                p.type_number,
                p.description,
                p.keywords.join(" ")
            )
            .to_lowercase();
            words.iter().all(|w| text.contains(w))
        })
        .take(LIMIT)
        .map(Candidate::of)
        .collect()
}

/// Green only for a strong match that rests on at least two checks: one
/// check alone (the letter code) cannot call a part strong.
fn match_color(fit: &Fit) -> egui::Color32 {
    match fit.percent {
        80.. if fit.checks >= 2 => crate::theme::ui_palette().success,
        55.. => crate::theme::ui_palette().warning,
        _ => crate::theme::ui_palette().error,
    }
}

/// What the data tag means and what is missing for this part.
fn data_tooltip(c: &Candidate) -> String {
    let mut text = format!(
        "How complete this part's catalog entry is: {}% ({}). It says nothing about whether the \
         part suits the device (that is the Match). A thin entry still works; sizes, terminals, \
         power loss and the 3D model are left out of cabinet layout, heat and reports.",
        c.percent,
        c.grade.label()
    );
    if !c.gaps.is_empty() {
        text.push_str("\n\nMissing: ");
        text.push_str(&c.gaps.join("; "));
    }
    text.push_str("\nSee Parts > Quality.");
    text
}

/// The search field and the list. Returns the part the user clicked.
pub(super) fn picker_ui(
    ui: &mut egui::Ui,
    picker: &mut PartPicker,
    candidates: &[Candidate],
    empty_hint: &str,
) -> Option<PartKey> {
    let mut chosen = None;
    let search = ui.add(
        egui::TextEdit::singleline(&mut picker.query)
            .hint_text("Search order number, type or description")
            .desired_width(f32::INFINITY),
    );
    // Opened in a short drawer the field and the list may sit below the fold:
    // bring them to the top of the visible area once, so rows can be clicked.
    let opened = std::mem::take(&mut picker.focus_search);
    if opened {
        search.request_focus();
    }
    if candidates.is_empty() {
        ui.weak(empty_hint);
    }
    let list = egui::ScrollArea::vertical()
        .id_salt("part_picker_list")
        .max_height(220.0)
        // A short drawer must not squeeze the list to a row and a half.
        .min_scrolled_height(150.0)
        .show(ui, |ui| {
            let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
            for (index, c) in candidates.iter().enumerate() {
                let thumb = c.symbol.as_deref().and_then(|id| library.get(id));
                let mut thumb_clicked = false;
                let mut response = None;
                // The whole row picks the part, not only its name (PW-A-020).
                let hover = ui.painter().add(egui::Shape::Noop);
                let builder = egui::UiBuilder::new()
                    .id_salt(("part_row", index))
                    .sense(egui::Sense::click());
                let row =
                    ui.scope_builder(builder, |ui| {
                        ui.style_mut().interaction.selectable_labels = false;
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if let Some(symbol) = thumb {
                                let t = crate::place_palette::symbol_thumbnail(
                                    ui,
                                    symbol,
                                    egui::vec2(44.0, 36.0),
                                )
                                .on_hover_text(format!(
                                    "{} (symbol of this kind of part)",
                                    symbol.name
                                ));
                                thumb_clicked = t.clicked();
                            }
                            ui.vertical(|ui| {
                                response = Some(
                                    // Truncate with an ellipsis: a narrow drawer must not break
                                    // a word in the middle (L1-07).
                                    ui.add(egui::Button::selectable(false, &c.title).truncate())
                                        .on_hover_text(format!("Use this part: {}", c.title)),
                                );
                                ui.horizontal(|ui| {
                                    if let Some(fit) = &c.fit {
                                        let p = crate::theme::ui_palette();
                                        let strong = match_color(fit) == p.success;
                                        if fit.percent < 55 {
                                            let flag = super::parts::flags::RowFlag::new(
                                                novo_flags::Severity::Red,
                                                "Weak match",
                                                [format!(
                                                    "Match {}% from {} check(s): {}",
                                                    fit.percent,
                                                    fit.checks,
                                                    fit.reasons.join(", ")
                                                )],
                                            );
                                            super::parts::flags::inline(ui, &flag);
                                        }
                                        ui.small(
                                    egui::RichText::new(format!("Match {}%", fit.percent))
                                        .color(if strong { p.success } else { p.text_secondary }),
                                )
                                .on_hover_text(format!(
                                    "How well the part suits this device, from {} check(s): {}",
                                    fit.checks,
                                    fit.reasons.join(", ")
                                ));
                                    }
                                    ui.small(
                                        egui::RichText::new(format!(
                                            "Data: {} {}%",
                                            c.grade.label(),
                                            c.percent
                                        ))
                                        .color(
                                            if c.grade == Grade::Good {
                                                crate::theme::ui_palette().success
                                            } else {
                                                crate::theme::ui_palette().text_secondary
                                            },
                                        ),
                                    )
                                    .on_hover_text(data_tooltip(c));
                                    super::parts::quality::trust_badge(ui, &c.trust);
                                    if !c.detail.is_empty() {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&c.detail).small(),
                                            )
                                            .truncate(),
                                        );
                                    }
                                });
                            });
                        });
                    });
                if row.response.contains_pointer() {
                    let fill = ui.visuals().widgets.hovered.weak_bg_fill;
                    ui.painter().set(
                        hover,
                        egui::Shape::rect_filled(row.response.rect, 4.0, fill),
                    );
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if thumb_clicked || response.is_some_and(|r| r.clicked()) || row.response.clicked()
                {
                    chosen = Some(c.key.clone());
                }
            }
        });
    if opened {
        ui.scroll_to_rect(search.rect.union(list.inner_rect), Some(egui::Align::Min));
    }
    chosen
}

/// The command that gives `device` the part, replacing its part list. The
/// part is copied into the project once. `None` when nothing would change.
pub(super) fn assign_device_command(
    project: &Project,
    catalog: &Catalog,
    device: DeviceId,
    key: &PartKey,
) -> Option<novo_core::Command> {
    let part = catalog.get(key)?;
    let command = assign_part(project, &[device], part, AssignMode::Replace)?;
    Some(on_their_rails(project, command, &[device]))
}

/// The command that gives every device of `devices` the catalog part `key`,
/// as one undo step. `None` when the part is unknown or nothing changes.
pub(super) fn assign_devices_command(
    project: &Project,
    catalog: &Catalog,
    devices: &[DeviceId],
    key: &PartKey,
) -> Option<novo_core::Command> {
    let part = catalog.get(key)?;
    let command = assign_part(project, devices, part, AssignMode::Replace)?;
    Some(on_their_rails(project, command, devices))
}

/// `command`, with every device whose size it changes centred on its rail
/// again, in the same undo step. A placement keeps its top left, so a taller
/// or wider part would otherwise hang off the rail (PW-A-019). A device that
/// now runs past the rail's end is moved back onto it when it fits.
fn on_their_rails(project: &Project, command: Command, devices: &[DeviceId]) -> Command {
    let mut after = novo_core::Document::new(project.clone());
    if after.execute(command.clone()).is_err() {
        return command;
    }
    let mut moves = Vec::new();
    for placement in project.all::<novo_core::CabinetPlacement>() {
        if !devices.contains(&placement.device) {
            continue;
        }
        let Some(rail) = placement
            .rail
            .and_then(|r| project.get::<novo_core::Rail>(r))
        else {
            continue;
        };
        let (Some(old), Some(new)) = (
            project.device(placement.device),
            after.project().device(placement.device),
        ) else {
            continue;
        };
        let old = novo_layout::model::device_size(project, old);
        let new = novo_layout::model::device_size(after.project(), new);
        if old == new {
            continue;
        }
        let (w, h) = if placement.rotated {
            (new.height, new.width)
        } else {
            (new.width, new.height)
        };
        let mut next = placement.clone();
        let end_at = |start: f64, size: f64, at: f64| {
            if size <= rail.length {
                at.min(start + rail.length - size).max(start)
            } else {
                at
            }
        };
        if rail.vertical {
            next.x = rail.x - w / 2.0;
            next.y = end_at(rail.y, h, placement.y);
            next.rail_offset = Some(next.y - rail.y);
        } else {
            next.x = end_at(rail.x, w, placement.x);
            next.y = rail.y - h / 2.0;
            next.rail_offset = Some(next.x - rail.x);
        }
        if next != *placement {
            moves.push(Command::Replace {
                record: Record::CabinetPlacement(next),
            });
        }
    }
    match command {
        Command::Batch {
            label,
            mut commands,
        } => {
            commands.extend(moves);
            Command::Batch { label, commands }
        }
        other => other,
    }
}

/// The devices a selection draws: devices themselves and the devices of
/// selected symbols, each once.
pub(super) fn selected_devices(project: &Project, selection: &[AnyId]) -> Vec<DeviceId> {
    let mut devices = Vec::new();
    for id in selection {
        let device = match id {
            AnyId::Device(d) => Some(*d),
            AnyId::Symbol(s) => project.symbol(*s).and_then(|s| s.device()),
            _ => None,
        };
        if let Some(d) = device
            && !devices.contains(&d)
        {
            devices.push(d);
        }
    }
    devices
}

impl NovoApp {
    /// The Parts window's "Use for selected device": the part goes to every
    /// selected device as one undo step.
    pub(super) fn use_part_for_selection(&mut self, part: &CatalogPart) {
        let selection = self.selection();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            self.message(Level::Info, "Open a project to assign parts");
            return;
        };
        let devices = selected_devices(project, &selection);
        if devices.is_empty() {
            self.message(Level::Info, "Select a device on the drawing first");
            return;
        }
        let title = format!("{} {}", part.manufacturer, part.order_number);
        let Some(command) = assign_part(project, &devices, part, AssignMode::Replace) else {
            self.message(Level::Info, format!("{title} is already the part"));
            return;
        };
        let command = on_their_rails(project, command, &devices);
        match self.execute(command) {
            Some(Ok(_)) => {
                self.parts_job_ok("set");
                self.remember_part(&devices, &part.key());
                self.message(
                    Level::Info,
                    format!("{title} set for {} selected", devices.len()),
                );
            }
            Some(Err(e)) => self.parts_job_failed(
                "set",
                novo_flags::Severity::Red,
                "Part not set",
                e.to_string(),
            ),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{Document, Project};

    fn project_with_contactor() -> (Project, DeviceId) {
        let mut project = Project::new("Plant");
        let (device, _) = project
            .transact("Add", |tx| {
                tx.add_device(novo_core::DeviceTag::parse("-K1").unwrap(), "Pump")
            })
            .unwrap();
        (project, device)
    }

    #[test]
    fn a_wider_part_stays_centred_on_its_rail() {
        let part = |order: &str, w: f64, h: f64| {
            let mut p = CatalogPart::new("Acme", order);
            p.letter_codes = vec!["K".into()];
            p.data.insert("width_mm".into(), novo_core::Value::Float(w));
            p.data
                .insert("height_mm".into(), novo_core::Value::Float(h));
            p
        };
        let mut catalog = Catalog::new();
        catalog.upsert(part("small", 45.0, 58.0));
        catalog.upsert(part("big", 54.0, 80.0));
        let (mut project, device) = project_with_contactor();
        let small = part("small", 45.0, 58.0).key();
        let command = assign_device_command(&project, &catalog, device, &small).unwrap();
        let mut doc = Document::new(project);
        doc.execute(command).unwrap();
        doc.transact("Rail", |tx| {
            let cab = tx.add_structure(novo_core::DeviceTag::parse("+CAB1")?, "Cabinet", true)?;
            tx.set_plate(
                cab,
                Some(novo_core::MountingPlate {
                    width: 400.0,
                    height: 500.0,
                    margin: 10.0,
                }),
            )?;
            let rail = tx.add_rail(cab, 20.0, 200.0, 100.0, novo_core::RailKind::DinRail)?;
            novo_layout::model::place_device(tx, cab, device.raw(), 70.0, 171.0, false)?;
            let placed = tx
                .project()
                .all::<novo_core::CabinetPlacement>()
                .next()
                .map(|p| p.id)
                .unwrap();
            tx.update::<novo_core::CabinetPlacement>(placed, |p| {
                p.x = 70.0;
                p.y = 171.0;
                p.rail = Some(rail);
                p.rail_offset = Some(50.0);
            })?;
            Ok(())
        })
        .unwrap();
        project = doc.project().clone();
        let big = part("big", 54.0, 80.0).key();
        let command = assign_device_command(&project, &catalog, device, &big).unwrap();
        doc.execute(command).unwrap();
        let p = doc
            .project()
            .all::<novo_core::CabinetPlacement>()
            .next()
            .unwrap();
        // The middle on the rail's line, and pulled back inside its end.
        assert_eq!((p.x, p.y, p.rail_offset), (66.0, 160.0, Some(46.0)));
        doc.undo().unwrap();
        let p = doc
            .project()
            .all::<novo_core::CabinetPlacement>()
            .next()
            .unwrap();
        assert_eq!((p.x, p.y), (70.0, 171.0), "one undo step");
    }

    #[test]
    fn a_device_gets_parts_for_its_letter_code_with_a_quality_score() {
        let (project, device) = project_with_contactor();
        let catalog = Catalog::starter();
        let rows = device_candidates(&catalog, &project, device, "");
        assert!(!rows.is_empty(), "the starter catalog has contactors");
        let fits = |c: &Candidate| catalog.get(&c.key).is_some_and(|p| p.fits("K"));
        assert!(rows.iter().all(fits));
        assert!(rows.iter().all(|c| c.percent <= 100 && !c.title.is_empty()));
        assert!(
            rows.iter().all(|c| c.fit.is_some()),
            "every row has a match"
        );
    }

    #[test]
    fn a_click_right_of_the_name_picks_the_part() {
        let candidates = vec![Candidate::of(&CatalogPart::new("Acme", "X-1"))];
        let mut picker = PartPicker::default();
        let ctx = egui::Context::default();
        let mut chosen = None;
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 300.0),
                )),
                events,
                ..Default::default()
            };
            let out = ctx.run_ui(input, |ui| {
                chosen = chosen
                    .take()
                    .or_else(|| picker_ui(ui, &mut picker, &candidates, ""));
            });
            let mut textures = out.textures_delta;
            textures.clear();
        };
        // Far right of the row, well past the words.
        let at = egui::pos2(360.0, 36.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(vec![]);
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(vec![button(true)]);
        frame(vec![button(false)]);
        assert_eq!(chosen, Some(candidates[0].key.clone()));
    }

    #[test]
    fn the_data_tag_says_what_it_means_and_what_is_missing() {
        let part = CatalogPart::new("Acme", "X-1");
        let c = Candidate::of(&part);
        assert_eq!(c.grade, Grade::Poor);
        assert!(!c.gaps.is_empty(), "a bare part lacks data");
        let tip = data_tooltip(&c);
        assert!(
            tip.contains("catalog entry") && tip.contains("Missing:"),
            "{tip}"
        );
        assert_ne!(c.grade, Grade::Good);
    }

    #[test]
    fn one_check_alone_is_never_a_green_match() {
        let fit = |percent, checks| Fit {
            percent,
            checks,
            reasons: Vec::new(),
        };
        assert_eq!(match_color(&fit(100, 2)), novo_theme::tokens::SUCCESS);
        assert_eq!(match_color(&fit(100, 1)), novo_theme::tokens::WARNING);
        assert_eq!(match_color(&fit(60, 3)), novo_theme::tokens::WARNING);
        assert_eq!(match_color(&fit(20, 3)), novo_theme::tokens::ERROR);
    }

    #[test]
    fn a_large_catalog_is_searched_once_per_query_not_every_frame() {
        let mut catalog = Catalog::new();
        for i in 0..50_000 {
            let mut part = CatalogPart::new("Acme", format!("K-{i:05}"));
            part.description = format!("Contactor {i}");
            part.letter_codes = vec!["K".into()];
            catalog.upsert(part);
        }
        let (project, device) = project_with_contactor();
        let mut picker = PartPicker {
            open: true,
            ..PartPicker::default()
        };
        let searches = std::cell::Cell::new(0);
        let frame = |picker: &mut PartPicker| {
            picker.rows("device", |query| {
                searches.set(searches.get() + 1);
                device_candidates(&catalog, &project, device, query)
            })
        };
        let first = frame(&mut picker);
        assert_eq!(first.len(), LIMIT, "the list stays short on a big catalog");
        for _ in 0..100 {
            assert_eq!(frame(&mut picker), first);
        }
        assert_eq!(searches.get(), 1, "100 more frames reuse the rows");
        picker.query = "Contactor 49999".into();
        let narrowed = frame(&mut picker);
        assert_eq!(searches.get(), 2, "a new query searches again");
        assert!(narrowed.iter().any(|c| c.title.contains("K-49999")));
        picker.toggle();
        picker.toggle();
        frame(&mut picker);
        assert_eq!(searches.get(), 3, "reopening searches afresh");
    }

    #[test]
    fn parts_imported_after_the_first_look_are_found_without_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("parts.json");
        let mut picker = PickerCatalog::default();
        // First look: no user catalog yet, only the starter parts.
        assert!(picker.ensure_at(Some(&file)).is_none());
        let starter = picker.get().unwrap().parts().len();
        assert!(
            picker
                .get()
                .unwrap()
                .find("Example Maker", "EX-100")
                .is_none()
        );
        // An import adds a part to the user's catalog file.
        let mut user = Catalog::new();
        user.upsert(CatalogPart {
            manufacturer: "Example Maker".into(),
            order_number: "EX-100".into(),
            ..Default::default()
        });
        user.save(&file).unwrap();
        assert!(picker.ensure_at(Some(&file)).is_none());
        assert_eq!(picker.get().unwrap().parts().len(), starter + 1);
        assert!(
            picker
                .get()
                .unwrap()
                .find("Example Maker", "EX-100")
                .is_some()
        );
        // Nothing changed: the catalog is not read again (the same value stays).
        let revision = picker.get().unwrap().revision();
        assert!(picker.ensure_at(Some(&file)).is_none());
        assert_eq!(picker.get().unwrap().revision(), revision);
        // A damaged file falls back to the starter parts, says so once, and a repair is picked up.
        std::fs::write(&file, "{ not json").unwrap();
        assert!(picker.ensure_at(Some(&file)).is_some());
        assert_eq!(picker.get().unwrap().parts().len(), starter);
        assert!(picker.ensure_at(Some(&file)).is_none());
        user.save(&file).unwrap();
        assert!(picker.ensure_at(Some(&file)).is_none());
        assert_eq!(picker.get().unwrap().parts().len(), starter + 1);
    }

    #[test]
    fn a_write_that_keeps_size_and_time_is_still_picked_up() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("parts.json");
        let part = |order: &str| CatalogPart {
            manufacturer: "Example Maker".into(),
            order_number: order.into(),
            ..Default::default()
        };
        let mut first = Catalog::new();
        first.upsert(part("AAAA-1"));
        first.save(&file).unwrap();
        let time = std::fs::metadata(&file).unwrap().modified().unwrap();
        let mut picker = PickerCatalog::default();
        assert!(picker.ensure_at(Some(&file)).is_none());
        assert!(
            picker
                .get()
                .unwrap()
                .find("Example Maker", "AAAA-1")
                .is_some()
        );
        // The next import writes a file of the same size and the clock has not moved on.
        let mut second = Catalog::new();
        second.upsert(part("BBBB-1"));
        second.save(&file).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(time)
            .unwrap();
        assert_eq!(
            std::fs::metadata(&file).unwrap().len(),
            first.to_json().len() as u64
        );
        assert!(picker.ensure_at(Some(&file)).is_none());
        assert!(
            picker
                .get()
                .unwrap()
                .find("Example Maker", "BBBB-1")
                .is_some()
        );
    }

    #[test]
    fn assigning_a_part_is_one_undo_step() {
        let (project, device) = project_with_contactor();
        let catalog = Catalog::starter();
        let key = device_candidates(&catalog, &project, device, "")[0]
            .key
            .clone();
        let mut doc = Document::new(project);
        let depth = doc.undo_depth();
        let command = assign_device_command(doc.project(), &catalog, device, &key).unwrap();
        doc.execute(command).unwrap();
        assert_eq!(doc.undo_depth(), depth + 1);
        let part = doc.project().device(device).unwrap().parts[0];
        assert_eq!(
            doc.project().part(part).unwrap().order_number,
            catalog.get(&key).unwrap().order_number
        );
        // The same part again changes nothing.
        assert!(assign_device_command(doc.project(), &catalog, device, &key).is_none());
        doc.undo().unwrap();
        assert!(doc.project().device(device).unwrap().parts.is_empty());
    }

    #[test]
    fn selected_devices_come_once_from_devices_and_symbols_alike() {
        let (project, device) = project_with_contactor();
        let both = [AnyId::Device(device), AnyId::Device(device)];
        assert_eq!(selected_devices(&project, &both), vec![device]);
        assert!(selected_devices(&project, &[]).is_empty());
    }

    #[test]
    fn cable_candidates_are_the_parts_with_cores() {
        let mut catalog = Catalog::starter();
        let mut cable = CatalogPart::new("Lapp", "1119304");
        cable.description = "OLFLEX CLASSIC 110 4G1.5".into();
        cable.data.insert(
            novo_parts::keys::CORES.into(),
            novo_core::Value::Text("BN,BK,GY,GNYE".into()),
        );
        catalog.upsert(cable);
        let rows = cable_candidates(&catalog, "");
        assert!(rows.iter().any(|c| c.title == "Lapp 1119304"));
        assert!(
            rows.iter()
                .all(|c| !catalog.get(&c.key).unwrap().cores().is_empty())
        );
        let mut found: Vec<String> = cable_candidates(&catalog, "olflex 4g1.5")
            .into_iter()
            .map(|c| c.title)
            .collect();
        found.sort();
        assert_eq!(found, ["Lapp 00100654", "Lapp 1119304"]);
        let narrowed = cable_candidates(&catalog, "zzz-no-such-cable");
        assert!(narrowed.is_empty());
    }
}
