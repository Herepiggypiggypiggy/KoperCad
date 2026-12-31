//! The card of the selected busbar in the Rails and ducts pane: material,
//! bars per phase set, their spacing, current and the two annex K table values.

use super::rails::RailAsk;
use crate::app::heat::busbars as bus;
use eframe::egui;
use novo_core::{Project, Rail, RailId, RailKind, Value};

/// A number box that commits when the edit ends. `None` is no change.
fn number(ui: &mut egui::Ui, label: &str, v: f64, max: f64, unit: &str) -> Option<f64> {
    let mut x = v;
    ui.label(label);
    let r = ui.add(
        novo_theme::kit::NumberField::new(&mut x)
            .range(0.0..=max)
            .unit(unit)
            .step(1.0),
    );
    let done =
        r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged() && !r.has_focus());
    done.then_some(x).filter(|n| *n != v)
}

/// What the user changed on the selected busbar, if anything.
pub(in crate::app) fn card(
    ui: &mut egui::Ui,
    project: &Project,
    selected: Option<u64>,
) -> Option<RailAsk> {
    let id = selected?;
    let r = project.get::<Rail>(RailId::from(id))?;
    if r.kind != RailKind::Busbar {
        return None;
    }
    let mut ask = None;
    let aluminium = bus::material_of(r) == novo_thermal::busbar::Material::ALUMINIUM;
    ui.horizontal_wrapped(|ui| {
        ui.label("Material");
        let mut alu = aluminium;
        if ui.selectable_label(!alu, "Copper").clicked() {
            alu = false;
        }
        if ui.selectable_label(alu, "Aluminium").clicked() {
            alu = true;
        }
        if alu != aluminium {
            ask = Some(RailAsk::BusbarProp(
                id,
                bus::MATERIAL,
                Some(Value::Text(if alu { "aluminium" } else { "copper" }.into())),
            ));
        }
        if let Some(n) = number(ui, "Bars", f64::from(bus::bars_of(r)), 4.0, "") {
            ask = Some(RailAsk::BusbarProp(
                id,
                bus::BARS,
                Some(Value::Int(n.round().clamp(1.0, 4.0) as i64)),
            ));
        }
        for (label, key, current, max, unit) in [
            (
                "Phase spacing",
                bus::PHASE_SPACING,
                bus::phase_spacing_of(r),
                1000.0,
                " mm",
            ),
            ("Current", bus::CURRENT_A, bus::current_of(r), 10000.0, " A"),
            ("k3", bus::K3, prop(r, bus::K3), 3.0, ""),
            (
                "Table current",
                bus::TABLE_A,
                prop(r, bus::TABLE_A),
                10000.0,
                " A",
            ),
        ] {
            if let Some(n) = number(ui, label, current.unwrap_or(0.0), max, unit) {
                ask = Some(RailAsk::BusbarProp(
                    id,
                    key,
                    (n > 0.0).then_some(Value::Float(n)),
                ));
            }
        }
        let mut face = bus::face_horizontal(r);
        if ui.checkbox(&mut face, "Large face horizontal").changed() {
            ask = Some(RailAsk::BusbarProp(
                id,
                bus::FACE_HORIZONTAL,
                face.then_some(Value::Bool(true)),
            ));
        }
    });
    ask
}

fn prop(r: &Rail, key: &str) -> Option<f64> {
    match r.properties.get(key) {
        Some(Value::Float(f)) if f.is_finite() && *f > 0.0 => Some(*f),
        _ => None,
    }
}
