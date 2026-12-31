//! The process and pumping kit's ventilation unit and water treatment configurators: the wizard's
//! answers become a project through `novo_examples::lineup`. What the program cannot draw is
//! refused in plain words and nothing is created.

use novo_examples::lineup::{
    Dosing, DosingStationInput, Heater, VentilationInput, WaterTreatmentInput, dosing_station,
    ventilation_unit, water_treatment,
};
use serde_json::Value;

use super::super::{Level, NovoApp};

/// The ventilation configurator's input from the answers `get` gives.
pub(in crate::app) fn ventilation_input(get: &dyn Fn(&str) -> Value) -> VentilationInput {
    let num = |key: &str, d: f64| get(key).as_f64().unwrap_or(d);
    let d = VentilationInput::default();
    VentilationInput {
        flow_m3h: num("flow_m3h", d.flow_m3h),
        extract_share: num("extract_share", d.extract_share),
        external_pa: num("external_pa", d.external_pa),
        internal_pa: num("internal_pa", d.internal_pa),
        filter_final_pa: num("filter_final_pa", d.filter_final_pa),
        fan_efficiency: num("fan_efficiency", d.fan_efficiency),
        vfd: get("drive").as_str() != Some("dol"),
        outdoor_c: num("outdoor_c", d.outdoor_c),
        supply_c: num("supply_c", d.supply_c),
        extract_c: num("extract_c", d.extract_c),
        recovery: num("recovery", d.recovery),
        heater: match get("heater").as_str() {
            Some("none") => Heater::None,
            Some("electric") => Heater::Electric {
                stages: get("heater_stages").as_u64().unwrap_or(2) as usize,
            },
            _ => Heater::WaterCoil,
        },
        cable_m: num("cable_m", d.cable_m),
        short_circuit_ka: num("short_circuit_ka", d.short_circuit_ka),
        ..d
    }
}

/// The water treatment configurator's input from the answers `get` gives.
pub(in crate::app) fn water_treatment_input(get: &dyn Fn(&str) -> Value) -> WaterTreatmentInput {
    let num = |key: &str, d: f64| get(key).as_f64().unwrap_or(d);
    let d = WaterTreatmentInput::default();
    let dosing = [
        ("dose_1_mg_l", "solution_1_g_l"),
        ("dose_2_mg_l", "solution_2_g_l"),
    ]
    .iter()
    .take(get("dosing_pumps").as_u64().unwrap_or(2) as usize)
    .map(|(dose, solution)| Dosing {
        dose_mg_l: num(dose, 2.0),
        solution_g_l: num(solution, 10.0),
    })
    .collect();
    WaterTreatmentInput {
        flow_m3h: num("flow_m3h", d.flow_m3h),
        filter_rate_mh: num("filter_rate_mh", d.filter_rate_mh),
        backwash_rate_mh: num("backwash_rate_mh", d.backwash_rate_mh),
        backwash_min: num("backwash_min", d.backwash_min),
        rinse_min: num("rinse_min", d.rinse_min),
        backwash_head_m: num("backwash_head_m", d.backwash_head_m),
        efficiency: num("efficiency", d.efficiency),
        dosing,
        uv: get("uv")
            .as_bool()
            .unwrap_or(true)
            .then(|| (num("uv_kw", 0.5), num("uv_volume_l", 20.0))),
        cable_m: num("cable_m", d.cable_m),
        short_circuit_ka: num("short_circuit_ka", d.short_circuit_ka),
        ..d
    }
}

/// The dosing station configurator's input from the answers `get` gives.
pub(in crate::app) fn dosing_station_input(get: &dyn Fn(&str) -> Value) -> DosingStationInput {
    let num = |key: &str, d: f64| get(key).as_f64().unwrap_or(d);
    let d = DosingStationInput::default();
    DosingStationInput {
        flow_m3h: num("flow_m3h", d.flow_m3h),
        dose_mg_l: num("dose_mg_l", d.dose_mg_l),
        solution_g_l: num("solution_g_l", d.solution_g_l),
        standby: get("standby").as_bool().unwrap_or(d.standby),
        proportional: get("proportional").as_bool().unwrap_or(d.proportional),
        tank_days: num("tank_days", d.tank_days),
        contact_min: num("contact_min", d.contact_min),
        cells: match get("baffles").as_str() {
            Some("none") => 1,
            Some("many") => 10,
            Some("pipe") => 30,
            _ => d.cells,
        },
        demand_mg_l: num("demand_mg_l", d.demand_mg_l),
        decay_per_h: num("decay_per_h", d.decay_per_h),
        min_residual_mg_l: num("min_residual_mg_l", d.min_residual_mg_l),
        cable_m: num("cable_m", d.cable_m),
        short_circuit_ka: num("short_circuit_ka", d.short_circuit_ka),
        ..d
    }
}

impl NovoApp {
    pub(in crate::app) fn new_dosing_station(&mut self, input: &DosingStationInput) {
        match dosing_station(input) {
            Ok(got) => self.open_configured(
                "dosing station",
                "dosing",
                &input.name,
                &got.texts,
                got.report.to_pairs(),
                got.report.notes,
            ),
            Err(e) => self.message(
                Level::Error,
                format!("The dosing station could not be made: {e}"),
            ),
        }
    }

    pub(in crate::app) fn new_ventilation_unit(&mut self, input: &VentilationInput) {
        match ventilation_unit(input) {
            Ok(got) => self.open_configured(
                "ventilation unit",
                "ventilation",
                &input.name,
                &got.texts,
                got.report.to_pairs(),
                got.report.notes,
            ),
            Err(e) => self.message(
                Level::Error,
                format!("The ventilation unit could not be made: {e}"),
            ),
        }
    }

    pub(in crate::app) fn new_water_treatment(&mut self, input: &WaterTreatmentInput) {
        match water_treatment(input) {
            Ok(got) => self.open_configured(
                "water treatment",
                "treatment",
                &input.name,
                &got.texts,
                got.report.to_pairs(),
                got.report.notes,
            ),
            Err(e) => self.message(
                Level::Error,
                format!("The water treatment could not be made: {e}"),
            ),
        }
    }
}
