//! "Size the enclosure": a side panel in the Cabinet view that recommends a
//! plate and enclosure from the panel's devices, and the "Enclosures..."
//! window where the person keeps the list of sizes to choose from. The list
//! is the person's own: typed in or imported from CSV, never bundled from
//! makers, saved as `enclosures.csv` in the KoperCAD folder under
//! `%APPDATA%` (no admin rights). The numbers are planning values.

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_core::MountingPlate;
use novo_layout::sizing::{
    EnclosureCatalog, EnclosureKind, EnclosureSize, Installation, Material, Note, Recommendation,
    SizingDevice, SizingRequest, Thermal, recommend,
};

/// File name inside the KoperCAD folder under `%APPDATA%`.
pub const CATALOG_FILE: &str = "enclosures.csv";

/// `%APPDATA%\KoperCAD\enclosures.csv` (the platform's data folder elsewhere).
pub fn catalog_path() -> Option<PathBuf> {
    Some(
        novo_storage::profile::data_dir()?
            .join(crate::DATA_DIR_NAME)
            .join(CATALOG_FILE),
    )
}

/// The list in the file, and one line per row that could not be read. A
/// missing or unreadable file is an empty list.
pub fn load_catalog(path: &Path) -> (EnclosureCatalog, Vec<String>) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return (EnclosureCatalog::new(), Vec::new());
    };
    let (catalog, errors) = EnclosureCatalog::from_csv(&text);
    (catalog, errors.iter().map(ToString::to_string).collect())
}

/// Writes the list to `path`, creating the folder.
pub fn save_catalog(catalog: &EnclosureCatalog, path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, catalog.to_csv())
}

/// Round-up step of a plate size, mm: sizes a person would order.
const PLATE_STEP_MM: f64 = 50.0;

/// A plate whose usable area (inside its margin) holds `required` mm2, with
/// the proportions and margin of `like`. Never smaller than `like` in either
/// direction, sides rounded up to 50 mm. `None` when a side would pass the
/// largest plate offered (a part of an absurd size).
pub fn plate_for_area(required: f64, like: MountingPlate) -> Option<MountingPlate> {
    let aspect = if like.width > 0.0 && like.height > 0.0 {
        like.width / like.height
    } else {
        0.75
    };
    let inner_w = (required.max(0.0) * aspect).sqrt();
    let inner_h = if inner_w > 0.0 {
        required / inner_w
    } else {
        0.0
    };
    let round = |side: f64| (side / PLATE_STEP_MM).ceil() * PLATE_STEP_MM;
    let plate = MountingPlate {
        width: round(inner_w + 2.0 * like.margin).max(like.width),
        height: round(inner_h + 2.0 * like.margin).max(like.height),
        margin: like.margin,
    };
    (plate.width.max(plate.height) <= super::cabinet::rules::MAX_PLATE_SIDE_MM).then_some(plate)
}

/// How the enclosure stands; the choices of the panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Standing {
    Floor,
    Wall,
    WallInRow,
}

impl Standing {
    const ALL: [Standing; 3] = [Standing::Floor, Standing::Wall, Standing::WallInRow];

    fn label(self) -> &'static str {
        match self {
            Standing::Floor => "Floor standing, free",
            Standing::Wall => "Wall mounted",
            Standing::WallInRow => "Wall mounted, in a row",
        }
    }

    fn installation(self) -> Installation {
        match self {
            Standing::Floor => Installation::FreeStanding,
            Standing::Wall => Installation::Wall,
            Standing::WallInRow => Installation::WallInRow,
        }
    }
}

/// What the panel and the editor remember.
pub(super) struct SizingState {
    pub(super) catalog: EnclosureCatalog,
    /// Where the list is saved; `None` when the platform has no data folder.
    path: Option<PathBuf>,
    loaded: bool,
    /// Percent of the plate kept free, percent taken by ducts.
    free_space: f64,
    duct: f64,
    standing: Standing,
    ambient: f64,
    inside: f64,
    /// The "Size the enclosure" window is open.
    pub(super) panel_open: bool,
    pub(super) editor_open: bool,
    /// A plate the person asked for with Apply; the Cabinet takes it.
    pub(super) apply: Option<MountingPlate>,
    /// The enclosure the person chose with "Use this enclosure".
    pub(super) use_enclosure: Option<EnclosureSize>,
    /// A power loss typed for a device: device id and the text.
    pub(super) set_loss: Option<(u64, String)>,
    /// Text buffers of the loss rows, by device id.
    loss_text: std::collections::BTreeMap<u64, String>,
    /// Devices of the panel that take no room on the plate, set each frame.
    pub(super) left_out: novo_layout::sizing_model::LeftOut,
    /// The list has edits not yet written to its file.
    dirty: bool,
    /// One line for the editor: what the last import or save did.
    notice: Option<String>,
}

