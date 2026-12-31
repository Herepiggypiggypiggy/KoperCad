//! The 3D view's toolbar: layer toggles (enclosure, door, wires) and the door
//! control. The state is view state; the project is untouched. The scene
//! build and the door swing are applied in `view3d.rs`.

use eframe::egui;
use std::collections::BTreeSet;

use novo_view3d::{ItemId, Layers, Section, SectionAxis};

use crate::app::view3d::options::{Values, ViewOption};

/// Margin from the view's corner, in points.
const MARGIN: f32 = 12.0;
/// Width of the door angle slider.
const SLIDER_WIDTH: f32 = 120.0;

/// How far Pulled apart opens when it is switched on, 0 to 1.
pub(in crate::app) const EXPLODE_START: f32 = 0.6;

/// What the toolbar sets.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Controls {
    pub(in crate::app) layers: Layers,
    /// How far the door is asked to be open, in degrees; 0 closed.
    pub(in crate::app) door_deg: f64,
    /// The Move tool: a drag on a device, rail or duct moves it.
    pub(in crate::app) move_items: bool,
    /// Soft shadows from the key light.
    pub(in crate::app) shadows: bool,
    /// Build order: how many steps are done, `None` for the whole cabinet.
    pub(in crate::app) assembly: Option<usize>,
    /// Pulled apart in build order: how far, 0 to 1, `None` for off.
    pub(in crate::app) explode: Option<f32>,
    /// Wire-it: the wire being run, `None` for off (`crate::app::view3d::wire_it::RESUME`
    /// opens at the first wire not run).
    pub(in crate::app) wire_it: Option<usize>,
    /// Brushed grain on the plate, streaks on rails.
    pub(in crate::app) finish: bool,
    /// Devices, rails and ducts the user hid; the project is untouched.
    pub(in crate::app) hidden: BTreeSet<ItemId>,
    /// Screen-space ambient occlusion (the frame governor may pause it).
    pub(in crate::app) ssao: bool,
    /// This GPU draws occlusion at all. Set by the host each frame.
    pub(in crate::app) ssao_available: bool,
    /// Measuring lines: the enclosure's size and the selected part's.
    pub(in crate::app) dimensions: bool,
    /// The frame governor has stepped the quality down: the toolbar offers
    /// to restore it. Set by the host each frame.
    pub(in crate::app) reduced: bool,
    /// The user pressed "Restore quality"; the host acts on it and clears it.
    pub(in crate::app) restore: bool,
    /// The "?" badge (no part data) on every device, not only on hover.
    pub(in crate::app) missing_data: bool,
    /// The door, walls, roof, floor and extra plates as faint panes (View
    /// > Cabinet > Cabinet surfaces picks one to highlight).
    pub(in crate::app) surfaces: bool,
    /// A marker where each terminal of a part is (Parts window > Connection
    /// points finds or edits them).
    pub(in crate::app) pins: bool,
    /// Ducts tinted by how full the routed wires leave them.
    pub(in crate::app) duct_fill: bool,
    /// All sections of a multi-section cabinet side by side (read-only view).
    pub(in crate::app) lineup: bool,
    /// The grid on the floor under the cabinet.
    pub(in crate::app) ground_grid: bool,
    /// The problem triangles on parts and openings.
    pub(in crate::app) flag_markers: bool,
    /// How many devices are drawn with a maker model, set by the host each frame.
    pub(in crate::app) models_text: Option<String>,
}

impl Default for Controls {
    fn default() -> Self {
        Controls {
            layers: Layers::default(),
            door_deg: 0.0,
            move_items: false,
            shadows: true,
            assembly: None,
            explode: None,
            wire_it: None,
            finish: true,
            hidden: BTreeSet::new(),
            ssao: true,
            ssao_available: true,
            dimensions: false,
            reduced: false,
            restore: false,
            missing_data: false,
            surfaces: false,
            pins: false,
            duct_fill: false,
            lineup: false,
            ground_grid: true,
            flag_markers: true,
            models_text: None,
        }
    }
}

/// What a frame of the toolbar changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::app) struct Changed {
    pub(in crate::app) layers: bool,
    pub(in crate::app) door: bool,
    /// What the Views menu asked for.
    pub(in crate::app) views: Option<crate::app::view3d::views::ViewsAction>,
}

