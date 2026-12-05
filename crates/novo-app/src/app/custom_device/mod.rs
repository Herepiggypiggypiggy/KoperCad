//! The custom device creator (`device.create`, Ctrl+K "custom device", Draw
//! menu, or the button an empty symbol search shows): a device the library
//! lacks (EV charger, PV array, busbar, a one-off machine) made from a form.
//!
//! The person names the device, says what kind of thing it is, lists its
//! connection points and types the electrical data (power loss, voltage,
//! current, size). The engine is `novo_parts::custom_device`: it draws a real
//! library symbol and the data lands on every placed device, where the heat
//! estimate, the cabinet layout and the calculations read it.
//!
//! A device is saved in the project (a property of the project info, so the
//! project file is complete on another computer) and/or in the person's own
//! library folder (`custom/<name>.toml` and `.kcdevice` under the symbol
//! folder, usable in every project). Placing a library device copies it into
//! the project first, so the drawing never depends on the folder.

use std::path::PathBuf;

use eframe::egui;
use novo_core::Value;
use novo_parts::custom_device::{
    self as cd, DeviceSpec, Kind, PinKind, PinSpec, Shape, Side, Supply,
};

use super::{Level, NovoApp};
use crate::theme::ui_palette;

/// The text of the number fields; kept as typed so "4,5" and a half typed
/// "0." survive until they are a number.
#[derive(Default, Clone)]
struct Fields {
    loss: String,
    voltage: String,
    current: String,
    power: String,
    width: String,
    height: String,
    depth: String,
}

impl Fields {
    fn of(spec: &DeviceSpec) -> Fields {
        let f = |v: Option<f64>| v.map(|v| format!("{v}")).unwrap_or_default();
        Fields {
            loss: f(spec.data.power_loss_w),
            voltage: f(spec.data.rated_voltage_v),
            current: f(spec.data.rated_current_a),
            power: f(spec.data.rated_power_kw),
            width: f(spec.data.width_mm),
            height: f(spec.data.height_mm),
            depth: f(spec.data.depth_mm),
        }
    }

    /// Writes the typed numbers into `spec`; a text that is not a number is
    /// named in the returned problems.
    fn apply(&self, spec: &mut DeviceSpec, problems: &mut Vec<cd::Problem>) {
        let mut number = |text: &str, name: &str| -> Option<f64> {
            let t = text.trim().replace(',', ".");
            if t.is_empty() {
                return None;
            }
            match t.parse::<f64>() {
                Ok(v) if v.is_finite() => Some(v),
                _ => {
                    problems.push(cd::Problem {
                        error: true,
                        text: format!("{name} must be a number"),
                    });
                    None
                }
            }
        };
        spec.data.power_loss_w = number(&self.loss, "Power loss");
        spec.data.rated_voltage_v = number(&self.voltage, "Rated voltage");
        spec.data.rated_current_a = number(&self.current, "Rated current");
        spec.data.rated_power_kw = number(&self.power, "Rated power");
        spec.data.width_mm = number(&self.width, "Width");
        spec.data.height_mm = number(&self.height, "Height");
        spec.data.depth_mm = number(&self.depth, "Depth");
    }
}

/// One device already made: where it is stored.
#[derive(Clone)]
struct Mine {
    slug: String,
    spec: DeviceSpec,
    in_project: bool,
    in_library: bool,
}

/// State of the creator window.
pub(crate) struct CustomDeviceUi {
    pub(super) open: bool,
    spec: DeviceSpec,
    /// The device being edited; `None` for a new one. Its id stays the same
    /// when it is renamed, because projects refer to the id.
    slug: Option<String>,
    fields: Fields,
    /// "L1 L2 L3 N PE": several pins at once.
    quick: String,
    quick_side: Side,
    to_project: bool,
    to_library: bool,
    /// Also add the device to the parts catalog under this maker and order number.
    to_catalog: bool,
    maker: String,
    order: String,
    /// Where the catalog part is written; the user's catalog file when `None`.
    catalog_path: Option<std::path::PathBuf>,
    status: String,
    mine: Vec<Mine>,
    /// A device waiting for its second click on Remove.
    confirm_remove: Option<String>,
    /// Whether the person's library folder was looked at yet.
    library_known: bool,
}