impl SizingState {
    pub(super) fn new() -> Self {
        let defaults = SizingRequest::default();
        Self {
            catalog: EnclosureCatalog::new(),
            path: catalog_path(),
            loaded: false,
            free_space: defaults.free_space * 100.0,
            duct: defaults.duct_allowance * 100.0,
            standing: Standing::Floor,
            ambient: defaults.ambient_max,
            inside: defaults.inside_max,
            panel_open: false,
            editor_open: false,
            apply: None,
            use_enclosure: None,
            set_loss: None,
            loss_text: Default::default(),
            left_out: Default::default(),
            dirty: false,
            notice: None,
        }
    }

    /// Reads the list file once, when the panel is first shown.
    pub(super) fn ensure_loaded(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Some(path) = &self.path {
            let (catalog, errors) = load_catalog(path);
            self.catalog = catalog;
            if !errors.is_empty() {
                self.notice = Some(format!(
                    "{} in {CATALOG_FILE} could not be read: {}",
                    count(errors.len(), "row"),
                    errors.join("; ")
                ));
            }
        }
    }

    /// Adds the starter sizes (generic steel, polyester and
    /// stainless boxes, no maker data) to the list and saves it.
    pub(super) fn add_starter(&mut self) {
        let added = self.catalog.add_starter();
        self.save();
        self.notice = Some(format!("Added {}.", count(added, "starter size")));
    }

    fn save(&mut self) {
        if let Some(path) = &self.path
            && let Err(e) = save_catalog(&self.catalog, path)
        {
            self.notice = Some(format!("Could not save the list: {e}"));
        }
    }

    pub(super) fn request(&self) -> SizingRequest {
        SizingRequest {
            free_space: (self.free_space / 100.0).clamp(0.0, 0.9),
            duct_allowance: (self.duct / 100.0).clamp(0.0, 0.9),
            installation: self.standing.installation(),
            ambient_max: self.ambient,
            inside_max: self.inside,
            ..SizingRequest::default()
        }
    }

    /// The plate these devices need, in the proportions of `current`; `None`
    /// when `current` already holds them (or there are no devices).
    pub(super) fn needed_plate(
        &self,
        devices: &[SizingDevice],
        current: MountingPlate,
    ) -> Option<MountingPlate> {
        if devices.is_empty() {
            return None;
        }
        let rec = recommend(devices, &self.catalog, &self.request());
        let needed = plate_for_area(rec.required_plate_area, current)?;
        (needed.width > current.width || needed.height > current.height).then_some(needed)
    }