impl Controls {
    /// Opens a closed door to its limit and closes an open one. Without a
    /// door (`limit` is `None`) nothing happens.
    pub(in crate::app) fn toggle_door(&mut self, limit: Option<f64>) {
        let Some(limit) = limit else {
            return;
        };
        self.door_deg = if self.door_deg > 0.0 { 0.0 } else { limit };
    }

    /// The door angle, held within what the enclosure's door can do.
    pub(in crate::app) fn clamp_door(&mut self, limit: Option<f64>) {
        self.door_deg = self.door_deg.clamp(0.0, limit.unwrap_or(0.0));
        // Switching the door layer off closes it: it comes back shut.
        if !self.layers.door {
            self.door_deg = 0.0;
        }
    }

    /// The door angle the scene should show: closed when the door layer is
    /// off or the enclosure has no door.
    pub(in crate::app) fn door_target(&self, limit: Option<f64>) -> f32 {
        match limit {
            Some(limit) if self.layers.door => self.door_deg.clamp(0.0, limit) as f32,
            _ => 0.0,
        }
    }
}

/// The pane's width while it floats (docked, it takes its strip's).
const PANE_WIDTH: f32 = 300.0;

/// Whether the 3D view pane is docked in a strip: it then covers nothing of
/// the picture, and the panels start at the top.
fn pane_docked(ctx: &egui::Context) -> bool {
    crate::app::panel_dock::slot_of(ctx, "view3d_toolbar").is_some()
}

/// Where the panels under the toolbar start: the compact toolbar of a short
/// window is one row, so they start higher.
pub(in crate::app) fn below(ctx: &egui::Context) -> f32 {
    if pane_docked(ctx) {
        MARGIN
    } else {
        // The pane floats over the top left (a narrow window, or the person
        // floated it): the panels start under it.
        PANE_ROOM
    }
}

/// The room a floating 3D view pane takes at the top left, with its gap.
const PANE_ROOM: f32 = 110.0;

/// What the toolbar is assumed to cover before it has been drawn once, which
/// is when the first fit of the camera happens.
fn first_inset(ctx: &egui::Context) -> f32 {
    if pane_docked(ctx) { 0.0 } else { PANE_ROOM }
}

/// How much of the view's height the toolbar covers at the top, as a
/// fraction: a fit frames the model below it. Before the toolbar has been
/// drawn once it is [`PANE_ROOM`], or nothing when the pane is docked.
pub(in crate::app) fn toolbar_inset(ctx: &egui::Context, view: egui::Rect) -> f32 {
    if pane_docked(ctx) {
        return 0.0;
    }
    let covered = ctx
        .memory(|m| m.area_rect(crate::app::panel::id("view3d_toolbar")))
        .map_or(first_inset(ctx), |r| r.bottom() - view.top());
    (covered / view.height().max(1.0)).clamp(0.0, 0.4)
}