impl Default for CustomDeviceUi {
    fn default() -> Self {
        CustomDeviceUi {
            open: false,
            spec: DeviceSpec::starter("", Kind::Device),
            slug: None,
            fields: Fields::default(),
            quick: String::new(),
            quick_side: Side::Top,
            to_project: true,
            to_library: true,
            to_catalog: false,
            maker: "Own design".into(),
            order: String::new(),
            catalog_path: None,
            status: String::new(),
            mine: Vec::new(),
            confirm_remove: None,
            library_known: false,
        }
    }
}

impl CustomDeviceUi {
    fn start(&mut self, name: &str) {
        let open = self.open;
        let (to_project, to_library) = (self.to_project, self.to_library);
        *self = CustomDeviceUi {
            open,
            to_project,
            to_library,
            library_known: self.library_known,
            ..CustomDeviceUi::default()
        };
        self.spec = DeviceSpec::starter(name.trim(), Kind::Device);
        self.fields = Fields::of(&self.spec);
    }

    fn load(&mut self, m: &Mine) {
        self.spec = m.spec.clone();
        self.fields = Fields::of(&m.spec);
        self.slug = Some(m.slug.clone());
        self.to_project = m.in_project;
        self.to_library = m.in_library;
        self.status.clear();
        self.confirm_remove = None;
    }

    /// The kind changed: untouched starter pins follow the new kind.
    fn set_kind(&mut self, kind: Kind) {
        let old = self.spec.kind;
        if old == kind {
            return;
        }
        let untouched = self.spec.pins == DeviceSpec::starter("", old).pins;
        self.spec.kind = kind;
        if untouched {
            let starter = DeviceSpec::starter("", kind);
            self.spec.pins = starter.pins;
            self.spec.shape = starter.shape;
            self.spec.supply_out = starter.supply_out;
        } else if kind == Kind::Busbar {
            self.set_shape(Shape::Bar);
        }
    }

    fn set_shape(&mut self, shape: Shape) {
        self.spec.shape = shape;
        if shape == Shape::Bar {
            let mut moved = false;
            for p in &mut self.spec.pins {
                let side = match p.side {
                    Side::Left => Side::Top,
                    Side::Right => Side::Bottom,
                    s => s,
                };
                moved |= side != p.side;
                p.side = side;
            }
            if moved {
                self.status =
                    "A bar has no left or right side: those pins moved to top and bottom".into();
            }
        }
    }

    /// Adds the pins of the quick field: names separated by spaces or
    /// commas. `PE` is earth and `N` neutral without asking.
    fn add_quick(&mut self) {
        let side = if self.spec.shape == Shape::Bar
            && matches!(self.quick_side, Side::Left | Side::Right)
        {
            Side::Top
        } else {
            self.quick_side
        };
        let mut dropped = 0;
        for name in self.quick.split([' ', ',', ';']).filter(|n| !n.is_empty()) {
            let kind = match name.to_uppercase().as_str() {
                "PE" | "PEN" => PinKind::Earth,
                "N" => PinKind::Neutral,
                _ => PinKind::PowerIn,
            };
            if self.spec.pins.len() < cd::MAX_PINS {
                self.spec.pins.push(PinSpec::new(name, side, kind));
            } else {
                dropped += 1;
            }
        }
        if dropped > 0 {
            self.status = format!(
                "At most {} connection points: {dropped} not added",
                cd::MAX_PINS
            );
        }
        self.quick.clear();
    }
}

/// The default folder of the person's own symbols, used until they choose
/// one in Preferences.
fn default_library_folder() -> Option<PathBuf> {
    novo_storage::profile::data_dir().map(|d| d.join("KoperCAD").join("symbols"))
}

impl NovoApp {
    /// The folder the person's own devices are stored in.
    pub(super) fn user_symbol_folder(&self) -> Option<PathBuf> {
        self.settings
            .symbol_folder
            .clone()
            .or_else(default_library_folder)
    }

    /// The custom devices stored in the open project, by slug.
    pub(super) fn project_custom_specs(&self) -> Vec<(String, DeviceSpec)> {
        self.backend
            .document()
            .map(|d| cd::project_specs(&d.project().info().properties).0)
            .unwrap_or_default()
    }

