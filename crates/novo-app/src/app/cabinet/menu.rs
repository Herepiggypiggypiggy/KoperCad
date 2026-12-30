//! The right-click menu of the Cabinet plate: what is under the pointer
//! decides the rows. A device offers rotate and take off the plate, a rail
//! or duct offers delete, and empty plate offers the plate-wide actions
//! (Place all, Rails and ducts, Route all, Size enclosure, Heat, Table, 3D).
//! Every row runs a registered command, so the menu is a second way to the
//! same actions as the toolbar and the command field.
//!
//! Where the user finds it: right-click on the plate in the Cabinet.

use eframe::egui;

/// What the click landed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Target {
    Device(u64),
    Rail(u64),
    Plate,
}

/// Which canvas the menu belongs to; the rows differ ("Show in 3D" is for the
/// plate, "Show in Cabinet" for the 3D view).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Face {
    Plate,
    View3d,
}

/// The open menu.
#[derive(Debug, Clone, Copy)]
pub(in crate::app) struct PlateMenu {
    pub face: Face,
    pub target: Target,
    pub anchor: egui::Pos2,
    /// Opened this frame, so the click that opened it does not close it.
    opened: bool,
}

impl PlateMenu {
    pub(in crate::app) fn new(face: Face, target: Target, anchor: egui::Pos2) -> Self {
        Self {
            face,
            target,
            anchor,
            opened: true,
        }
    }
}

/// `(label, command id)` rows for a target, `None` for a separator.
pub(in crate::app) fn rows(
    face: Face,
    target: Target,
) -> Vec<Option<(&'static str, &'static str)>> {
    if face == Face::View3d {
        return match target {
            Target::Device(_) => vec![
                Some(("Rotate", "edit.rotate")),
                Some(("Duplicate", "view.3d_duplicate")),
                Some(("Take off the plate", "edit.delete")),
                None,
                Some(("Measure distance", "view.3d_measure")),
                Some(("Hide", "view.3d_hide")),
                Some(("Isolate", "view.3d_isolate")),
                Some(("Zoom to selection", "view.fit")),
                None,
                Some(("Show in Cabinet", "nav.show_cabinet")),
                Some(("Show in schematic", "nav.show_schematic")),
            ],
            Target::Rail(_) => vec![
                Some(("Delete", "edit.delete")),
                None,
                Some(("Hide", "view.3d_hide")),
                Some(("Isolate", "view.3d_isolate")),
                None,
                Some(("Rails and ducts…", "cabinet.rails")),
            ],
            Target::Plate => vec![
                Some(("Place a device…", "view.3d_place")),
                None,
                Some(("Zoom to fit", "view.fit")),
                Some(("Isometric", "view.iso")),
                Some(("Front", "view.front")),
                Some(("Top", "view.top")),
                None,
                Some(("Measure distance", "view.3d_measure")),
                Some(("Section plane on or off", "view.3d_section")),
                Some(("Select all devices", "view.3d_select_devices")),
                Some(("Select all rails", "view.3d_select_rails")),
                Some(("Select all ducts", "view.3d_select_ducts")),
                Some(("Show all hidden", "view.3d_show_all")),
                None,
                Some(("Door open or closed", "view.3d_door")),
                Some(("Enclosure on or off", "view.3d_shell")),
                Some(("Wires on or off", "view.3d_wires")),
                Some(("Slotted ducts on or off", "view.3d_slotted_ducts")),
                Some(("Shadows on or off", "view.3d_shadows")),
                Some(("Metal finish on or off", "view.3d_finish")),
                Some(("Ambient occlusion on or off", "view.3d_ssao")),
                Some(("Dimensions on or off", "view.3d_dimensions")),
                Some(("Restore 3D quality", "view.3d_quality")),
                None,
                Some(("Simulate heat", "heat.simulate")),
                Some(("Show in Cabinet", "view.cabinet")),
            ],
        };
    }
    match target {
        Target::Device(_) => vec![
            Some(("Rotate", "edit.rotate")),
            Some(("Take off the plate", "edit.delete")),
            None,
            Some(("Show in 3D", "nav.show_3d")),
            Some(("Show in schematic", "nav.show_schematic")),
        ],
        Target::Rail(_) => vec![
            Some(("Delete", "edit.delete")),
            None,
            Some(("Rails and ducts…", "cabinet.rails")),
        ],
        Target::Plate => vec![
            Some(("Place all", "cabinet.place-all")),
            Some(("Auto-reconfigure", "cabinet.arrange_all")),
            Some(("Autoplace on rail", "cabinet.arrange_onto_rail")),
            Some(("Autogroup", "cabinet.arrange_group")),
            Some(("Autogroup by wiring", "cabinet.arrange_group_wiring")),
            Some(("Autogroup by heat", "cabinet.arrange_group_heat")),
            Some(("Autogroup by wiring and heat", "cabinet.arrange_group_both")),
            Some(("Close up gaps", "cabinet.arrange_tight")),
            Some(("Even gaps", "cabinet.arrange_even")),
            Some(("Rails and ducts…", "cabinet.rails")),
            Some(("Auto rails", "cabinet.arrange_rails")),
            Some(("Auto ducts", "cabinet.arrange_ducts")),
            Some(("Route all wires", "cabinet.routes")),
            Some(("Size the enclosure…", "cabinet.size-enclosure")),
            None,
            Some(("Simulate heat", "heat.simulate")),
            Some(("Cooling advice…", "heat.cooling_advice")),
            Some(("Cooling what-if…", "heat.cooling_whatif")),
            Some(("Suggest a cooler layout", "heat.cooler_layout")),
            Some(("Compare layouts…", "cabinet.layouts")),
            Some(("Table   Ctrl+T", "view.cabinet_table")),
            Some(("Show in 3D", "view.3d")),
            Some(("Zoom to fit", "view.fit")),
        ],
    }
}

