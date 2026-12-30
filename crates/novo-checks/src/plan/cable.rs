//! The cable of each circuit on a floor plan: its size and breaker rating,
//! the voltage drop over the drawn length, and how much of each size to order.

use std::collections::BTreeMap;

use novo_core::{DeviceId, Endpoint, Project, Result, Tx, Value, Wire};

use super::route::Run;
use crate::calc::drop::{DEFAULT_LIMIT_PERCENT, Run as Drop, Supply};

/// The breaker's property: cross-section of the circuit's cable, mm².
pub const KEY_SECTION: &str = "circuit_mm2";
/// The breaker's rating, the property the other checks read too.
pub const KEY_RATED: &str = "rated_current_a";
/// The sizes and ratings offered; any other value can be typed on the breaker.
pub const SECTIONS_MM2: [f64; 6] = [1.5, 2.5, 4.0, 6.0, 10.0, 16.0];
pub const RATINGS_A: [f64; 8] = [6.0, 10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 40.0];
/// Phase to neutral.
pub const VOLTS: f64 = 230.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cable {
    pub rated_a: Option<f64>,
    pub section_mm2: Option<f64>,
    /// Single-phase, to the farthest point, with the breaker rating as the
    /// current: the worst the circuit can carry. An estimate.
    pub drop_percent: Option<f64>,
    pub limit_percent: f64,
}

impl Cable {
    pub fn drop_too_high(&self) -> bool {
        self.drop_percent.is_some_and(|d| d > self.limit_percent)
    }
}

fn number(project: &Project, device: DeviceId, key: &str) -> Option<f64> {
    crate::calc_checks::device_number(project, device, key).filter(|v| *v > 0.0)
}

/// The cable of one circuit. The drop limit is the 5 % NEN 1010 525 allows
/// from the origin of the installation, so a final circuit over it is over
/// it for certain.
pub fn of(project: &Project, device: DeviceId, run: Option<&Run>) -> Cable {
    let rated_a = number(project, device, KEY_RATED);
    let section_mm2 = number(project, device, KEY_SECTION);
    let drop_percent = match (run.and_then(|r| r.farthest_m), section_mm2, rated_a) {
        (Some(length), Some(section), Some(current)) => {
            Drop::new(length, section, current, Supply::TwoWire, VOLTS).drop_percent()
        }
        _ => None,
    };
    Cable {
        rated_a,
        section_mm2,
        drop_percent,
        limit_percent: DEFAULT_LIMIT_PERCENT,
    }
}

/// Metres of cable to order per cross-section, smallest first. Circuits
/// without a chosen size are left out.
pub fn to_order(project: &Project, runs: &BTreeMap<DeviceId, Run>) -> Vec<(f64, f64)> {
    let mut sizes: BTreeMap<u64, f64> = BTreeMap::new();
    for run in runs.values().filter(|r| r.drawn_m > 0.0) {
        if let Some(section) = number(project, run.circuit, KEY_SECTION) {
            // Positive numbers sort the same by their bits.
            *sizes.entry(section.to_bits()).or_default() += run.total_m;
        }
    }
    sizes
        .into_iter()
        .map(|(bits, m)| (f64::from_bits(bits), m))
        .collect()
}

/// Metres of routed cable whose circuit has no size chosen.
pub fn unsized_m(project: &Project, runs: &BTreeMap<DeviceId, Run>) -> f64 {
    runs.values()
        .filter(|r| r.drawn_m > 0.0 && number(project, r.circuit, KEY_SECTION).is_none())
        .map(|r| r.total_m)
        .sum()
}

/// Stores a circuit's cable size on its breaker and on the wires that leave
/// it, so the wire list and the protection checks see the same cable.
pub fn set_section(tx: &mut Tx<'_>, device: DeviceId, mm2: Option<f64>) -> Result<()> {
    tx.set_property(device, KEY_SECTION, mm2.map(Value::Float))?;
    let project = tx.project();
    let wires: Vec<_> = project
        .symbols_of_device(device)
        .into_iter()
        .flat_map(|s| (0..s.pins.len() as u16).map(move |p| Endpoint::pin(s.id, p)))
        .flat_map(|end| project.wires_at(end).collect::<Vec<_>>())
        .collect();
    for wire in wires {
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = mm2)?;
    }
    Ok(())
}