/// The 3D view pane: saved views, the section plane while it is on, the
/// quality warning and the door. It is a pane of the right strip (it folds,
/// floats and moves to another edge), not a chip over the picture.
/// `limit` is how far the enclosure's door opens, `None` when it has none.
/// `values` is a snapshot of the registry (`view3d_options`): a switch edits
/// it and the host writes the difference back to the owner of each option.
#[allow(clippy::too_many_arguments)] // one call site; a struct would only rename them
pub(in crate::app) fn toolbar(
    ctx: &egui::Context,
    view: egui::Rect,
    controls: &mut Controls,
    values: &mut Values,
    limit: Option<f64>,
    views: &[crate::settings::CameraBookmark],
    section: &mut Option<Section>,
    bounds: &dyn Fn() -> Option<novo_view3d::Aabb>,
) -> Changed {
    let mut changed = Changed::default();
    // A short pane: it opens at the height of its rows, so a lesson or the
    // Fast keys card above it keeps the room (the default is 340).
    crate::app::panel_dock::open_at(ctx, "view3d_toolbar", 150.0);
    // A pane that holds only the folded Views row would eat 150 px of the
    // stack (the Heat pane below it lost its Cooling what-if button below the
    // fold at 1366x768): the first time it has nothing else, it starts folded
    // to its title bar. Opening it is the person's choice and is kept.
    let only_views = !(limit.is_some() && values.get(ViewOption::Door))
        && !values.get(ViewOption::Section)
        && !controls.reduced
        && controls.explode.is_none();
    // Switching Pulled apart on brings its slider and Put together into sight.
    let apart = controls.explode.is_some();
    let was_apart = egui::Id::new("view3d_toolbar_was_apart");
    if apart && !ctx.data(|d| d.get_temp::<bool>(was_apart)).unwrap_or(false) {
        crate::app::panel_dock::set_folded(ctx, "view3d_toolbar", false);
    }
    ctx.data_mut(|d| d.insert_temp(was_apart, apart));
    let seen = egui::Id::new("view3d_toolbar_start_fold_done");
    // Decided when the pane first appears: a later change (the door layer
    // switched off) must not fold a pane the person is using.
    if ctx.data_mut(|d| d.get_persisted::<bool>(seen)).is_none() {
        if only_views {
            crate::app::panel_dock::set_folded(ctx, "view3d_toolbar", true);
        }
        ctx.data_mut(|d| d.insert_persisted(seen, true));
    }
    let panel = crate::app::panel::Panel::new(
        "view3d_toolbar",
        "3D view",
        view,
        crate::app::panel::Side::Left,
        PANE_WIDTH,
    )
    .top(MARGIN)
    .fit()
    .scrolls()
    .dockable()
    .dock_by_default();
    panel.show(ctx, |ui| {
        // Layers, Move, Heat, EMC, Measure, Dimensions and Select and hide
        // live on the 3D rail; this pane keeps what the rail cannot hold:
        // saved views, the section plane while it is on, the door and the
        // quality warning.
        // The door comes first: it stays in reach with the section on.
        if let Some(limit) = limit
            && values.get(ViewOption::Door)
        {
            ui.horizontal(|ui| {
                let label = if controls.door_deg > 0.0 {
                    "Close door"
                } else {
                    "Open door"
                };
                if ui
                    .button(label)
                    .on_hover_text(crate::app::tips::hover(
                        ui.ctx(),
                        "Open or close the door",
                        "view.3d_door",
                    ))
                    .clicked()
                {
                    controls.toggle_door(Some(limit));
                    changed.door = true;
                }
                ui.spacing_mut().slider_width = SLIDER_WIDTH;
                let slider = egui::Slider::new(&mut controls.door_deg, 0.0..=limit)
                    .suffix("°")
                    .max_decimals(0);
                if ui
                    .add(slider)
                    .on_hover_text("How far the door is open")
                    .changed()
                {
                    changed.door = true;
                }
            });
        }
        changed.views = crate::app::view3d::views::list(ui, views);
        if values.get(ViewOption::Section) {
            ui.separator();
            section_controls(ui, values, section, bounds);
        }
        let mut together = false;
        if let Some(spread) = controls.explode.as_mut() {
            ui.separator();
            ui.strong("Pulled apart");
            ui.spacing_mut().slider_width = SLIDER_WIDTH;
            ui.add(egui::Slider::new(spread, 0.05..=1.0).show_value(false))
                .on_hover_text(
                    "How far the layers stand apart: plate, rails, ducts, devices, wires, door. Only the picture moves; the enclosure, its openings and the air maps stay put, and wire runs, Wire-it marks and EMC marks are hidden. Heat colours and the PDF show the cabinet put together.",
                );
            together = ui
                .button("Put together")
                .on_hover_text("Switch Pulled apart off.")
                .clicked();
        }
        if together {
            controls.explode = None;
        }
        if controls.reduced {
            ui.separator();
            ui.label(
                egui::RichText::new("Reduced quality")
                    .color(ui.visuals().warn_fg_color)
                    .small(),
            )
            .on_hover_text("The view stayed slow, so it draws at lower resolution while it moves.");
            if ui
                .button("Restore quality")
                .on_hover_text("Draw at full quality again (View > 3D > Restore 3D quality).")
                .clicked()
            {
                controls.restore = true;
            }
        }
        // The pane grows to what it holds when its content grows (Section on,
        // Views opened); a height the person gave it is kept otherwise.
        let h = ui.min_rect().height();
        let id = egui::Id::new("view3d_toolbar_content_h");
        let last = ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
        if h > last + 0.5 {
            crate::app::panel_dock::grow_to(ui.ctx(), "view3d_toolbar", h + TOOLBAR_CHROME);
        }
        ui.ctx().data_mut(|d| d.insert_temp(id, h));
    });
    changed
}

