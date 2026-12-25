//! The UI kit gallery (`view.ui_kit_gallery`, Ctrl K "UI kit gallery"): every
//! control of the kit (`novo_theme::kit`) in one window, in the current theme,
//! with the rule for when to use it. This is where a person and a reviewer
//! check the controls; new panels are built from these and nothing else
//! (readiness plan section 5).
//!
//! Where the user finds it: Ctrl K, "UI kit gallery".

use eframe::egui;
use novo_theme::kit::{
    self, MenuRow, NumberField, PropertyRow, Provenance, dropdown, panel_header, provenance_pill,
    switch,
};
use novo_theme::table::{RowState, TableAlign, TableCell, TableColumn};
use novo_theme::widgets::{self, danger_button, ghost_button, primary_button, segmented};

use super::NovoApp;

const TABS: [&str; 4] = ["Inputs", "Rows", "Menus", "Buttons"];

const CITIES: [&str; 12] = [
    "Amsterdam",
    "Berlin",
    "Copenhagen",
    "Dublin",
    "Eindhoven",
    "Frankfurt",
    "Ghent",
    "Hamburg",
    "Innsbruck",
    "Jena",
    "Karlsruhe",
    "Lisbon",
];

/// State of the open window: the demo values the controls edit.
pub(crate) struct UiKitGallery {
    pub open: bool,
    tab: usize,
    width: f64,
    power: f64,
    ambient: f64,
    quality: usize,
    few: usize,
    many: usize,
    auto: bool,
    show_map: bool,
    last_menu: String,
    row: usize,
}

impl Default for UiKitGallery {
    fn default() -> Self {
        Self {
            open: false,
            tab: 0,
            width: 600.0,
            power: 42.5,
            ambient: 35.0,
            quality: 1,
            few: 0,
            many: 4,
            auto: true,
            show_map: false,
            last_menu: String::new(),
            row: 0,
        }
    }
}

impl UiKitGallery {
    #[cfg(test)]
    pub(super) fn set_tab(&mut self, tab: usize) {
        self.tab = tab;
    }
}

impl NovoApp {
    /// `view.ui_kit_gallery`: opens the window, or closes it when it is open.
    pub(super) fn toggle_ui_kit_gallery(&mut self) {
        self.wb.shell.ui_kit_gallery.open = !self.wb.shell.ui_kit_gallery.open;
    }

    pub(super) fn ui_kit_gallery_window(&mut self, ctx: &egui::Context) {
        if !self.wb.shell.ui_kit_gallery.open {
            return;
        }
        let mut open = true;
        super::panel::dialog(ctx, "UI kit gallery", [560.0, 600.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                let state = &mut self.wb.shell.ui_kit_gallery;
                widgets::tabs(ui, &mut state.tab, &TABS);
                ui.add_space(6.0);
                match state.tab {
                    0 => inputs_tab(ui, state),
                    1 => rows_tab(ui, state),
                    2 => menus_tab(ui, state),
                    _ => buttons_tab(ui),
                }
            });
        if !open {
            self.wb.shell.ui_kit_gallery.open = false;
        }
    }
}

fn rule(ui: &mut egui::Ui, text: &str) {
    widgets::section_label(ui, text);
}

fn inputs_tab(ui: &mut egui::Ui, s: &mut UiKitGallery) {
    rule(ui, "NUMBER");
    PropertyRow::new("Width").show(ui, |ui| {
        ui.add(
            NumberField::new(&mut s.width)
                .unit("mm")
                .range(100.0..=2000.0)
                .step(1.0)
                .decimals(0),
        );
    });
    PropertyRow::new("Losses").show(ui, |ui| {
        ui.add(NumberField::new(&mut s.power).unit("W").range(0.0..=500.0));
    });
    PropertyRow::new("Out of range").show(ui, |ui| {
        let mut bad = 3000.0;
        ui.add(NumberField::new(&mut bad).unit("mm").range(100.0..=2000.0));
    });
    rule(ui, "CHOICE");
    PropertyRow::new("Quality (2 to 4)").show(ui, |ui| {
        segmented(ui, &mut s.quality, &["Quick", "Balanced", "Thorough"]);
    });
    PropertyRow::new("Five choices").show(ui, |ui| {
        dropdown(ui, "kit_few", &mut s.few, &CITIES[..5]);
    });
    PropertyRow::new("Twelve, searchable").show(ui, |ui| {
        dropdown(ui, "kit_many", &mut s.many, &CITIES);
    });
    rule(ui, "ON OR OFF");
    switch(ui, &mut s.auto, "Auto re-run");
    switch(ui, &mut s.show_map, "Temperature map");
}

