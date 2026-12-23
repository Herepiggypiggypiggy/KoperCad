//! Properties of liquid water for pump sizing (planning values, estimate).

/// Density in kg/m3 for 0 to 100 degrees C: Kell's formula (Kell 1975), accurate to about 0.01 %.
pub fn density(temp_c: f64) -> f64 {
    let t = temp_c.clamp(0.0, 100.0);
    (999.83952 + 16.945176 * t - 7.9870401e-3 * t.powi(2) - 46.170461e-6 * t.powi(3)
        + 105.56302e-9 * t.powi(4)
        - 280.54253e-12 * t.powi(5))
        / (1.0 + 16.879850e-3 * t)
}

/// Saturation (vapour) pressure in kPa: Antoine equation for 1 to 100 degrees C, within 1 % of
/// the steam tables.
pub fn vapour_pressure_kpa(temp_c: f64) -> f64 {
    let t = temp_c.clamp(1.0, 100.0);
    // log10(P in mmHg) = A - B / (C + T)
    let mmhg = 10f64.powf(8.07131 - 1730.63 / (233.426 + t));
    mmhg * 0.133_322_4
}

/// Kinematic viscosity in m2/s: the Vogel-type fit of Kestin et al., within 2 % from 5 to 80 C.
pub fn kinematic_viscosity(temp_c: f64) -> f64 {
    let t = temp_c.clamp(0.0, 100.0);
    let mu = 2.414e-5 * 10f64.powf(247.8 / (t + 273.15 - 140.0)); // Pa s
    mu / density(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, rel: f64) -> bool {
        ((a - b) / b).abs() <= rel
    }

    #[test]
    fn density_matches_tables() {
        assert!(near(density(4.0), 999.97, 1e-4));
        assert!(near(density(20.0), 998.21, 1e-4));
        assert!(near(density(60.0), 983.2, 1e-3));
    }

    #[test]
    fn vapour_pressure_matches_steam_tables() {
        // 20 C: 2.339 kPa, 60 C: 19.95 kPa, 100 C: 101.3 kPa.
        assert!(near(vapour_pressure_kpa(20.0), 2.339, 0.01));
        assert!(near(vapour_pressure_kpa(60.0), 19.95, 0.01));
        assert!(near(vapour_pressure_kpa(100.0), 101.3, 0.01));
    }

    #[test]
    fn viscosity_matches_tables() {
        // 20 C: 1.004e-6 m2/s, 60 C: 0.478e-6 m2/s.
        assert!(near(kinematic_viscosity(20.0), 1.004e-6, 0.02));
        assert!(near(kinematic_viscosity(60.0), 0.478e-6, 0.02));
    }
}
