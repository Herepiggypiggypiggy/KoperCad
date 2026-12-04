//! The 3D view's preferences at work (Preferences > 3D view): what the view
//! starts with and what a change of a preference does to the view that is
//! already open. The preferences themselves are `settings::View3dPrefs`.
//!
//! Quality, the lens and the unit act at once; what is shown at start and the
//! first view act when the app starts (the person's own switching of the
//! Layers rows afterwards is theirs, and is never undone by a preference).

use novo_view3d::ViewPreset;
use novo_view3d::dimension::LengthUnit;

use crate::app::view3d::controls::Controls;
use crate::app::view3d::options::{ViewOption, write_control};
use crate::settings::View3dPrefs;

/// The options "What is on at start" offers, in the order the page lists
/// them: the layers and the drawing aids that live in the toolbar's controls.
pub(crate) const STARTABLE: &[ViewOption] = &[
    ViewOption::Enclosure,
    ViewOption::Door,
    ViewOption::Wires,
    ViewOption::DeviceShapes,
    ViewOption::SlottedDucts,
    ViewOption::Surfaces,
    ViewOption::DuctFill,
    ViewOption::ConnectionPoints,
    ViewOption::GroundGrid,
    ViewOption::FlagMarkers,
    ViewOption::Dimensions,
    ViewOption::MissingData,
];

/// The shadows, metal finish and occlusion a quality gives.
pub(crate) fn quality_switches(quality_id: &str) -> [(ViewOption, bool); 3] {
    let (shadows, finish, occlusion) = match quality_id {
        "fast" => (false, false, false),
        "balanced" => (true, true, false),
        _ => (true, true, true),
    };
    [
        (ViewOption::Shadows, shadows),
        (ViewOption::MetalFinish, finish),
        (ViewOption::Occlusion, occlusion),
    ]
}

/// The standard view of a first-view id.
pub(crate) fn preset_of(id: &str) -> ViewPreset {
    match id {
        "front" => ViewPreset::Front,
        "right" => ViewPreset::Right,
        "left" => ViewPreset::Left,
        "top" => ViewPreset::Top,
        _ => ViewPreset::Iso,
    }
}

/// The unit of the preference.
pub(crate) fn unit_of(prefs: &View3dPrefs) -> LengthUnit {
    LengthUnit::from_id(&prefs.unit)
}

/// Whether the option is on at start: what the person chose, else the view's
/// own default.
pub(crate) fn on_at_start(prefs: &View3dPrefs, option: ViewOption, default: bool) -> bool {
    let Some(spec) = crate::app::view3d::options::ALL
        .iter()
        .find(|s| s.option == option)
    else {
        return default;
    };
    prefs
        .start_layers
        .get(spec.command)
        .copied()
        .unwrap_or(default)
}

/// What the view takes from the preferences, kept so a change is told from
/// no change.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Applied {
    prefs: Option<View3dPrefs>,
}

impl Applied {
    /// Whether the preferences are not yet what the view was last given.
    pub(crate) fn stale(&self, prefs: &View3dPrefs) -> bool {
        self.prefs.as_ref() != Some(prefs)
    }

    /// Whether this is the first time, at start.
    #[cfg(test)]
    pub(crate) fn first(&self) -> bool {
        self.prefs.is_none()
    }