    /// Merges a CSV file into the list: rows with a name already in the
    /// list replace it. Returns the notice to show.
    pub(super) fn import(&mut self, text: &str) -> String {
        let (incoming, errors) = EnclosureCatalog::from_csv(text);
        let added = incoming.items.len();
        for item in incoming.items {
            self.catalog.upsert(item);
        }
        self.save();
        let mut notice = format!("Imported {}.", count(added, "enclosure"));
        if !errors.is_empty() {
            notice.push_str(&format!(
                " {} skipped: {}",
                count(errors.len(), "row"),
                errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
        notice
    }
}

fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// The sentence for one note of a recommendation.
pub(super) fn note_text(note: &Note) -> String {
    match note {
        Note::NoCatalog => {
            "Your enclosure list is empty. Add sizes under Enclosures... to get a recommendation."
                .to_owned()
        }
        Note::GuessedSizes(n) => format!(
            "{} no size in their part, so a default footprint is used.",
            if *n == 1 {
                "1 device has".to_owned()
            } else {
                format!("{n} devices have")
            }
        ),
        Note::NoLossData => {
            "No device lists a power loss, so the heat result is zero by omission.".to_owned()
        }
        Note::NothingFits => "No enclosure in your list holds these devices.".to_owned(),
        Note::LargerCoolsNaturally(name) => {
            format!("{name} is the smallest one that also cools without help.")
        }
        Note::NoneCoolsNaturally => {
            "No enclosure in your list cools naturally at this loss.".to_owned()
        }
        Note::DeviceTooBig(_) => {
            "A device is larger than the plate of every enclosure in your list.".to_owned()
        }
        Note::TooDeep(_) => {
            "A device is deeper than every enclosure in your list allows.".to_owned()
        }
    }
}

/// "Loss: 0 W" read like a result; with no figure at all it says so.
fn loss_line(loss: f64) -> String {
    if loss > 0.0 {
        format!("Loss: {loss:.0} W")
    } else {
        "Loss: not known yet (no device lists a power loss)".to_owned()
    }
}

/// The Ask for "Use this enclosure": plate, inside size and wall. The list
/// holds outside sizes, so the inside is the outside less the default wall.
pub(super) fn use_enclosure_ask(e: &EnclosureSize) -> super::cabinet::Ask {
    use novo_layout::enclosure::{DEFAULT_DOOR_ANGLE_DEG, Door, Enclosure, Hinge};
    let wall = novo_thermal::bridge::DEFAULT_WALL_MM;
    let plate = MountingPlate {
        width: e.plate_width,
        height: e.plate_height,
        margin: e.margin,
    };
    let inside = Enclosure {
        width: (e.width - 2.0 * wall).max(1.0),
        height: (e.height - 2.0 * wall).max(1.0),
        depth: (e.depth - 2.0 * wall).max(1.0),
        plate_setback: novo_thermal::bridge::ASSUMED_SETBACK_MM,
        door: Some(Door {
            hinge: Hinge::Left,
            max_angle: DEFAULT_DOOR_ANGLE_DEG,
            inner_depth: 0.0,
        }),
        front_clearance: None,
        hinge_side_clearance: None,
    };
    super::cabinet::Ask::UseEnclosure(plate, inside, wall)
}

/// The lines of the result block, without styling: what is recommended and
/// what the heat balance says. A size over the inside limit is never the
/// recommendation: it is named only as a box that needs cooling.
pub(super) fn result_lines(rec: &Recommendation, req: &SizingRequest) -> Vec<String> {
    let mut lines = vec![format!(
        "Plate needed: {:.0} cm2 with gaps, ducts and free space",
        rec.required_plate_area / 100.0
    )];
    let (Some(smallest), Some(smallest_heat)) = (&rec.enclosure, &rec.thermal) else {
        lines.push(loss_line(rec.loss));
        return lines;
    };
    let describe = |e: &EnclosureSize| {
        format!(
            "{} ({} x {} x {} mm), plate {} x {} mm",
            e.name, e.width, e.height, e.depth, e.plate_width, e.plate_height
        )
    };
    let inside = |t: &Thermal| {
        format!(
            "Inside at the highest ambient: {:.0} C",
            t.inside_temperature
        )
    };
    match rec.passing() {
        Some((e, t)) => {
            lines.push(format!("Enclosure: {}", describe(e)));
            if let Some(fill) = rec.fill {
                // `fill` is that of the smallest box; a larger one is emptier.
                lines.push(format!(
                    "Plate fill: {:.0}%",
                    fill * smallest.plate_area() / e.plate_area() * 100.0
                ));
            }
            lines.push(loss_line(t.loss));
            lines.push(inside(t));
            lines.push("Natural cooling is enough.".to_owned());
            if e.name != smallest.name {
                lines.push(format!(
                    "{} also holds the devices, but reaches {:.0} C inside, over the {:.0} C limit, without cooling.",
                    smallest.name, smallest_heat.inside_temperature, req.inside_max
                ));
                lines.push(cooling_line(smallest_heat));
            }
        }
        None => {
            lines.push(format!(
                "No size in your list stays within {:.0} C inside at {:.0} C outside.",
                req.inside_max, req.ambient_max
            ));
            lines.push(format!(
                "Smallest that holds the devices: {}",
                describe(smallest)
            ));
            if let Some(fill) = rec.fill {
                lines.push(format!("Plate fill: {:.0}%", fill * 100.0));
            }
            lines.push(loss_line(smallest_heat.loss));
            lines.push(inside(smallest_heat));
            if smallest_heat.fan_airflow.is_none() {
                // No allowed difference (the inside limit is not above the
                // highest ambient): neither a fan nor a bigger box reaches it.
                lines.push(
                    "The inside limit is not above the highest ambient: no cooling can reach it with outside air. Use a cooling unit or raise the limit."
                        .to_owned(),
                );
            } else {
                lines.push(cooling_line(smallest_heat));
                lines.push(
                    "Or add a larger or a metal enclosure to your list: it gives off more heat."
                        .to_owned(),
                );
            }
        }
    }
    lines
}

fn cooling_line(t: &Thermal) -> String {
    let mut line = format!("Needs about {:.0} W of cooling", t.cooling_needed);
    if let Some(flow) = t.fan_airflow {
        line.push_str(&format!(", or a fan of about {flow:.0} m3/h"));
    }
    line.push('.');
    line
}

/// The Size enclosure tab of the Cabinet's right panel. Returns the lesson the
/// chip at the bottom asked for.
pub(super) fn show_tab(
    ui: &mut egui::Ui,
    state: &mut SizingState,
    devices: &[SizingDevice],
    plate: Option<MountingPlate>,
    fit: Option<MountingPlate>,
    chip: Option<&(String, String)>,
    missing_loss: &[(u64, String)],
) -> Option<String> {
    show_panel(ui, state, devices, plate, fit, missing_loss);
    // The lesson link comes last, so the result is the first thing the tab shows.
    ui.add_space(8.0);
    super::learn::ui::chip_button(ui, chip)
}

/// The content of the window. `devices` are the panel's devices from the project.
fn show_panel(
    ui: &mut egui::Ui,
    state: &mut SizingState,
    devices: &[SizingDevice],
    plate: Option<MountingPlate>,
    fit: Option<MountingPlate>,
    missing_loss: &[(u64, String)],
) {
    state.ensure_loaded();
    ui.weak("Planning values. The enclosure maker's own sizing wins.");
    ui.add_space(6.0);
    novo_theme::widgets::section_label(ui, "Inputs");
    egui::Grid::new("sizing_inputs")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label("Free space");
            let field = ui.add(
                novo_theme::kit::NumberField::new(&mut state.free_space)
                    .range(0.0..=80.0)
                    .unit("%"),
            );
            crate::app::cabinet::bar::note_rect_in(
                ui,
                "sizing.free_space",
                "Free space input",
                field.rect,
                false,
            );
            ui.end_row();
            ui.label("Ducts");
            let field = ui.add(
                novo_theme::kit::NumberField::new(&mut state.duct)
                    .range(0.0..=80.0)
                    .unit("%"),
            );
            crate::app::cabinet::bar::note_rect_in(
                ui,
                "sizing.ducts",
                "Ducts input",
                field.rect,
                false,
            );
            ui.end_row();
            ui.label("Ambient max");
            let field = ui.add(
                novo_theme::kit::NumberField::new(&mut state.ambient)
                    .range(-20.0..=70.0)
                    .unit("C"),
            );
            crate::app::cabinet::bar::note_rect_in(
                ui,
                "sizing.ambient_max",
                "Ambient max input",
                field.rect,
                false,
            );
            ui.end_row();
            ui.label("Inside max");
            let field = ui.add(
                novo_theme::kit::NumberField::new(&mut state.inside)
                    .range(-20.0..=90.0)
                    .unit("C"),
            );
            crate::app::cabinet::bar::note_rect_in(
                ui,
                "sizing.inside_max",
                "Inside max input",
                field.rect,
                false,
            );
            ui.end_row();
        });
    let standings: Vec<(Standing, &str)> = Standing::ALL.iter().map(|s| (*s, s.label())).collect();
    novo_theme::kit::dropdown_of(ui, "sizing_standing", &mut state.standing, &standings);
    ui.add_space(10.0);
    novo_theme::widgets::section_label(ui, "Result");

    let left = left_out_text(&state.left_out);
    if devices.is_empty() {
        ui.weak(match &left {
            Some(_) => "No device of this panel takes room on the plate.",
            None => "This panel has no devices yet.",
        });
        if let Some(text) = &left {
            ui.weak(text);
        }
    } else {
        let rec = recommend(devices, &state.catalog, &state.request());
        // The button comes before the text: a long result or a short window
        // never pushes it out of reach.
        // The recommended size passes the limit; when none does, the button
        // says that the box needs cooling.
        let pick = match rec.passing() {
            Some((e, _)) => Some((format!("Use {}", e.name), e)),
            None => rec
                .enclosure
                .as_ref()
                .map(|e| (format!("Use {} and add cooling", e.name), e)),
        };
        if let Some((label, e)) = pick {
            use_button(ui, state, plate, &label, e);
        }
        if let Some(plate) = plate {
            // What Place all really needs wins over the area sum.
            match fit.or_else(|| state.needed_plate(devices, plate)) {
                Some(needed) => {
                    let label = format!("Apply plate {} x {} mm", needed.width, needed.height);
                    if novo_theme::widgets::primary_button(ui, &label)
                        .on_hover_text("Sets the plate of this panel to that size (one undo step)")
                        .clicked()
                    {
                        state.apply = Some(needed);
                    }
                }
                None => {
                    ui.weak("The plate of this panel already holds them.");
                }
            }
            ui.add_space(4.0);
        }
        for line in result_lines(&rec, &state.request()) {
            ui.label(line);
        }
        // The smaller box stays a choice for someone who plans the cooling.
        if let (Some(smallest), Some((passing, _))) = (&rec.enclosure, rec.passing())
            && smallest.name != passing.name
        {
            let label = format!("Use {} with cooling", smallest.name);
            use_button(ui, state, plate, &label, smallest);
        }
        if let Some(text) = &left {
            ui.add_space(4.0);
            ui.weak(text);
        }
        if !rec.notes.is_empty() {
            ui.add_space(4.0);
            for note in rec.notes.iter().filter(|n| !said_above(n)) {
                ui.weak(note_text(note));
            }
        }
    }
    if !missing_loss.is_empty() {
        ui.add_space(8.0);
        novo_theme::widgets::section_label(ui, "Power loss missing");
        for (id, tag) in missing_loss.iter().take(MAX_LOSS_ROWS) {
            ui.horizontal(|ui| {
                ui.label(tag);
                let text = state.loss_text.entry(*id).or_default();
                let edit = ui.add(
                    egui::TextEdit::singleline(text)
                        .desired_width(60.0)
                        .hint_text("W"),
                );
                if edit.lost_focus() && !text.trim().is_empty() {
                    state.set_loss = Some((*id, text.trim().to_owned()));
                    text.clear();
                }
            });
        }
        if missing_loss.len() > MAX_LOSS_ROWS {
            ui.weak(format!("and {} more", missing_loss.len() - MAX_LOSS_ROWS));
        }
    }
    ui.add_space(8.0);
    let enclosures = novo_theme::widgets::ghost_button(ui, "Enclosures...");
    crate::app::cabinet::bar::note_rect_in(
        ui,
        "sizing.enclosures",
        "Enclosures button",
        enclosures.rect,
        enclosures.clicked(),
    );
    if enclosures.clicked() {
        state.editor_open = true;
    }
}

/// The notes about natural cooling, which the result lines already say.
pub(super) fn said_above(note: &Note) -> bool {
    matches!(
        note,
        Note::LargerCoolsNaturally(_) | Note::NoneCoolsNaturally
    )
}

/// "Use <size>": stores that enclosure for the panel's cabinet.
fn use_button(
    ui: &mut egui::Ui,
    state: &mut SizingState,
    plate: Option<MountingPlate>,
    label: &str,
    e: &EnclosureSize,
) {
    // Never shrink the plate under devices already placed.
    let fits = plate.is_none_or(|p| p.width <= e.plate_width && p.height <= e.plate_height);
    let button = ui.add_enabled(fits, egui::Button::new(label).frame_when_inactive(false));
    let button = if fits {
        button.on_hover_text(
                    "Stores this enclosure's plate, inside size and wall for this panel (one undo step). Heat needs them.",
                )
    } else {
        button.on_disabled_hover_text(
                    "The plate of this panel is bigger than this enclosure's plate. Pick a larger enclosure, or set the inside size under Inside and door.",
                )
    };
    if button.clicked() {
        state.use_enclosure = Some(e.clone());
    }
}

/// Most devices shown with a loss field in the window.
const MAX_LOSS_ROWS: usize = 8;

/// Most tags named in one list before "and N more": a long list would push
/// the dialog's buttons out of reach.
const MAX_TAGS_NAMED: usize = 6;

/// The tags, in the order given, with the rest counted past `MAX_TAGS_NAMED`.
fn tag_list(tags: &[String]) -> String {
    if tags.len() <= MAX_TAGS_NAMED {
        return tags.join(", ");
    }
    format!(
        "{} and {} more",
        tags[..MAX_TAGS_NAMED].join(", "),
        tags.len() - MAX_TAGS_NAMED
    )
}

/// The line that says which devices the sizing did not count, by tag.
fn left_out_text(left: &novo_layout::sizing_model::LeftOut) -> Option<String> {
    let mut parts = Vec::new();
    if !left.field.is_empty() {
        parts.push(format!("{} in the field", tag_list(&left.field)));
    }
    if !left.door.is_empty() {
        parts.push(format!("{} on the door", tag_list(&left.door)));
    }
    (!parts.is_empty()).then(|| {
        format!(
            "Not counted, they take no room on the plate: {}.",
            parts.join("; ")
        )
    })
}

/// The "Enclosures..." window: the person's list of sizes.
pub(super) fn show_editor(ctx: &egui::Context, state: &mut SizingState) {
    if !state.editor_open {
        return;
    }
    state.ensure_loaded();
    let mut open = true;
    let mut changed = false;
    let mut remove: Option<usize> = None;
    let mut import = false;
    let mut export = false;
    super::panel::dialog(ctx, "Enclosures", [620.0, 0.0])
        .open(super::panel::esc(ctx, &mut open))
        .show(ctx, |ui| {
            super::dialog_ui::explained(ui, "Enclosure sizes", "Your own list of enclosure sizes, in mm. Outside size sets the cooling surface; the plate is the mounting plate inside.");
            // The result of an import sits above the list, in view at any
            // window height.
            if let Some(notice) = &state.notice {
                ui.add_space(4.0);
                ui.weak(notice.as_str());
            }
            ui.add_space(4.0);
            // One card per enclosure, two short rows, so nothing runs off the
            // window at 1366 x 768 (a nine column table did).
            let list_height = (ui.available_height() - 90.0).clamp(120.0, 420.0);
            egui::ScrollArea::vertical().max_height(list_height).show(ui, |ui| {
                for (i, e) in state.catalog.items.iter_mut().enumerate() {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut e.name)
                                        .desired_width(150.0)
                                        .hint_text("Name"),
                                )
                                .changed();
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut e.ip)
                                        .desired_width(50.0)
                                        .hint_text("IP66"),
                                )
                                .on_hover_text("Ingress protection, for example IP55 or IP66")
                                .changed();
                            let materials = [
                                (Material::Steel, Material::Steel.name()),
                                (Material::Stainless, Material::Stainless.name()),
                                (Material::Aluminium, Material::Aluminium.name()),
                                (Material::Plastic, Material::Plastic.name()),
                            ];
                            changed |= novo_theme::kit::dropdown_of(
                                ui,
                                ("enclosure_material", i),
                                &mut e.material,
                                &materials,
                            );
                            if novo_theme::widgets::ghost_button(ui, "Remove").clicked() {
                                remove = Some(i);
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            let max = novo_layout::sizing::MAX_SIZE_MM;
                            for (label, value, hi) in [
                                ("W", &mut e.width, max),
                                ("H", &mut e.height, max),
                                ("D", &mut e.depth, max),
                                ("Plate W", &mut e.plate_width, max),
                                ("Plate H", &mut e.plate_height, max),
                                ("Margin", &mut e.margin, max),
                                ("Wall", &mut e.wall, 100.0),
                            ] {
                                ui.weak(label);
                                // A wall of 0 means the program's default thickness.
                                let default_wall = label == "Wall" && *value <= 0.0;
                                let drag = novo_theme::kit::NumberField::new(value)
                                    .range(field_floor_mm(label)..=hi)
                                    .step(1.0)
                                    .unit("mm")
                                    .width(72.0);
                                changed |= ui.add(drag).changed();
                                if default_wall {
                                    ui.weak("default");
                                }
                            }
                        });
                        if plate_exceeds_enclosure(e) {
                            ui.colored_label(
                                crate::theme::ui_palette().warning,
                                "The plate is larger than the enclosure",
                            );
                        }
                    });
                }
            });
            if state.catalog.items.is_empty() {
                ui.weak("No enclosures yet");
                if ui.button("Add starter sizes").on_hover_text(
                    "Common steel, polyester and stainless sizes (generic, no maker data)",
                ).clicked() {
                    state.add_starter();
                }
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if novo_theme::widgets::primary_button(ui, "Add").clicked() {
                    state.catalog.items.push(EnclosureSize {
                        name: format!("Enclosure {}", state.catalog.items.len() + 1),
                        width: 600.0,
                        height: 800.0,
                        depth: 300.0,
                        plate_width: 550.0,
                        plate_height: 750.0,
                        margin: 10.0,
                        material: Material::Steel,
                        wall: 0.0,
                        ip: "IP55".to_owned(),
                    });
                    changed = true;
                }
                ui.menu_button("Add type...", |ui| {
                    for kind in EnclosureKind::ALL {
                        if ui.button(kind.label()).clicked() {
                            let n = state.catalog.items.len() + 1;
                            state.catalog.items.push(kind.make(n));
                            changed = true;
                            ui.close();
                        }
                    }
                });
                import = ui.button("Import CSV...").clicked();
                export = ui.button("Export CSV...").clicked();
            });
        });
    if let Some(i) = remove {
        state.catalog.items.remove(i);
        changed = true;
    }
    if import
        && let Some(path) = crate::dialogs::FileDialog::new()
            .set_title("Import enclosure list")
            .add_filter("CSV", &["csv", "txt"])
            .pick_file()
    {
        state.notice = Some(match std::fs::read_to_string(&path) {
            Ok(text) => state.import(&text),
            Err(e) => format!("Could not read {}: {e}", path.display()),
        });
    }
    if export
        && let Some(path) = crate::dialogs::FileDialog::new()
            .set_title("Export enclosure list")
            .set_file_name(CATALOG_FILE)
            .add_filter("CSV", &["csv"])
            .save_file()
    {
        state.notice = Some(match save_catalog(&state.catalog, &path) {
            Ok(()) => format!("Saved {}.", path.display()),
            Err(e) => format!("Could not save: {e}"),
        });
    }
    // Written when typing stops (no field has focus) or the window closes,
    // not on every keystroke.
    state.dirty |= changed;
    if state.dirty && (!open || !ctx.egui_wants_keyboard_input()) {
        state.save();
        state.dirty = false;
    }
    state.editor_open = open;
}