/// Header and margins of the pane around its rows.
const TOOLBAR_CHROME: f32 = 56.0;

/// The Section controls: a plane through the enclosure that cuts the front of
/// the picture away so the inside shows. Only the picture is cut.
fn section_controls(
    ui: &mut egui::Ui,
    values: &mut Values,
    section: &mut Option<Section>,
    bounds: &dyn Fn() -> Option<novo_view3d::Aabb>,
) {
    ui.strong("Section");
    {
        let mut on = values.get(ViewOption::Section);
        if ui
            .checkbox(&mut on, "Cut the picture with a plane")
            .on_hover_text("Hide everything on one side of a plane to see inside")
            .changed()
        {
            values.set(ViewOption::Section, on);
        }
        let Some(s) = section.as_mut() else {
            return;
        };
        ui.horizontal(|ui| {
            for (axis, name, hint) in [
                (SectionAxis::X, "X", "Across the plate"),
                (SectionAxis::Y, "Y", "Up the plate"),
                (
                    SectionAxis::Z,
                    "Z",
                    "Out of the plate: slices the depth of the enclosure",
                ),
            ] {
                ui.selectable_value(&mut s.axis, axis, name)
                    .on_hover_text(hint);
            }
            ui.checkbox(&mut s.flip, "Flip")
                .on_hover_text("Hide the other side of the plane");
        });
        // In mm along the axis when the scene is at hand.
        match bounds().filter(|b| !b.is_empty()) {
            Some(b) => {
                let (lo, hi) = s.range(&b);
                let mut mm = s.position_mm(&b);
                if ui
                    .add(
                        egui::Slider::new(&mut mm, lo..=hi)
                            .suffix(" mm")
                            .max_decimals(1),
                    )
                    .on_hover_text("Where the plane stands, in mm along the axis; type a value")
                    .changed()
                {
                    s.set_position_mm(&b, mm);
                }
            }
            None => {
                ui.add(egui::Slider::new(&mut s.at, 0.0..=1.0).show_value(false))
                    .on_hover_text("Where the plane stands");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quiet_defaults_hide_badges() {
        let c = Controls::default();
        assert!(!c.missing_data);
        assert!(!c.move_items, "a plain drag must not move parts (KC-15)");
    }

    #[test]
    fn the_door_toggles_between_closed_and_its_limit() {
        let mut c = Controls::default();
        c.toggle_door(Some(110.0));
        assert_eq!(c.door_deg, 110.0);
        c.toggle_door(Some(110.0));
        assert_eq!(c.door_deg, 0.0);
        // A half-open door closes.
        c.door_deg = 40.0;
        c.toggle_door(Some(110.0));
        assert_eq!(c.door_deg, 0.0);
    }

    #[test]
    fn no_door_means_nothing_to_open() {
        let mut c = Controls::default();
        c.toggle_door(None);
        assert_eq!(c.door_deg, 0.0);
        c.door_deg = 30.0;
        c.clamp_door(None);
        assert_eq!(c.door_deg, 0.0);
        assert_eq!(c.door_target(None), 0.0);
    }

    #[test]
    fn the_target_is_held_within_the_limit_and_closed_without_the_door_layer() {
        let mut c = Controls {
            door_deg: 150.0,
            ..Controls::default()
        };
        assert_eq!(c.door_target(Some(120.0)), 120.0);
        c.clamp_door(Some(120.0));
        assert_eq!(c.door_deg, 120.0);
        c.layers.door = false;
        assert_eq!(c.door_target(Some(120.0)), 0.0);
    }

    #[test]
    fn the_door_comes_back_shut_after_its_layer_was_off() {
        let mut c = Controls {
            door_deg: 110.0,
            ..Controls::default()
        };
        c.layers.door = false;
        c.clamp_door(Some(120.0));
        c.layers.door = true;
        c.clamp_door(Some(120.0));
        assert_eq!(c.door_deg, 0.0);
    }
}