    /// How many devices on the drawing are of the custom device `slug`.
    fn custom_uses(&self, slug: &str) -> usize {
        let id = cd::symbol_id(slug);
        self.backend.document().map_or(0, |d| {
            d.project().symbols().filter(|s| s.symbol.0 == id).count()
        })
    }

    fn refresh_custom_list(&mut self) {
        let project = self.project_custom_specs();
        let library = self
            .user_symbol_folder()
            .map(|f| cd::load_folder(&f).0)
            .unwrap_or_default();
        let mut mine: Vec<Mine> = Vec::new();
        for (slug, spec) in project {
            mine.push(Mine {
                slug,
                spec,
                in_project: true,
                in_library: false,
            });
        }
        for (slug, spec) in library {
            match mine.iter_mut().find(|m| m.slug == slug) {
                Some(m) => m.in_library = true,
                None => mine.push(Mine {
                    slug,
                    spec,
                    in_project: false,
                    in_library: true,
                }),
            }
        }
        mine.sort_by_key(|m| m.spec.name.to_lowercase());
        self.wb.custom_device.mine = mine;
    }

    /// `device.create`: opens the creator. The argument is the name typed in
    /// a search that found nothing; it starts a new device.
    pub(super) fn open_custom_device(&mut self, argument: Option<&str>) {
        let has_project = self.backend.document().is_some();
        let named = argument.map(str::trim).filter(|a| !a.is_empty());
        let ui = &mut self.wb.custom_device;
        if !ui.open || named.is_some() {
            ui.start(named.unwrap_or(""));
        }
        ui.open = true;
        ui.to_project = ui.to_project && has_project;
        self.refresh_custom_list();
    }

    /// The project holds the spec of a library device before it is placed, so
    /// the drawing does not depend on the folder.
    pub(super) fn ensure_custom_in_project(&mut self, symbol: &str) {
        let Some(slug) = symbol.strip_prefix("custom/") else {
            return;
        };
        if self.project_custom_specs().iter().any(|(s, _)| s == slug) {
            return;
        }
        let Some(folder) = self.user_symbol_folder() else {
            return;
        };
        let Some((_, spec)) = cd::load_folder(&folder)
            .0
            .into_iter()
            .find(|(s, _)| s == slug)
        else {
            return;
        };
        if let Err(e) = self.store_in_project(slug, &spec, "Add custom device to project") {
            self.message(Level::Warning, format!("Custom device not added: {e}"));
        }
    }