/// The least a field of the Enclosures list takes, mm. A size is never 0 (the
/// file import refuses it too); margin and wall may be 0 (wall 0 means the
/// material's default).
///
/// The limit is the drag field's range, so it applies when a value is typed or
/// dragged: a 0 already stored in an older list stays as it is until the field
/// is touched, and then becomes 1 mm.
fn field_floor_mm(label: &str) -> f64 {
    if matches!(label, "Margin" | "Wall") {
        0.0
    } else {
        1.0
    }
}

/// True when the plate is wider or taller than the enclosure it sits in.
fn plate_exceeds_enclosure(e: &novo_layout::sizing::EnclosureSize) -> bool {
    e.plate_width > e.width || e.plate_height > e.height
}

#[cfg(test)]
mod tests {

    #[test]
    fn sizes_have_a_floor_of_1_mm_and_margin_and_wall_may_be_0() {
        for label in ["W", "H", "D", "Plate W", "Plate H"] {
            assert_eq!(field_floor_mm(label), 1.0, "{label}");
        }
        for label in ["Margin", "Wall"] {
            assert_eq!(field_floor_mm(label), 0.0, "{label}");
        }
    }

    #[test]
    fn the_plate_warning_fires_for_a_wider_or_taller_plate_only() {
        let mut e = novo_layout::sizing::EnclosureSize {
            name: "E".into(),
            width: 600.0,
            height: 800.0,
            depth: 300.0,
            plate_width: 550.0,
            plate_height: 750.0,
            margin: 10.0,
            material: Default::default(),
            wall: 0.0,
            ip: String::new(),
        };
        assert!(!plate_exceeds_enclosure(&e));
        e.plate_width = 600.0;
        e.plate_height = 800.0;
        assert!(!plate_exceeds_enclosure(&e), "equal fits");
        e.plate_width = 700.0;
        assert!(plate_exceeds_enclosure(&e), "wider");
        e.plate_width = 550.0;
        e.plate_height = 801.0;
        assert!(plate_exceeds_enclosure(&e), "taller");
    }