fn rows_tab(ui: &mut egui::Ui, s: &mut UiKitGallery) {
    rule(ui, "PROPERTY ROWS");
    PropertyRow::new("Ambient")
        .pill(Provenance::Assumed, "Default for a closed room")
        .show(ui, |ui| {
            ui.add(
                NumberField::new(&mut s.ambient)
                    .unit("°C")
                    .range(-20.0..=60.0),
            );
        });
    PropertyRow::new("Losses")
        .pill(Provenance::FromPart, "Part data sheet")
        .show(ui, |ui| {
            ui.add(NumberField::new(&mut s.power).unit("W").range(0.0..=500.0));
        });
    PropertyRow::new("A label too long for its column to hold")
        .pill(Provenance::Estimate, "Heat solver, Balanced")
        .show(ui, |ui| {
            ui.label("value");
        });
    rule(ui, "PROVENANCE");
    ui.horizontal(|ui| {
        for k in Provenance::ALL {
            provenance_pill(ui, k, "Hover for the source");
        }
    });
    rule(ui, "TABLE");
    let columns = [
        TableColumn {
            header: "Device".into(),
            align: TableAlign::Left,
        },
        TableColumn {
            header: "Power".into(),
            align: TableAlign::Right,
        },
    ];
    let widths = novo_theme::table::column_widths(ui.available_width(), &[2.0, 1.0]);
    novo_theme::table::table_header(ui, &columns, &widths, None);
    for (i, (name, w)) in [("-Q1", "0.4"), ("-K1", "2.5"), ("-T1", "18.0")]
        .into_iter()
        .enumerate()
    {
        let state = if i == s.row {
            RowState::Selected
        } else {
            RowState::Normal
        };
        let cells = [
            TableCell {
                text: name,
                numeric: false,
            },
            TableCell {
                text: w,
                numeric: true,
            },
        ];
        if novo_theme::table::table_row(ui, &columns, &widths, &cells, state, ("kit_row", i))
            .clicked()
        {
            s.row = i;
        }
    }
    rule(ui, "HEADER");
    panel_header(ui, "Heat", |ui| {
        widgets::icon_button(ui, novo_theme::icons::X, "Close");
    });
}

fn menus_tab(ui: &mut egui::Ui, s: &mut UiKitGallery) {
    rule(ui, "MENU");
    let rows = [
        MenuRow::item("Connect from here").shortcut("W"),
        MenuRow::item("Add terminal"),
        MenuRow::Separator,
        MenuRow::item("Go to other end").shortcut("G"),
        MenuRow::item("Properties").shortcut("Enter"),
        MenuRow::item("Delete").shortcut("Del").disabled(),
    ];
    let many: Vec<String> = (1..=16).map(|i| format!("Action {i}")).collect();
    let many_rows: Vec<MenuRow> = many.iter().map(|l| MenuRow::item(l)).collect();
    let area = ui
        .group(|ui| ui.label("Right-click here for a short menu"))
        .response;
    let area = area.interact(egui::Sense::click());
    if let Some(i) = kit::context_menu(&area, &rows) {
        s.last_menu = format!("{i}");
    }
    let big = ui
        .group(|ui| ui.label("Right-click here for sixteen rows: twelve and More"))
        .response;
    let big = big.interact(egui::Sense::click());
    if let Some(i) = kit::context_menu(&big, &many_rows) {
        s.last_menu = format!("Action {}", i + 1);
    }
    if !s.last_menu.is_empty() {
        ui.weak(format!("Chose {}", s.last_menu));
    }
}

fn buttons_tab(ui: &mut egui::Ui) {
    rule(ui, "BUTTONS");
    ui.horizontal(|ui| {
        primary_button(ui, "Run");
        let _ = ui.button("Quiet");
        ghost_button(ui, "Ghost");
        danger_button(ui, "Delete");
    });
    ui.weak("One primary button per window.");
    rule(ui, "TOOLTIPS");
    ui.horizontal(|ui| {
        use kit::pictures;
        for (name, line, picture) in [
            (
                "Connect",
                "Click a pin, then another",
                pictures::connect as kit::Picture,
            ),
            ("Place", "The device follows the pointer", pictures::place),
            ("Cable", "Runs between two locations", pictures::cable),
            ("Box select", "Drag over what to mark", pictures::box_select),
        ] {
            kit::Tooltip::new(name)
                .line(line)
                .picture(Some(picture))
                .show(ui.button(name));
        }
    });
}

#[cfg(test)]
mod tests;