    fn store_in_project(
        &mut self,
        slug: &str,
        spec: &DeviceSpec,
        label: &str,
    ) -> Result<(), String> {
        let Some(doc) = self.backend.document_mut() else {
            return Err("No project is open".into());
        };
        let key = cd::project_key(slug);
        let text = spec.to_toml();
        let result = doc.transact(label.to_owned(), |tx| {
            tx.set_info(|i| {
                i.properties.insert(key, Value::Text(text));
            })
        });
        match result {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    fn remove_from_project(&mut self, slug: &str) -> Result<(), String> {
        let Some(doc) = self.backend.document_mut() else {
            return Err("No project is open".into());
        };
        let key = cd::project_key(slug);
        let result = doc.transact("Remove custom device from project", |tx| {
            tx.set_info(|i| {
                i.properties.remove(&key);
            })
        });
        match result {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    /// Saves the form where the person said; returns the id of the symbol.
    fn save_custom_device(&mut self) -> Result<String, String> {
        let mut spec = self.wb.custom_device.spec.clone();
        let mut problems = Vec::new();
        self.wb.custom_device.fields.apply(&mut spec, &mut problems);
        problems.extend(spec.problems());
        if let Some(p) = problems.iter().find(|p| p.error) {
            return Err(p.text.clone());
        }
        let (to_project, to_library) = (
            self.wb.custom_device.to_project,
            self.wb.custom_device.to_library,
        );
        if !to_project && !to_library {
            return Err("Choose where to save it".into());
        }
        let catalog_part = if self.wb.custom_device.to_catalog {
            let (maker, order) = (
                self.wb.custom_device.maker.trim().to_owned(),
                self.wb.custom_device.order.trim().to_owned(),
            );
            if maker.is_empty() || order.is_empty() {
                return Err("The parts catalog needs a maker and an order number".into());
            }
            Some(spec.catalog_part(&maker, &order))
        } else {
            None
        };
        let taken_name =
            |m: &Mine| m.spec.name.trim().to_lowercase() == spec.name.trim().to_lowercase();
        let editing = self.wb.custom_device.slug.clone();
        if let Some(other) = self
            .wb
            .custom_device
            .mine
            .iter()
            .find(|m| taken_name(m) && Some(&m.slug) != editing.as_ref())
            && editing.is_some()
        {
            return Err(format!(
                "A device named \u{201c}{}\u{201d} exists: pick another name",
                other.spec.name
            ));
        }
        let slug = match editing {
            Some(s) => s,
            None => {
                let mut taken: Vec<String> = self
                    .wb
                    .custom_device
                    .mine
                    .iter()
                    .map(|m| m.slug.clone())
                    .collect();
                if let Some(folder) = self.user_symbol_folder() {
                    taken.extend(cd::slugs_on_disk(&folder));
                }
                cd::unique_slug(&spec.name, &taken)
            }
        };
        // Build the symbol first: nothing is written when it does not draw.
        spec.symbol_with_slug(&slug).map_err(|e| e.join("; "))?;
        let mut where_ = Vec::new();
        if to_project {
            self.store_in_project(&slug, &spec, "Save custom device")?;
            where_.push("this project");
        }
        if to_library {
            let folder = self
                .user_symbol_folder()
                .ok_or("No folder for your library on this computer")?;
            cd::save_to_folder(&folder, &slug, &spec)?;
            where_.push("your library");
        }
        if let Some(part) = catalog_part {
            let path = self
                .wb
                .custom_device
                .catalog_path
                .clone()
                .or_else(novo_parts::user_catalog_path)
                .ok_or("No folder for your parts catalog on this computer")?;
            super::parts::import::save_parts_to_user_catalog(&path, &[part])
                .map_err(|e| format!("The parts catalog was not written: {e}"))?;
            where_.push("your parts catalog");
        }
        let ui = &mut self.wb.custom_device;
        ui.slug = Some(slug.clone());
        ui.spec = spec.clone();
        ui.status = format!("Saved in {}", where_.join(" and "));
        // The catalog is built again with the new symbol.
        self.wb.custom_symbols.key = None;
        self.refresh_custom_list();
        Ok(cd::symbol_id(&slug))
    }

    fn remove_custom_device(&mut self, slug: &str) {
        let uses = self.custom_uses(slug);
        let in_project = self.project_custom_specs().iter().any(|(s, _)| s == slug);
        if in_project && uses > 0 {
            let text = format!("In use by {uses} on the drawing: delete those first");
            self.wb.custom_device.status = text;
            return;
        }
        let mut errors = Vec::new();
        if in_project && let Err(e) = self.remove_from_project(slug) {
            errors.push(e);
        }
        if let Some(folder) = self.user_symbol_folder()
            && let Err(e) = cd::delete_from_folder(&folder, slug)
        {
            errors.push(e);
        }
        self.wb.custom_symbols.key = None;
        let ui = &mut self.wb.custom_device;
        if ui.slug.as_deref() == Some(slug) {
            ui.slug = None;
        }
        ui.status = if errors.is_empty() {
            "Removed".into()
        } else {
            errors.join("; ")
        };
        self.refresh_custom_list();
    }

    pub(super) fn custom_device_window(&mut self, ctx: &egui::Context) {
        if !self.wb.custom_device.open {
            return;
        }
        let has_project = self.backend.document().is_some();
        let used: Vec<usize> = self
            .wb
            .custom_device
            .mine
            .iter()
            .map(|m| self.custom_uses(&m.slug))
            .collect();
        let mut open = true;
        let mut save: Option<bool> = None;
        let mut edit: Option<usize> = None;
        let mut remove: Option<String> = None;
        let mut fresh = false;
        let palette = ui_palette();
        super::panel::dialog(ctx, "Custom device", [780.0, 600.0])
            .id(super::panel::keep_id(ctx, egui::Id::new("custom_device")))
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "Make a device the library does not have. Name its connection points, pick what kind of thing it is and type what you know: power loss, voltage, current, size. What you leave empty stays unknown and the heat estimate says so. Saved in the project it travels with the file; saved in your library you can use it in every project.",
                );
                let ui_state = &mut self.wb.custom_device;
                let mut problems = Vec::new();
                let mut spec = ui_state.spec.clone();
                ui_state.fields.apply(&mut spec, &mut problems);
                problems.extend(spec.problems());
                let valid = !problems.iter().any(|p| p.error);
                let symbol = spec.symbol().ok();
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(470.0);
                        form(ui, ui_state);
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.set_width(250.0);
                        {
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(250.0, 210.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(rect, 4.0, palette.sunken);
                            ui.painter().rect_stroke(
                                rect,
                                4.0,
                                egui::Stroke::new(1.0, palette.border_subtle),
                                egui::StrokeKind::Inside,
                            );
                            if let Some(symbol) = &symbol {
                                crate::place_palette::paint_symbol(
                                    ui.painter(),
                                    rect.shrink(8.0),
                                    symbol,
                                    None,
                                    palette.text_primary,
                                    true,
                                    false,
                                );
                            }
                            ui.add_space(6.0);
                            for p in &problems {
                                let color = if p.error {
                                    ui.visuals().error_fg_color
                                } else {
                                    palette.text_secondary
                                };
                                ui.add(
                                    egui::Label::new(egui::RichText::new(&p.text).color(color))
                                        .wrap(),
                                );
                            }
                        }
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add_enabled(
                        has_project,
                        egui::Checkbox::new(&mut ui_state.to_project, "This project"),
                    )
                    .on_hover_text("Stored in the project file: it opens anywhere.");
                    ui.checkbox(&mut ui_state.to_library, "My library")
                        .on_hover_text("Stored in your symbol folder: usable in every project.");
                    ui.checkbox(&mut ui_state.to_catalog, "Parts catalog")
                        .on_hover_text("Also a part in your catalog, for the bill of materials.");
                });
                if ui_state.to_catalog {
                    ui.horizontal(|ui| {
                        ui.label("Maker");
                        ui.add(egui::TextEdit::singleline(&mut ui_state.maker).desired_width(120.0));
                        ui.label("Order number");
                        ui.add(egui::TextEdit::singleline(&mut ui_state.order).desired_width(120.0));
                    });
                }
                ui.horizontal(|ui| {
                    let can = valid && (ui_state.to_project || ui_state.to_library);
                    if ui.add_enabled(can, egui::Button::new("Save")).clicked() {
                        save = Some(false);
                    }
                    if ui
                        .add_enabled(
                            can && has_project,
                            egui::Button::new("Save and place"),
                        )
                        .on_hover_text("Saves it and puts it in your hand to place on the page.")
                        .clicked()
                    {
                        save = Some(true);
                    }
                    if ui.button("New device").clicked() {
                        fresh = true;
                    }
                    if !ui_state.to_project && !ui_state.to_library {
                        ui.weak("Choose where to save it");
                    } else if !ui_state.status.is_empty() {
                        ui.weak(&ui_state.status);
                    }
                });
                if !ui_state.mine.is_empty() {
                    ui.separator();
                    novo_theme::widgets::section_label(ui, "My devices");
                    egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                        for (i, m) in ui_state.mine.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(&m.spec.name);
                                let place = match (m.in_project, m.in_library) {
                                    (true, true) => "project, library",
                                    (true, false) => "project",
                                    _ => "library",
                                };
                                ui.weak(place);
                                if ui.small_button("Edit").clicked() {
                                    edit = Some(i);
                                }
                                if ui_state.confirm_remove.as_deref() == Some(&m.slug) {
                                    if ui.small_button("Remove for sure").clicked() {
                                        remove = Some(m.slug.clone());
                                    }
                                } else if ui.small_button("Remove").clicked() {
                                    ui_state.confirm_remove = Some(m.slug.clone());
                                }
                                if used[i] > 0 {
                                    ui.weak(format!("{} on the drawing", used[i]));
                                }
                            });
                        }
                    });
                }
            });
        if !open {
            self.wb.custom_device.open = false;
        }
        if fresh {
            self.wb.custom_device.start("");
        }
        if let Some(i) = edit
            && let Some(m) = self.wb.custom_device.mine.get(i).cloned()
        {
            self.wb.custom_device.load(&m);
        }
        if let Some(slug) = remove {
            self.remove_custom_device(&slug);
            self.wb.custom_device.confirm_remove = None;
        }
        if let Some(place) = save {
            match self.save_custom_device() {
                Ok(id) => {
                    if place {
                        // The catalog takes the symbol before the tool asks for it.
                        self.sync_catalog();
                        self.wb.custom_device.open = false;
                        self.begin_place(&id, None);
                    }
                }
                Err(e) => self.wb.custom_device.status = e,
            }
        }
    }
}