    #[test]
    fn the_not_counted_line_names_a_few_tags_and_counts_the_rest() {
        let tags = |n: usize| (1..=n).map(|i| format!("-M{i}")).collect::<Vec<_>>();
        let left = novo_layout::sizing_model::LeftOut {
            field: tags(9),
            door: tags(2),
        };
        let line = super::left_out_text(&left).unwrap();
        assert!(
            line.contains("-M1, -M2, -M3, -M4, -M5, -M6 and 3 more in the field"),
            "{line}"
        );
        assert!(line.contains("-M1, -M2 on the door"), "{line}");
        assert!(super::left_out_text(&Default::default()).is_none());
    }

    use super::*;
    use novo_layout::sizing::SizingDevice;

    fn device(loss: f64) -> SizingDevice {
        SizingDevice {
            width: 45.0,
            height: 90.0,
            depth: 0.0,
            power_loss: loss,
            load_factor: 1.0,
            clearance: None,
            guessed: false,
        }
    }

    #[test]
    fn the_list_round_trips_through_its_file() {
        let dir = std::env::temp_dir().join(format!("kopercad-enclosures-{}", std::process::id()));
        let path = dir.join(CATALOG_FILE);
        let mut state = SizingState::new();
        state.path = Some(path.clone());
        let notice = state.import("A;400;500;210;350;450;10;steel\nB;x\n");
        assert!(notice.starts_with("Imported 1 enclosure."), "{notice}");
        assert!(notice.contains("1 row skipped"), "{notice}");
        let notice = state.import("Big;20000;500;210;350;450;10;steel\n");
        assert!(notice.contains("over 5000 mm"), "{notice}");
        assert!(state.catalog.items.iter().all(|i| i.name != "Big"));
        let (back, errors) = load_catalog(&path);
        assert!(errors.is_empty());
        assert_eq!(back, state.catalog);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_missing_file_is_an_empty_list() {
        let (catalog, errors) = load_catalog(Path::new("/nonexistent/enclosures.csv"));
        assert!(catalog.items.is_empty() && errors.is_empty());
    }

    #[test]
    fn result_lines_say_whether_cooling_is_needed() {
        let mut state = SizingState::new();
        state.path = None;
        state.import("Small;400;500;210;350;450;10;steel\n");
        let cool = recommend(&[device(1.0)], &state.catalog, &state.request());
        assert!(
            result_lines(&cool, &state.request())
                .iter()
                .any(|l| l == "Natural cooling is enough.")
        );
        let hot = recommend(&[device(400.0)], &state.catalog, &state.request());
        let lines = result_lines(&hot, &state.request()).join("\n");
        assert!(lines.contains("Needs about"), "{lines}");
        assert!(lines.contains("m3/h"), "{lines}");
    }

    #[test]
    fn a_size_over_the_inside_limit_is_never_the_recommendation() {
        let mut state = SizingState::new();
        state.path = None;
        state.catalog.add_starter();
        let request = state.request();
        for loss in [1.0, 50.0, 180.0, 400.0, 3000.0, 100_000.0] {
            let rec = recommend(&[device(loss)], &state.catalog, &request);
            let lines = result_lines(&rec, &request).join("\n");
            let recommended = lines.lines().find(|l| l.starts_with("Enclosure: "));
            match rec.passing() {
                Some((e, t)) => {
                    assert!(t.inside_temperature <= request.inside_max, "{lines}");
                    let line = recommended.expect("a recommendation");
                    assert!(line.contains(&e.name), "{lines}");
                }
                None => {
                    assert!(recommended.is_none(), "{lines}");
                    assert!(
                        lines.contains("No size in your list stays within"),
                        "{lines}"
                    );
                    assert!(lines.contains("a fan of about"), "{lines}");
                    assert!(lines.contains("metal enclosure"), "{lines}");
                }
            }
        }
    }

    #[test]
    fn an_inside_limit_below_the_ambient_says_no_cooling_can_reach_it() {
        let mut state = SizingState::new();
        state.path = None;
        state.import("Small;400;500;210;350;450;10;steel\n");
        state.ambient = 50.0;
        state.inside = 40.0;
        let rec = recommend(&[device(400.0)], &state.catalog, &state.request());
        let lines = result_lines(&rec, &state.request()).join("\n");
        assert!(lines.contains("no cooling can reach it"), "{lines}");
        assert!(!lines.contains("Needs about"), "{lines}");
    }

    #[test]
    fn a_plate_for_an_area_keeps_proportions_margin_and_never_shrinks() {
        let like = MountingPlate {
            width: 600.0,
            height: 800.0,
            margin: 10.0,
        };
        // 558 600 mm2 usable at 3:4 is 647 x 863 mm, plus the margins, up to 50 mm.
        let plate = plate_for_area(558_600.0, like).unwrap();
        assert_eq!(
            (plate.width, plate.height, plate.margin),
            (700.0, 900.0, 10.0)
        );
        // A small need leaves the plate as it is.
        assert_eq!(plate_for_area(1_000.0, like), Some(like));
        assert_eq!(plate_for_area(1.0e9, like), None);
    }

    #[test]
    fn a_plate_is_offered_only_when_the_devices_do_not_fit() {
        let state = SizingState::new();
        let like = MountingPlate {
            width: 600.0,
            height: 800.0,
            margin: 10.0,
        };
        let many: Vec<SizingDevice> = (0..65).map(|_| device(0.0)).collect();
        let offer = state
            .needed_plate(&many, like)
            .expect("65 devices need more");
        assert!(offer.width > like.width && offer.height > like.height);
        assert!(state.needed_plate(&many[..3], like).is_none());
        assert!(state.needed_plate(&[], like).is_none());
    }

    #[test]
    fn an_empty_list_explains_itself() {
        let state = SizingState::new();
        let rec = recommend(&[device(1.0)], &state.catalog, &state.request());
        let notes: Vec<String> = rec.notes.iter().map(note_text).collect();
        assert!(notes.iter().any(|n| n.contains("list is empty")));
    }
}
