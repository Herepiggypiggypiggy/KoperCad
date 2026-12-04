//! Preferences > 3D view: render quality, what is drawn, the camera, the
//! unit measurements are written in and what is on when the app starts.
//! The values are `settings::View3dPrefs`; `view3d_prefs` gives them to the
//! view. Find it in Preferences (top bar mark > Preferences), the "3D view"
//! page, or Ctrl K "3D view settings".

use eframe::egui;

use super::preferences::{choice, section};
use crate::app::view3d::controls::Controls;
use crate::app::view3d::options::{ALL, ViewOption, read_control};
use crate::app::view3d::prefs::STARTABLE;
use crate::settings::{LENSES, START_VIEWS, View3dPrefs};

/// What the startable options are right now, for "Use what is on now".
pub(super) fn on_now(controls: &Controls) -> Vec<(ViewOption, bool)> {
    STARTABLE
        .iter()
        .map(|&o| (o, read_control(controls, o)))
        .collect()
}

/// The command id of an option, the key of "on at start".
fn key(option: ViewOption) -> &'static str {
    ALL.iter()
        .find(|s| s.option == option)
        .map_or("", |s| s.command)
}

/// The label of an option.
fn label(option: ViewOption) -> &'static str {
    ALL.iter()
        .find(|s| s.option == option)
        .map_or("", |s| s.label)
}

/// What the option is without a choice: the view's own default.
fn default_of(option: ViewOption) -> bool {
    read_control(&Controls::default(), option)
}

/// Whether the option is on at start under `prefs`.
fn at_start(prefs: &View3dPrefs, option: ViewOption) -> bool {
    crate::app::view3d::prefs::on_at_start(prefs, option, default_of(option))
}

/// Records the choice for one option; a choice equal to the default is not
/// kept, so the file only holds what the person changed.
fn set_at_start(prefs: &mut View3dPrefs, option: ViewOption, on: bool) {
    let id = key(option);
    if on == default_of(option) {
        prefs.start_layers.remove(id);
    } else {
        prefs.start_layers.insert(id.to_owned(), on);
    }
}

/// Draws the page. `trackpad` is the trackpad-pans setting, which lives
/// beside the preferences; `now` is what the toolbar holds.
pub(super) fn page(
    ui: &mut egui::Ui,
    prefs: &mut View3dPrefs,
    trackpad: &mut bool,
    now: &[(ViewOption, bool)],
) {
    super::window_help::add(
        ui.ctx(),
        "Quality sets the shadows, metal finish and occlusion; the view still steps \
         down by itself on a slow graphics card. Lengths on the picture and in \
         Measure are written in the chosen unit; the project, the files and the typed \
         boxes stay in millimetres. What is on at start is used when the app starts; \
         the Layers menu of the 3D view changes it for the session.",
    );

    section(ui, "Quality", true);
    let mut quality: &'static str = match prefs.quality_id() {
        "balanced" => "balanced",
        "fast" => "fast",
        _ => "full",
    };
    choice(
        ui,
        "Render quality",
        "",
        &mut quality,
        &[("full", "Full"), ("balanced", "Balanced"), ("fast", "Fast")],
    );
    prefs.quality = if quality == "full" { "" } else { quality }.into();
    let mut edges = !prefs.hide_edges;
    let mut labels = !prefs.hide_labels;
    ui.horizontal(|ui| {
        ui.checkbox(&mut edges, "Edges");
        ui.add_space(12.0);
        ui.checkbox(&mut labels, "Tag labels");
    });
    prefs.hide_edges = !edges;
    prefs.hide_labels = !labels;

    section(ui, "Camera", false);
    let mut lens: &'static str = LENSES
        .iter()
        .find(|(id, _, _)| *id == prefs.lens_id())
        .map_or("normal", |(id, _, _)| *id);
    // Five lenses do not fit one segmented row in the docked panel: a list.
    super::preferences::row_title(ui, "Lens", "");
    let lens_text = |id: &str| {
        LENSES
            .iter()
            .find(|(i, _, _)| *i == id)
            .map_or(String::new(), |(_, name, deg)| {
                format!("{name} {deg:.0}\u{b0}")
            })
    };
    egui::ComboBox::from_id_salt("lens_pref")
        .selected_text(lens_text(lens))
        .show_ui(ui, |ui| {
            for (id, _, _) in LENSES {
                ui.selectable_value(&mut lens, id, lens_text(id));
            }
        });
    ui.add_space(8.0);
    prefs.lens = if lens == "normal" { "" } else { lens }.into();
    let mut first: &'static str = START_VIEWS
        .iter()
        .find(|(id, _)| *id == prefs.start_view_id())
        .map_or("iso", |(id, _)| *id);
    choice(ui, "First view", "", &mut first, &START_VIEWS);
    prefs.start_view = if first == "iso" { "" } else { first }.into();
    ui.checkbox(trackpad, "Trackpad swipes pan");
    ui.add_space(8.0);

    section(ui, "Units", false);
    let mut unit: &'static str = novo_view3d::dimension::LengthUnit::from_id(&prefs.unit).id();
    choice(
        ui,
        "Measurements in",
        "",
        &mut unit,
        &[("mm", "mm"), ("cm", "cm"), ("in", "in")],
    );
    prefs.unit = if unit == "mm" { "" } else { unit }.into();
    if unit != "mm" {
        ui.weak("Wire and heat texts stay in mm.");
    }

    section(ui, "On at start", false);
    egui::Grid::new("view3d_prefs_start")
        .num_columns(2)
        .spacing([24.0, 4.0])
        .show(ui, |ui| {
            for pair in STARTABLE.chunks(2) {
                for &option in pair {
                    let mut on = at_start(prefs, option);
                    if ui.checkbox(&mut on, label(option)).changed() {
                        set_at_start(prefs, option, on);
                    }
                }
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button("Use what is on now").clicked() {
            for &(option, on) in now {
                set_at_start(prefs, option, on);
            }
        }
        if ui
            .add_enabled(!prefs.start_layers.is_empty(), egui::Button::new("Reset"))
            .clicked()
        {
            prefs.start_layers.clear();
        }
    });
    ui.add_space(8.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_equal_to_the_default_is_not_kept() {
        let mut p = View3dPrefs::default();
        set_at_start(&mut p, ViewOption::GroundGrid, false);
        assert_eq!(p.start_layers.get("view.3d_ground_grid"), Some(&false));
        assert!(!at_start(&p, ViewOption::GroundGrid));
        set_at_start(&mut p, ViewOption::GroundGrid, true);
        assert!(p.start_layers.is_empty());
        assert!(at_start(&p, ViewOption::GroundGrid));
    }

    #[test]
    fn every_startable_row_has_a_label_a_command_and_a_default() {
        for &o in STARTABLE {
            assert!(!label(o).is_empty(), "{o:?}");
            assert!(key(o).starts_with("view.3d_"), "{o:?}");
        }
        assert!(default_of(ViewOption::Enclosure));
        assert!(default_of(ViewOption::GroundGrid));
        assert!(!default_of(ViewOption::Dimensions));
    }

    #[test]
    fn use_what_is_on_now_stores_only_the_differences() {
        let mut c = Controls {
            dimensions: true,
            ..Controls::default()
        };
        c.layers.door = false;
        let mut p = View3dPrefs::default();
        for (o, on) in on_now(&c) {
            set_at_start(&mut p, o, on);
        }
        assert_eq!(p.start_layers.len(), 2);
        assert_eq!(p.start_layers.get("view.3d_dimensions"), Some(&true));
        assert_eq!(p.start_layers.get("view.3d_door_layer"), Some(&false));
    }
}