/// The form: name, kind, shape, pins, data.
fn form(ui: &mut egui::Ui, st: &mut CustomDeviceUi) {
    egui::Grid::new("custom_device_head")
        .num_columns(2)
        .spacing([8.0, 6.0])
        .show(ui, |ui| {
            ui.label("Name");
            ui.add(
                egui::TextEdit::singleline(&mut st.spec.name)
                    .hint_text("EV charger 22 kW")
                    .desired_width(300.0),
            );
            ui.end_row();
            ui.label("Kind");
            let mut kind = st.spec.kind;
            egui::ComboBox::from_id_salt("custom_device_kind")
                .selected_text(kind.label())
                .width(300.0)
                .show_ui(ui, |ui| {
                    for k in Kind::ALL {
                        ui.selectable_value(&mut kind, k, k.label());
                    }
                });
            ui.end_row();
            st.set_kind(kind);
            ui.label("Drawn as");
            ui.horizontal(|ui| {
                let mut shape = st.spec.shape;
                egui::ComboBox::from_id_salt("custom_device_shape")
                    .selected_text(shape.label())
                    .width(90.0)
                    .show_ui(ui, |ui| {
                        for s in Shape::ALL {
                            ui.selectable_value(&mut shape, s, s.label());
                        }
                    });
                if shape != st.spec.shape {
                    st.set_shape(shape);
                }
                ui.label("Text");
                ui.add(egui::TextEdit::singleline(&mut st.spec.glyph).desired_width(60.0))
                    .on_hover_text("Up to 4 characters in the middle of the box: EV, PV, UPS");
            });
            ui.end_row();
            if matches!(st.spec.kind, Kind::Source | Kind::Converter) {
                ui.label(if st.spec.kind == Kind::Converter {
                    "Energy"
                } else {
                    "Delivers"
                });
                ui.horizontal(|ui| {
                    if st.spec.kind == Kind::Converter {
                        supply_combo(ui, "custom_device_in", &mut st.spec.supply_in);
                        ui.label("in, out");
                    }
                    supply_combo(ui, "custom_device_out", &mut st.spec.supply_out);
                });
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    novo_theme::widgets::section_label(ui, "Connection points");
    let mut remove: Option<usize> = None;
    let mut up: Option<usize> = None;
    let bar = st.spec.shape == Shape::Bar;
    egui::Grid::new("custom_device_pins")
        .num_columns(5)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            let n = st.spec.pins.len();
            for (i, pin) in st.spec.pins.iter_mut().enumerate() {
                ui.add(egui::TextEdit::singleline(&mut pin.name).desired_width(56.0));
                egui::ComboBox::from_id_salt(("custom_device_side", i))
                    .selected_text(pin.side.label())
                    .width(64.0)
                    .show_ui(ui, |ui| {
                        for s in Side::ALL {
                            if bar && matches!(s, Side::Left | Side::Right) {
                                continue;
                            }
                            ui.selectable_value(&mut pin.side, s, s.label());
                        }
                    });
                egui::ComboBox::from_id_salt(("custom_device_pin_kind", i))
                    .selected_text(pin.kind.label())
                    .width(88.0)
                    .show_ui(ui, |ui| {
                        for k in PinKind::ALL {
                            ui.selectable_value(&mut pin.kind, k, k.label());
                        }
                    });
                ui.checkbox(&mut pin.optional, "spare").on_hover_text(
                    "May stay unconnected without a design check reporting it open.",
                );
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(i > 0, egui::Button::new("\u{2191}").small())
                        .clicked()
                    {
                        up = Some(i);
                    }
                    if ui
                        .add_enabled(n > 1, egui::Button::new("\u{d7}").small())
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
                ui.end_row();
            }
        });
    if let Some(i) = up {
        st.spec.pins.swap(i, i - 1);
    }
    if let Some(i) = remove {
        st.spec.pins.remove(i);
    }
    ui.horizontal(|ui| {
        let edit = ui.add(
            egui::TextEdit::singleline(&mut st.quick)
                .hint_text("Add pins: L1 L2 L3 N PE")
                .desired_width(190.0),
        );
        let mut side = st.quick_side;
        egui::ComboBox::from_id_salt("custom_device_quick_side")
            .selected_text(side.label())
            .width(64.0)
            .show_ui(ui, |ui| {
                for s in Side::ALL {
                    if bar && matches!(s, Side::Left | Side::Right) {
                        continue;
                    }
                    ui.selectable_value(&mut side, s, s.label());
                }
            });
        st.quick_side = side;
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.button("Add").clicked() || enter) && !st.quick.trim().is_empty() {
            st.add_quick();
        }
    });
    ui.add_space(6.0);
    novo_theme::widgets::section_label(ui, "Data");
    egui::Grid::new("custom_device_data")
        .num_columns(4)
        .spacing([8.0, 6.0])
        .show(ui, |ui| {
            let f = &mut st.fields;
            let field = |ui: &mut egui::Ui, text: &mut String, hint: &str| {
                ui.add(
                    egui::TextEdit::singleline(text)
                        .desired_width(70.0)
                        .hint_text(hint),
                );
            };
            ui.label("Power loss (W)");
            ui.horizontal(|ui| {
                field(ui, &mut f.loss, "heat");
                ui.checkbox(&mut st.spec.data.loss_estimated, "estimate")
                    .on_hover_text("Tick when this is your own estimate, not a maker figure.");
            });
            ui.label("Rated power (kW)");
            field(ui, &mut f.power, "");
            ui.end_row();
            ui.label("Voltage (V)");
            field(ui, &mut f.voltage, "");
            ui.label("Current (A)");
            field(ui, &mut f.current, "");
            ui.end_row();
            ui.label("Width (mm)");
            field(ui, &mut f.width, "");
            ui.label("Height (mm)");
            field(ui, &mut f.height, "");
            ui.end_row();
            ui.label("Depth (mm)");
            field(ui, &mut f.depth, "");
            ui.end_row();
        });
}

