//! IO-Link port check: cable length and cross section, supply current and the voltage left at each
//! device. The bus line check does segments and addresses; this does the port's electrics.
//!
//! The port cable limits (20 m, 0.34 mm2 or more) and the 200 mA a class A port gives at least are
//! read from the IO-Link system description. The device's lowest voltage is an estimate unless
//! entered.

use super::{Level, ohm_per_km};
use crate::lineup::LineupError;

pub const IOLINK_SOURCE: &str = "https://io-link.com/fileadmin/user_upload/Downloads/About_IO-Link/IO-Link_System_Description_eng_2018.pdf";
const MAX_M: f64 = 20.0;
const MIN_MM2: f64 = 0.34;
const CLASS_A_MA: f64 = 200.0;
/// Planning figure for the lowest voltage a device works on.
pub const IOLINK_MIN_V: f64 = 18.0;

/// One device on its own master port.
#[derive(Debug, Clone, PartialEq)]
pub struct IoLinkPort {
    pub name: String,
    pub cable_m: f64,
    pub mm2: f64,
    /// Current the device draws from the port, in mA.
    pub current_ma: f64,
    /// Lowest voltage the device works on, from its data sheet.
    pub min_v: Option<f64>,
    /// A class B port has a second, isolated supply.
    pub class_b: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PortResult {
    pub name: String,
    pub drop_v: f64,
    pub device_v: f64,
    pub checks: Vec<(Level, String)>,
}

impl PortResult {
    pub fn worst(&self) -> Level {
        self.checks.iter().map(|c| c.0).max().unwrap_or(Level::Ok)
    }
}

/// Copper resistance of one core in ohm per km, also for the thin sensor cable.
fn core_ohm_per_km(mm2: f64) -> Option<f64> {
    if (mm2 - 0.34).abs() < 1e-9 {
        // Planning figure (estimate) for a 0.34 mm2 sensor cable.
        Some(57.0)
    } else {
        ohm_per_km(mm2)
    }
}

/// Every port against the limits, fed from `supply_v` that may be `tolerance_pct` low.
pub fn check_ports(
    ports: &[IoLinkPort],
    supply_v: f64,
    tolerance_pct: f64,
) -> Result<Vec<PortResult>, LineupError> {
    if ports.is_empty() {
        return Err(LineupError("add at least one device".into()));
    }
    let u_min = supply_v * (1.0 - tolerance_pct / 100.0);
    ports
        .iter()
        .map(|p| {
            if !(0.0..=1000.0).contains(&p.cable_m) || !(0.0..=10_000.0).contains(&p.current_ma) {
                return Err(LineupError(format!(
                    "{}: the length or current is out of range",
                    p.name
                )));
            }
            let ohm = core_ohm_per_km(p.mm2).ok_or_else(|| {
                LineupError(format!(
                    "{}: use 0.34, 0.5, 0.75, 1, 1.5 or 2.5 mm2",
                    p.name
                ))
            })?;
            let drop_v = 2.0 * ohm / 1000.0 * p.cable_m * p.current_ma / 1000.0;
            let device_v = u_min - drop_v;
            let mut checks = Vec::new();
            checks.push((
                if p.cable_m > MAX_M {
                    Level::Fail
                } else {
                    Level::Ok
                },
                format!("cable {} m of at most {MAX_M} m", p.cable_m),
            ));
            if p.mm2 < MIN_MM2 {
                checks.push((
                    Level::Fail,
                    format!("cross section below {MIN_MM2} mm2"),
                ));
            }
            if p.current_ma > CLASS_A_MA && !p.class_b {
                checks.push((
                    Level::Warn,
                    format!(
                        "{} mA is more than the {CLASS_A_MA} mA a class A port gives at least: check the master's data sheet or use class B",
                        p.current_ma
                    ),
                ));
            }
            let min = p.min_v.unwrap_or(IOLINK_MIN_V);
            let source = if p.min_v.is_some() {
                ""
            } else {
                " (estimate)"
            };
            checks.push((
                if device_v < min {
                    Level::Fail
                } else {
                    Level::Ok
                },
                format!("{device_v:.2} V at the device, needs {min:.1} V{source}"),
            ));
            Ok(PortResult {
                name: p.name.clone(),
                drop_v,
                device_v,
                checks,
            })
        })
        .collect()
}

/// The check as text.
pub fn ports_report(results: &[PortResult]) -> String {
    let bad = results.iter().filter(|r| r.worst() == Level::Fail).count();
    let warn = results.iter().filter(|r| r.worst() == Level::Warn).count();
    let mut out = format!(
        "IO-Link ports: {} devices, {bad} not OK, {warn} to check\n",
        results.len()
    );
    for r in results {
        out.push_str(&format!(
            "\n{}: {:.3} V lost in the cable\n",
            r.name, r.drop_v
        ));
        for (level, text) in &r.checks {
            let word = match level {
                Level::Ok => "ok",
                Level::Warn => "check",
                Level::Fail => "NOT OK",
            };
            out.push_str(&format!("  [{word}] {text}\n"));
        }
    }
    out.push_str(&format!(
        "\nPlanning calculation. Port limits: {IOLINK_SOURCE}\n"
    ));
    out
}