    /// Gives the view the preferences: everything at start, only what
    /// changed afterwards. Returns the first-view preset when it is time to
    /// go to one (at start, and not the isometric default the camera
    /// already has).
    pub(crate) fn apply(
        &mut self,
        prefs: &View3dPrefs,
        controls: &mut Controls,
        camera: &mut novo_view3d::Camera,
    ) -> Option<ViewPreset> {
        let before = self.prefs.take();
        let first = before.is_none();
        let default = View3dPrefs::default();
        let was = before.as_ref().unwrap_or(&default);
        if first || prefs.quality_id() != was.quality_id() {
            for (option, on) in quality_switches(prefs.quality_id()) {
                write_control(controls, option, on);
            }
        }
        if first || prefs.lens_id() != was.lens_id() {
            camera.fov_y = prefs.fov_y();
        }
        let mut preset = None;
        if first {
            for &option in STARTABLE {
                let current = crate::app::view3d::options::read_control(controls, option);
                let on = on_at_start(prefs, option, current);
                write_control(controls, option, on);
            }
            let view = preset_of(prefs.start_view_id());
            if view != ViewPreset::Iso {
                preset = Some(view);
            }
        }
        self.prefs = Some(prefs.clone());
        preset
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefs(f: impl FnOnce(&mut View3dPrefs)) -> View3dPrefs {
        let mut p = View3dPrefs::default();
        f(&mut p);
        p
    }

    #[test]
    fn the_defaults_change_nothing_about_the_view() {
        let mut c = Controls::default();
        let before = c.clone();
        let mut cam = novo_view3d::Camera::default();
        let was = cam;
        let mut applied = Applied::default();
        assert!(applied.first() && applied.stale(&View3dPrefs::default()));
        let go = applied.apply(&View3dPrefs::default(), &mut c, &mut cam);
        assert_eq!(go, None);
        assert_eq!(c, before);
        assert_eq!(cam, was);
        assert!(!applied.stale(&View3dPrefs::default()));
        assert!(!applied.first());
    }

    #[test]
    fn each_quality_sets_shadows_finish_and_occlusion() {
        for (q, want) in [
            ("", [true, true, true]),
            ("full", [true, true, true]),
            ("balanced", [true, true, false]),
            ("fast", [false, false, false]),
            ("garbage", [true, true, true]),
        ] {
            let mut c = Controls::default();
            let mut cam = novo_view3d::Camera::default();
            Applied::default().apply(&prefs(|p| p.quality = q.into()), &mut c, &mut cam);
            assert_eq!([c.shadows, c.finish, c.ssao], want, "{q}");
        }
    }

    #[test]
    fn a_later_change_of_quality_acts_but_a_layer_the_person_set_stays() {
        let mut c = Controls::default();
        let mut cam = novo_view3d::Camera::default();
        let mut applied = Applied::default();
        applied.apply(&View3dPrefs::default(), &mut c, &mut cam);
        // The person switches the door layer off by hand.
        c.layers.door = false;
        applied.apply(&prefs(|p| p.quality = "fast".into()), &mut c, &mut cam);
        assert!(!c.shadows && !c.finish && !c.ssao);
        assert!(!c.layers.door, "a preference never undoes a manual switch");
        // The quality asked for again after a manual switch of shadows.
        c.shadows = true;
        applied.apply(&prefs(|p| p.quality = "fast".into()), &mut c, &mut cam);
        assert!(c.shadows, "no change of quality, nothing written");
    }

    #[test]
    fn the_lens_sets_the_field_of_view() {
        let mut c = Controls::default();
        let mut cam = novo_view3d::Camera::default();
        let mut applied = Applied::default();
        applied.apply(&prefs(|p| p.lens = "wide".into()), &mut c, &mut cam);
        assert!((cam.fov_y - 50f32.to_radians()).abs() < 1e-6);
        applied.apply(&prefs(|p| p.lens = "narrow".into()), &mut c, &mut cam);
        assert!((cam.fov_y - 20f32.to_radians()).abs() < 1e-6);
        applied.apply(&View3dPrefs::default(), &mut c, &mut cam);
        assert!((cam.fov_y - 35f32.to_radians()).abs() < 1e-6);
        assert!((prefs(|p| p.lens = "x".into()).fov_y() - 35f32.to_radians()).abs() < 1e-6);
    }

    #[test]
    fn what_is_on_at_start_is_applied_once_and_missing_ids_keep_the_default() {
        let mut p = View3dPrefs::default();
        p.start_layers.insert("view.3d_ground_grid".into(), false);
        p.start_layers.insert("view.3d_dimensions".into(), true);
        p.start_layers.insert("view.3d_surfaces".into(), true);
        p.start_layers.insert("no.such.command".into(), true);
        let mut c = Controls::default();
        let mut cam = novo_view3d::Camera::default();
        let mut applied = Applied::default();
        applied.apply(&p, &mut c, &mut cam);
        assert!(!c.ground_grid && c.dimensions && c.surfaces);
        assert!(
            c.layers.shell && c.layers.door && c.layers.wires,
            "untouched"
        );
        // Later the person turns the grid back on; a repeat does not undo it.
        c.ground_grid = true;
        applied.apply(&p, &mut c, &mut cam);
        assert!(c.ground_grid);
    }

    #[test]
    fn the_first_view_is_asked_for_once_and_isometric_asks_for_nothing() {
        let mut cam = novo_view3d::Camera::default();
        for (id, want) in [
            ("", None),
            ("iso", None),
            ("front", Some(ViewPreset::Front)),
            ("right", Some(ViewPreset::Right)),
            ("left", Some(ViewPreset::Left)),
            ("top", Some(ViewPreset::Top)),
            ("nonsense", None),
        ] {
            let mut c = Controls::default();
            let mut applied = Applied::default();
            let p = prefs(|p| p.start_view = id.into());
            assert_eq!(applied.apply(&p, &mut c, &mut cam), want, "{id}");
            assert_eq!(applied.apply(&p, &mut c, &mut cam), None, "{id} again");
        }
    }

    #[test]
    fn the_unit_reads_its_id() {
        assert_eq!(unit_of(&View3dPrefs::default()), LengthUnit::Mm);
        assert_eq!(unit_of(&prefs(|p| p.unit = "in".into())), LengthUnit::Inch);
        assert_eq!(unit_of(&prefs(|p| p.unit = "cm".into())), LengthUnit::Cm);
    }

    #[test]
    fn every_startable_option_is_a_control_and_has_a_command() {
        let mut c = Controls::default();
        for &o in STARTABLE {
            assert!(write_control(&mut c, o, true), "{o:?}");
            assert!(
                crate::app::view3d::options::ALL
                    .iter()
                    .any(|s| s.option == o)
            );
        }
        assert!(!write_control(&mut c, ViewOption::Heat, true));
    }

    #[test]
    fn preferences_round_trip_and_an_old_settings_file_loads() {
        let p = prefs(|p| {
            p.quality = "balanced".into();
            p.hide_edges = true;
            p.lens = "wide".into();
            p.start_view = "top".into();
            p.unit = "in".into();
            p.start_layers.insert("view.3d_pins".into(), true);
        });
        let s = crate::settings::Settings {
            view3d: p.clone(),
            ..Default::default()
        };
        let text = ron::to_string(&s).unwrap();
        let back: crate::settings::Settings = ron::from_str(&text).unwrap();
        assert_eq!(back.view3d, p);
        let old: crate::settings::Settings =
            ron::from_str("(recent_actions: [\"view.fit\"])").unwrap();
        assert_eq!(old.view3d, View3dPrefs::default());
    }

    #[test]
    fn inches_and_centimetres_are_a_display_conversion_of_the_mm_model() {
        use novo_view3d::dimension::LengthUnit::{Cm, Inch, Mm};
        // Round trips and known values.
        for mm in [0.0, 1.0, 25.4, 600.0, 1234.5, 99_999.0] {
            assert!((Inch.from_mm(mm) * 25.4 - mm).abs() < 1e-9);
            assert!((Cm.from_mm(mm) * 10.0 - mm).abs() < 1e-9);
            assert_eq!(Mm.from_mm(mm), mm);
        }
        assert_eq!(Inch.format(600.0), "23.62 in");
        assert_eq!(Inch.format(0.0), "0.00 in");
        assert_eq!(Cm.format(0.04), "0.0 cm");
        assert_eq!(Cm.format(1000.0), "100.0 cm");
        // The unit never reaches the typed boxes: they read mm whatever is chosen.
        let p = prefs(|p| p.unit = "in".into());
        assert_eq!(crate::app::view3d::nudge::parse_mm("600"), Some(600.0));
        assert_eq!(crate::app::view3d::nudge::parse_mm("600 mm"), Some(600.0));
        // The model's lengths (Dimension::mm) are the same in every unit.
        assert_eq!(unit_of(&p), Inch);
    }

    #[test]
    fn a_settings_file_without_the_new_keys_loads_unchanged() {
        // A file from the build before this one: other keys only.
        let old = r#"(recent_actions: ["view.fit"], trackpad_pans: true, reduce_motion: true, appearance_theme: "light")"#;
        let s: crate::settings::Settings = ron::from_str(old).unwrap();
        assert_eq!(s.view3d, View3dPrefs::default());
        assert!(s.trackpad_pans && s.reduce_motion);
        assert_eq!(s.appearance_theme, "light");
        // Written again it keeps everything and reads back equal.
        let back: crate::settings::Settings = ron::from_str(&ron::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        // A partly filled view3d block fills the rest with defaults.
        let part: crate::settings::Settings = ron::from_str(r#"(view3d: (unit: "cm"))"#).unwrap();
        assert_eq!(part.view3d.unit, "cm");
        assert_eq!(part.view3d.quality_id(), "full");
        assert_eq!(part.view3d.lens_id(), "normal");
        assert_eq!(part.view3d.start_view_id(), "iso");
        assert!(part.view3d.start_layers.is_empty());
    }
}
