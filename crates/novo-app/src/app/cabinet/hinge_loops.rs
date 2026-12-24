//! Hinge loops (Entries tab): the wiring openings from the plate to the door, each with the
//! wire classes it carries. A wire takes the loop that states its class; a loop that states
//! none takes the rest.

use eframe::egui;
use novo_core::{Project, StructureId};
use novo_emc::EmcClass;
use novo_layout::openings::Opening;
use novo_layout::surfaces::MAIN_PLATE;

use crate::app::cabinet::Ask;

/// The classes a loop can be given.
const CLASSES: [EmcClass; 6] = [
    EmcClass::Motor,
    EmcClass::Power,
    EmcClass::Control,
    EmcClass::Analog,
    EmcClass::Fieldbus,
    EmcClass::Safety,
];

/// The pass-throughs from the plate to the door.
pub(in crate::app) fn door_loops(project: &Project, structure: StructureId) -> Vec<Opening> {
    novo_layout::model::load(project, structure)
        .map(|l| {
            l.openings
                .into_iter()
                .filter(|o| {
                    o.surface == MAIN_PLATE && o.exit.as_ref().is_some_and(|e| e.surface == "door")
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Whether a device of the plate stands on the door.
pub(in crate::app) fn has_door_devices(project: &Project, structure: StructureId) -> bool {
    novo_layout::model::load(project, structure)
        .is_some_and(|l| l.off_plate.values().any(|s| s == "door"))
}

/// The section under the entries. Nothing is shown for a door with no devices and no loop.
pub(in crate::app) fn section(
    ui: &mut egui::Ui,
    loops: &[Opening],
    door_devices: bool,
    structure: StructureId,
) -> Option<Ask> {
    if loops.is_empty() && !door_devices {
        return None;
    }
    let mut ask = None;
    ui.add_space(8.0);
    ui.separator();
    ui.strong("Hinge loops").on_hover_text(
        "The ways from the plate to the door. A wire takes the loop ticked for its class; a loop with nothing ticked takes the rest.",
    );
    if loops.is_empty() {
        ui.weak("The door has devices and no way across yet");
        if ui.button("Add a hinge loop").clicked() {
            ask = Some(Ask::HingeLoopAdd(structure, EmcClass::Control));
        }
        return ask;
    }
    for o in loops {
        ui.label(&o.name);
        ui.horizontal_wrapped(|ui| {
            for class in CLASSES {
                let mut on = o.carries.iter().any(|w| w == class.id());
                if ui.checkbox(&mut on, class.label()).changed() {
                    let mut now = o.clone();
                    now.carries.retain(|w| w != class.id());
                    if on {
                        now.carries.push(class.id().to_owned());
                    }
                    ask = Some(Ask::HingeLoopSet(structure, now));
                }
            }
        });
        if loops.len() > 1
            && ui
                .small_button("Remove")
                .on_hover_text("Its wires go back to the other loops")
                .clicked()
        {
            ask = Some(Ask::HingeLoopRemove(structure, o.name.clone()));
        }
    }
    ui.menu_button("Add a hinge loop for...", |ui| {
        for class in CLASSES {
            if ui.button(class.label()).clicked() {
                ask = Some(Ask::HingeLoopAdd(structure, class));
                ui.close();
            }
        }
    });
    ask
}