/// The key shown beside a row: the keymap's first chord, else the action's
/// own shortcut.
fn key_of(
    ctx: &egui::Context,
    keymap: &novo_workflow::keymap::Keymap,
    command: &str,
) -> Option<String> {
    keymap.shortcut_text(command).or_else(|| {
        crate::actions::Action::from_id(command)
            .and_then(crate::actions::Action::shortcut)
            .map(|s| ctx.format_shortcut(&s))
    })
}

/// Draws the menu; returns the command picked, if any. Closes `menu` on a
/// pick, a click elsewhere or Escape.
pub(in crate::app) fn show(
    ctx: &egui::Context,
    menu: &mut Option<PlateMenu>,
    keymap: &novo_workflow::keymap::Keymap,
) -> Option<&'static str> {
    let open = (*menu)?;
    let mut picked = None;
    let area = egui::Area::new(egui::Id::new("cabinet_plate_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(open.anchor)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(190.0);
                for row in rows(open.face, open.target) {
                    match row {
                        Some((label, command)) => {
                            let mut button = egui::Button::new(label);
                            if let Some(keys) = key_of(ui.ctx(), keymap, command) {
                                button = button.shortcut_text(keys);
                            }
                            if ui.add(button).clicked() {
                                picked = Some(command);
                            }
                        }
                        None => {
                            ui.separator();
                        }
                    }
                }
            });
        });
    let outside =
        !open.opened && ctx.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer();
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if picked.is_some() || outside || escape {
        *menu = None;
    } else if let Some(m) = menu {
        m.opened = false;
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_keys_come_from_the_keymap_not_the_label() {
        let ctx = egui::Context::default();
        let keymap = novo_workflow::keymap::Keymap::default();
        for face in [Face::Plate, Face::View3d] {
            for target in [Target::Device(1), Target::Rail(1), Target::Plate] {
                for (label, _) in rows(face, target).into_iter().flatten() {
                    assert!(!label.contains("   "), "{label} has a typed key");
                }
            }
        }
        for command in ["edit.rotate", "edit.delete", "cabinet.rails", "view.fit"] {
            assert!(key_of(&ctx, &keymap, command).is_some(), "{command}");
        }
        assert_eq!(key_of(&ctx, &keymap, "cabinet.arrange_tight"), None);
    }

    #[test]
    fn every_row_runs_a_registered_command() {
        for (face, target) in [Face::Plate, Face::View3d]
            .into_iter()
            .flat_map(|f| [Target::Device(1), Target::Rail(1), Target::Plate].map(|t| (f, t)))
        {
            for (_, command) in rows(face, target).into_iter().flatten() {
                assert!(
                    novo_workflow::commands::is_known(command),
                    "{command} is not a command"
                );
                assert!(
                    crate::app::workbench::app_runs(command),
                    "{command} does not run yet"
                );
            }
        }
    }
}
