//! Air handling arithmetic: air density, fan power, the fan laws, filter loss, heat recovery and
//! the heater.
//!
//! Units: flow in m3/h at the supply air condition, pressure in Pa, power in kW, temperature in
//! degrees C. Dry air as an ideal gas at sea level pressure; moisture and altitude are left out.

use super::Basis;

/// Gas constant of dry air, J/(kg K).
const R_AIR: f64 = 287.05;
/// Specific heat of dry air at constant pressure, kJ/(kg K), around room temperature.
const CP_AIR: f64 = 1.006;
const ATMOSPHERE_PA: f64 = 101_325.0;
/// Air speed at the filter face that filter sections are commonly laid out for, m/s.
pub const FILTER_FACE_MS: f64 = 2.5;

/// Density of dry air at sea level pressure, kg/m3 (ideal gas law).
pub fn density(temp_c: f64) -> f64 {
    ATMOSPHERE_PA / (R_AIR * (temp_c + 273.15))
}

/// Shaft power of a fan, kW: flow times total pressure over the fan efficiency (0 to 1). Formula;
/// air is taken as incompressible, which holds below about 2000 Pa.
pub fn fan_shaft_kw(flow_m3h: f64, pressure_pa: f64, efficiency: f64) -> f64 {
    flow_m3h / 3600.0 * pressure_pa / efficiency / 1000.0
}

/// Flow, pressure and power of a fan at `ratio` times its speed (the fan laws: `n`, `n^2`, `n^3`),
/// for the same duct system. Formula.
pub fn at_speed(flow_m3h: f64, pressure_pa: f64, shaft_kw: f64, ratio: f64) -> (f64, f64, f64) {
    (
        flow_m3h * ratio,
        pressure_pa * ratio.powi(2),
        shaft_kw * ratio.powi(3),
    )
}

/// Air temperature after the heat recovery, by its temperature efficiency (0 to 1). Formula.
pub fn after_recovery_c(outdoor_c: f64, extract_c: f64, efficiency: f64) -> f64 {
    outdoor_c + efficiency * (extract_c - outdoor_c)
}

/// Heat that warms the flow from `from_c` to `to_c`, kW; 0 when it is warm enough. The flow is a
/// volume at the supply temperature `to_c`. Formula, dry air.
pub fn heating_kw(flow_m3h: f64, from_c: f64, to_c: f64) -> f64 {
    let kg_s = flow_m3h / 3600.0 * density(to_c);
    (kg_s * CP_AIR * (to_c - from_c)).max(0.0)
}

/// Filter face area for [`FILTER_FACE_MS`], m2. Estimate (a layout rule).
pub fn filter_face_m2(flow_m3h: f64) -> (f64, Basis) {
    (flow_m3h / 3600.0 / FILTER_FACE_MS, Basis::Estimate)
}

/// Specific fan power, kW per m3/s: the electric power of the fans over the larger air flow.
/// The motor efficiency is a planning value, so an estimate.
pub fn specific_fan_power(shaft_kw: f64, motor_efficiency: f64, flow_m3h: f64) -> (f64, Basis) {
    (
        shaft_kw / motor_efficiency / (flow_m3h / 3600.0),
        Basis::Estimate,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() < tol, "{a} is not {b}");
    }

    #[test]
    fn air_at_20_c_weighs_1_204_kg_per_m3() {
        near(density(20.0), 1.204, 0.001);
        near(density(0.0), 1.292, 0.001);
    }

    #[test]
    fn one_cubic_metre_per_second_at_1000_pa_and_half_efficiency_takes_2_kw() {
        near(fan_shaft_kw(3600.0, 1000.0, 0.5), 2.0, 1e-9);
    }

    #[test]
    fn fan_laws_at_80_percent_speed() {
        let (q, p, kw) = at_speed(1000.0, 1000.0, 1.0, 0.8);
        near(q, 800.0, 1e-9);
        near(p, 640.0, 1e-9);
        near(kw, 0.512, 1e-9);
    }

    #[test]
    fn heating_3000_m3h_by_30_k_takes_about_30_kw() {
        // 0.8333 m3/s x 1.204 kg/m3 x 1.006 kJ/(kg K) x 30 K = 30.28 kW
        near(heating_kw(3000.0, -10.0, 20.0), 30.28, 0.05);
        assert_eq!(heating_kw(3000.0, 25.0, 20.0), 0.0);
    }

    #[test]
    fn recovery_of_70_percent_lifts_minus_10_to_11() {
        // -10 + 0.7 x (20 - -10) = 11
        near(after_recovery_c(-10.0, 20.0, 0.7), 11.0, 1e-9);
        assert_eq!(after_recovery_c(-10.0, 20.0, 0.0), -10.0);
    }

    #[test]
    fn filter_face_and_specific_fan_power() {
        near(filter_face_m2(9000.0).0, 1.0, 1e-9);
        // 2 kW shaft at 80 % motor efficiency for 1 m3/s: 2.5 kW/(m3/s)
        near(specific_fan_power(2.0, 0.8, 3600.0).0, 2.5, 1e-9);
    }
}