fn supply_combo(ui: &mut egui::Ui, id: &str, value: &mut Supply) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(value.label())
        .width(54.0)
        .show_ui(ui, |ui| {
            for s in [Supply::Ac, Supply::Dc] {
                ui.selectable_value(value, s, s.label());
            }
        });
}

#[cfg(test)]
impl CustomDeviceUi {
    pub(super) fn set_spec_for_test(
        &mut self,
        spec: DeviceSpec,
        loss: &str,
        voltage: &str,
        current: &str,
    ) {
        self.spec = spec;
        self.fields = Fields {
            loss: loss.into(),
            voltage: voltage.into(),
            current: current.into(),
            ..Fields::default()
        };
        self.slug = None;
    }

    pub(super) fn set_catalog_for_test(
        &mut self,
        path: std::path::PathBuf,
        maker: &str,
        order: &str,
    ) {
        self.to_catalog = true;
        self.catalog_path = Some(path);
        self.maker = maker.into();
        self.order = order.into();
    }

    pub(super) fn set_targets_for_test(&mut self, project: bool, library: bool) {
        self.to_project = project;
        self.to_library = library;
    }

    pub(super) fn name_for_test(&self) -> &str {
        &self.spec.name
    }

    pub(super) fn status_for_test(&self) -> &str {
        &self.status
    }

    pub(super) fn new_for_test(&mut self) {
        self.start("");
    }

    pub(super) fn quick_add_for_test(&mut self, text: &str) {
        self.quick = text.into();
        self.add_quick();
    }

    pub(super) fn pin_count_for_test(&self) -> usize {
        self.spec.pins.len()
    }

    pub(super) fn bar_for_test(&mut self) {
        self.spec
            .pins
            .push(PinSpec::new("SIDE", Side::Left, PinKind::PowerIn));
        self.set_shape(Shape::Bar);
    }

    pub(super) fn rename_for_test(&mut self, name: &str) {
        self.spec.name = name.into();
    }
}

#[cfg(test)]
impl NovoApp {
    pub(super) fn save_custom_device_for_test(&mut self) -> Result<String, String> {
        self.refresh_custom_list();
        self.save_custom_device()
    }

    pub(super) fn remove_custom_device_for_test(&mut self, slug: &str) {
        self.remove_custom_device(slug);
    }
}

#[cfg(test)]
mod tests;
