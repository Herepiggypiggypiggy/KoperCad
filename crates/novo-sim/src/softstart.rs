//! A soft starter's voltage ramp once mains reaches it. An estimate: the voltage rises in a
//! straight line, the motor's current follows the voltage and its torque the voltage squared,
//! which holds near standstill and not once the motor is up to speed.

use novo_core::{Endpoint, Netlist, Project, SymbolId};

use crate::Settled;
use crate::network::number;

/// Ramp time with no `ramp_s` property.
pub const RAMP_S: f64 = 5.0;
/// Start voltage with no `start_percent` property, as a share of mains.
pub const START: f64 = 0.4;

/// One soft starter's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftStart {
    pub ramp_s: f64,
    /// Share of mains voltage at the start, 0 to 1.
    pub start: f64,
}

impl SoftStart {
    /// The `ramp_s` and `start_percent` of a soft starter symbol's device or part.
    pub fn of(project: &Project, symbol: SymbolId) -> SoftStart {
        let symbol = project.symbol(symbol);
        let read = |key| symbol.and_then(|s| number(project, s, &[key]));
        SoftStart {
            ramp_s: read("ramp_s").map_or(RAMP_S, |s| s.max(0.0)),
            start: read("start_percent").map_or(START, |p| (p / 100.0).clamp(0.0, 1.0)),
        }
    }

    /// The share of mains voltage `elapsed` seconds after mains arrived; 1 once ramped.
    pub fn voltage(self, elapsed: f64) -> f64 {
        if elapsed >= self.ramp_s {
            return 1.0;
        }
        self.start + (1.0 - self.start) * (elapsed.max(0.0) / self.ramp_s)
    }
}

/// The soft starters with at least two different phases on their mains side.
pub fn powered(project: &Project, netlist: &Netlist, settled: &Settled) -> Vec<SymbolId> {
    on_mains(
        project,
        netlist,
        settled,
        "/drives/soft_starter",
        ["1L1", "3L2", "5L3"],
    )
}

/// The frequency converters with at least two different phases on their mains side.
pub fn drives_powered(project: &Project, netlist: &Netlist, settled: &Settled) -> Vec<SymbolId> {
    on_mains(
        project,
        netlist,
        settled,
        "/drives/frequency_converter",
        ["L1", "L2", "L3"],
    )
}

/// Those of [`drives_powered`] that give no output: no run command, or every motor braked.
pub fn drives_standing(project: &Project, netlist: &Netlist, settled: &Settled) -> Vec<SymbolId> {
    let standing = crate::drives_standing(project, netlist, settled);
    drives_powered(project, netlist, settled)
        .into_iter()
        .filter(|d| standing.contains(d))
        .collect()
}

/// Output frequency of a drive with no `rated_frequency_hz` property.
pub const RATED_HZ: f64 = 50.0;

/// The frequency a drive ramps to: its `rated_frequency_hz`.
pub fn rated_hz(project: &Project, symbol: SymbolId) -> f64 {
    project
        .symbol(symbol)
        .and_then(|s| number(project, s, &["rated_frequency_hz"]))
        .filter(|f| *f > 0.0)
        .unwrap_or(RATED_HZ)
}

fn on_mains(
    project: &Project,
    netlist: &Netlist,
    settled: &Settled,
    key: &str,
    inputs: [&str; 3],
) -> Vec<SymbolId> {
    project
        .symbols()
        .filter(|s| s.symbol.0.ends_with(key))
        .filter(|s| {
            let phases: std::collections::BTreeSet<_> = (0..s.pins.len() as u16)
                .filter(|&i| inputs.contains(&s.pins[usize::from(i)].name.as_str()))
                .filter_map(|i| {
                    settled
                        .solution
                        .of(netlist, Endpoint::pin(s.id, i))
                        .potential()
                })
                .collect();
            phases.len() >= 2
        })
        .map(|s| s.id)
        .collect()
}
