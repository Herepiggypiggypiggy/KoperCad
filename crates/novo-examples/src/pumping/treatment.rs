//! Water treatment arithmetic: a pressure sand filter with backwash, chemical dosing and the
//! contact time of a UV reactor.
//!
//! Units: flow in m3/h, rates (flow over filter area) in m/h, dose in mg/l (g/m3), solution
//! strength in g/l of active substance, dosing in l/h, volumes in m3 or l as named.

use super::Basis;

/// Filter area in m2 for a filtration rate in m/h. Formula on the chosen rate.
pub fn filter_area_m2(flow_m3h: f64, rate_mh: f64) -> f64 {
    flow_m3h / rate_mh
}

/// Diameter of one round filter vessel with that area, m. Formula.
pub fn vessel_diameter_m(area_m2: f64) -> f64 {
    (4.0 * area_m2 / std::f64::consts::PI).sqrt()
}

/// Backwash flow in m3/h for the area and an upward rate in m/h. Formula on the chosen rate.
pub fn backwash_flow_m3h(area_m2: f64, rate_mh: f64) -> f64 {
    area_m2 * rate_mh
}

/// Water one backwash sends to the drain, m3: backwash at its flow, then rinse at the filter flow.
pub fn backwash_volume_m3(
    backwash_m3h: f64,
    backwash_min: f64,
    rinse_m3h: f64,
    rinse_min: f64,
) -> f64 {
    (backwash_m3h * backwash_min + rinse_m3h * rinse_min) / 60.0
}

/// Dosing pump delivery in l/h: flow (m3/h) times dose (g/m3) over the solution strength (g/l).
/// Formula.
pub fn dosing_lph(flow_m3h: f64, dose_mg_l: f64, solution_g_l: f64) -> f64 {
    flow_m3h * dose_mg_l / solution_g_l
}

/// Mean time the water spends in a UV chamber, s: volume over flow. The dose itself depends on the
/// lamp, the water's transmittance and the flow pattern, so it is the maker's validated figure and
/// is not calculated here. Estimate (plug flow).
pub fn uv_contact_s(chamber_l: f64, flow_m3h: f64) -> (f64, Basis) {
    (chamber_l / 1000.0 / flow_m3h * 3600.0, Basis::Estimate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() < tol, "{a} is not {b}");
    }

    #[test]
    fn twenty_cubic_metres_an_hour_at_10_m_an_hour_need_2_m2() {
        near(filter_area_m2(20.0, 10.0), 2.0, 1e-9);
        // A circle of 2 m2 has a diameter of 1.596 m.
        near(vessel_diameter_m(2.0), 1.596, 0.001);
        near(backwash_flow_m3h(2.0, 40.0), 80.0, 1e-9);
    }

    #[test]
    fn three_minutes_backwash_and_two_minutes_rinse() {
        // 80 x 3 / 60 = 4.0 m3 and 20 x 2 / 60 = 0.667 m3
        near(backwash_volume_m3(80.0, 3.0, 20.0, 2.0), 4.667, 0.001);
    }

    #[test]
    fn dosing_two_mg_per_litre_from_a_ten_gram_solution() {
        // 20 m3/h x 2 g/m3 = 40 g/h; at 10 g/l that is 4 l/h
        near(dosing_lph(20.0, 2.0, 10.0), 4.0, 1e-9);
    }

    #[test]
    fn a_20_litre_chamber_holds_the_water_for_3_6_seconds() {
        near(uv_contact_s(20.0, 20.0).0, 3.6, 1e-9);
    }
}
