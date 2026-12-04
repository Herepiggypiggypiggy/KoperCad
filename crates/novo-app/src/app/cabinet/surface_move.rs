//! Putting a placed device on another surface of the cabinet (the door, a
//! wall, an extra plate) from the Cabinet inspector's Placement section. The
//! choice is the `surface` property of the device's placement; the plate is
//! the default and clears it. The position stays as it is, read on the new
//! surface from its own corner. Reach it: Cabinet, select a device, Inspector,
//! Placement, "On surface".

use eframe::egui;
use novo_core::{AnyId, DeviceId, StructureId, Value};
use novo_layout::site::{SITE_KEY, Site};
use novo_layout::surfaces::{MAIN_PLATE, SURFACE_PROPERTY};

use crate::app::cabinet::inspector::{DeviceFacts, Facts};
use crate::app::cabinet::surfaces::SurfaceSummary;

/// The surfaces a device can be put on, and the one it is on.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct SurfaceChoice {
    pub current: String,
    pub names: Vec<String>,
}

/// Adds the choice to the devices in `facts`; a cabinet with only its plate
/// has nothing to choose.
pub(in crate::app) fn annotate(facts: &mut Facts, summary: Option<&SurfaceSummary>) {
    let (Facts::Devices(devices), Some(summary)) = (facts, summary) else {
        return;
    };
    if summary.rows.len() < 2 {
        return;
    }
    let names: Vec<String> = summary.rows.iter().map(|r| r.name.clone()).collect();
    for d in devices.iter_mut() {
        let current = summary
            .assigned
            .get(&d.id)
            .cloned()
            .unwrap_or_else(|| MAIN_PLATE.to_owned());
        d.surface = Some(SurfaceChoice {
            current,
            names: names.clone(),
        });
    }
}

/// Drops the candidates already mounted on another surface: they are placed,
/// so the plate view must not list them as unplaced or plan them a spot.
pub(in crate::app) fn keep_plate_candidates(
    cands: &mut Vec<novo_layout::plan::Candidate>,
    summary: &SurfaceSummary,
) {
    cands.retain(|c| {
        summary
            .assigned
            .get(&c.id)
            .is_none_or(|name| name.as_str() == MAIN_PLATE)
    });
}

/// The "On surface" row; returns the surface picked.
pub(in crate::app) fn show(ui: &mut egui::Ui, d: &DeviceFacts) -> Option<String> {
    let choice = d.surface.as_ref()?;
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.label("On surface");
        egui::ComboBox::from_id_salt(("cabinet_device_surface", d.id))
            .selected_text(&choice.current)
            .show_ui(ui, |ui| {
                for name in &choice.names {
                    if ui.selectable_label(*name == choice.current, name).clicked()
                        && *name != choice.current
                    {
                        picked = Some(name.clone());
                    }
                }
            })
            .response
            .on_hover_text(
                "Mount this device on the plate, the door, a wall or an extra plate. \
                 The position is kept and read from the corner of the new surface.",
            );
    });
    picked
}

/// The "Mounted" row: in the cabinet, on the door or in the field. Returns
/// the site picked.
pub(in crate::app) fn show_site(ui: &mut egui::Ui, d: &DeviceFacts) -> Option<Site> {
    let current = match d.surface.as_ref() {
        Some(s) if s.current.starts_with("door") => Site::Door,
        _ => d.site,
    };
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.label("Mounted");
        egui::ComboBox::from_id_salt(("cabinet_device_site", d.id))
            .selected_text(current.label())
            .show_ui(ui, |ui| {
                for site in [Site::Plate, Site::Door, Site::Field] {
                    if ui.selectable_label(site == current, site.label()).clicked()
                        && site != current
                    {
                        picked = Some(site);
                    }
                }
            })
            .response
            .on_hover_text(
                "Where this device is mounted. Only devices in the cabinet take room on the \
                 plate; motors and valves are in the field by default, push buttons and lamps \
                 go on the door. In the field takes the device off the plate.",
            );
    });
    picked
}

/// Writes the mounting site of `device`; the field also takes it off the
/// plate, since it is not in the cabinet.
pub(in crate::app) fn set_site(
    tx: &mut novo_core::Tx<'_>,
    device: u64,
    site: Site,
) -> novo_core::Result<()> {
    tx.set_property(
        AnyId::Device(DeviceId::from(device)),
        SITE_KEY,
        Some(Value::Text(site.as_str().to_owned())),
    )?;
    if site == Site::Field {
        novo_layout::model::unplace_device(tx, device)?;
    }
    Ok(())
}

/// Writes the surface of `device`'s placement in `structure`; the plate clears
/// the property. Errors name what is missing.
pub(in crate::app) fn set(
    tx: &mut novo_core::Tx<'_>,
    structure: StructureId,
    device: u64,
    surface: &str,
) -> novo_core::Result<()> {
    let id = tx
        .project()
        .all::<novo_core::CabinetPlacement>()
        .find(|p| p.structure == structure && p.device == DeviceId::from(device))
        .map(|p| p.id)
        .ok_or_else(|| novo_core::ModelError::Format("that device is not placed".into()))?;
    let value = (surface != MAIN_PLATE).then(|| Value::Text(surface.to_owned()));
    tx.set_property(AnyId::CabinetPlacement(id), SURFACE_PROPERTY, value)
}

/// The surface `device` is on, for tests and messages.
#[cfg(test)]
pub(in crate::app) fn surface_of(
    project: &novo_core::Project,
    structure: StructureId,
    device: u64,
) -> String {
    project
        .all::<novo_core::CabinetPlacement>()
        .find(|p| p.structure == structure && p.device == DeviceId::from(device))
        .and_then(|p| match p.properties.get(SURFACE_PROPERTY) {
            Some(Value::Text(t)) => Some(t.clone()),
            _ => None,
        })
        .unwrap_or_else(|| MAIN_PLATE.to_owned())
}
