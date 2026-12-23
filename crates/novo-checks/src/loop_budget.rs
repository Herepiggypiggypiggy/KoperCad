//! The resistance budget of a two-wire 4-20 mA loop (lesson ALU-305 "The 4-20 mA loop").
//!
//! A loop-powered transmitter needs its minimum terminal voltage whatever the loop current is. At
//! the largest current it will drive, everything in series (the card's input resistance, wire
//! resistance, isolators, an indicator) may drop what is left of the supply:
//!
//! `R_allowed = (U_supply - U_min) / I_max`.
//!
//! Nothing is guessed. The transmitter states four numbers in the Inspector (Calculation inputs),
//! all from its own data sheet and the card's:
//!
//! | key | meaning |
//! | --- | --- |
//! | `loop_supply_v` | loop supply voltage, V |
//! | `loop_min_v` | transmitter minimum terminal voltage, V |
//! | `loop_max_ma` | largest loop current to design for, mA (the card's or the transmitter's fault-high limit, from the manuals) |
//! | `loop_series_ohm` | other resistance in the loop, ohm: the card's input resistance, isolators, indicators |
//!
//! Wire resistance is added from the wires of the two nets the transmitter's pins sit on: copper,
//! `rho = 0.0172 ohm mm2/m` at 20 C, `R = rho L / S` per wire, from the wire's length and
//! cross-section as the Wire panel states them. A wire without a length or a section is listed as
//! unknown and the verdict says so; a loop with an unknown part is never called fine. Counting every
//! wire of those two nets assumes the loop is a single run of wires (no branch), so the figure is
//! an estimate, and the finding says so.

use std::collections::BTreeSet;

use novo_core::{AnyId, Endpoint, Netlist, Project, WireId};

use crate::calc_checks::{number, wire_length};
use crate::{Context, Problem, ProblemKind, Severity};

pub const SUPPLY_V: &str = "loop_supply_v";
pub const MIN_V: &str = "loop_min_v";
pub const MAX_MA: &str = "loop_max_ma";
pub const SERIES_OHM: &str = "loop_series_ohm";

/// Resistivity of copper at 20 C, ohm mm2 per metre.
pub const COPPER_RHO: f64 = 0.0172;

/// One loop's numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct Budget {
    pub supply_v: f64,
    pub min_v: f64,
    pub max_ma: f64,
    /// What the user stated outside the wires, ohm.
    pub series_ohm: f64,
    /// Resistance of the wires with a length and a section, ohm.
    pub wire_ohm: f64,
    /// Wires of the loop that have no length or no section.
    pub unknown_wires: usize,
}

/// How the loop stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Within the budget with every wire known.
    Fits,
    /// Within the budget so far, but a wire has no length or section.
    FitsSoFar,
    /// The series resistance already exceeds the budget.
    TooMuch,
    /// The supply does not even reach the transmitter's minimum voltage.
    NoHeadroom,
}

impl Budget {
    /// `(U_supply - U_min) / I_max`, ohm. Negative when the supply is below the minimum.
    pub fn allowed_ohm(&self) -> f64 {
        (self.supply_v - self.min_v) / (self.max_ma / 1000.0)
    }

    pub fn used_ohm(&self) -> f64 {
        self.series_ohm + self.wire_ohm
    }

    pub fn margin_ohm(&self) -> f64 {
        self.allowed_ohm() - self.used_ohm()
    }

    pub fn verdict(&self) -> Verdict {
        if self.supply_v <= self.min_v {
            Verdict::NoHeadroom
        } else if self.margin_ohm() < 0.0 {
            Verdict::TooMuch
        } else if self.unknown_wires > 0 {
            Verdict::FitsSoFar
        } else {
            Verdict::Fits
        }
    }
}

/// Resistance of a copper wire of `length_m` and `section_mm2`, ohm.
pub fn wire_ohm(length_m: f64, section_mm2: f64) -> f64 {
    COPPER_RHO * length_m / section_mm2
}

fn fmt(v: f64) -> String {
    let t = format!("{v:.1}");
    t.strip_suffix(".0").unwrap_or(&t).to_owned()
}

/// The budget of the loop a device (a transmitter) is in, or `None` while it states no
/// `loop_min_v`, `loop_supply_v` or `loop_max_ma`.
pub(crate) fn budget_of(
    cx: &Context<'_>,
    netlist: &Netlist,
    device: novo_core::DeviceId,
) -> Option<Budget> {
    let project = cx.project;
    let d = project.device(device)?;
    let supply_v = number(&d.properties, SUPPLY_V).filter(|v| *v > 0.0)?;
    let min_v = number(&d.properties, MIN_V).filter(|v| *v > 0.0)?;
    let max_ma = number(&d.properties, MAX_MA).filter(|v| *v > 0.0)?;
    let series_ohm = number(&d.properties, SERIES_OHM).unwrap_or(0.0).max(0.0);
    let mut wires: BTreeSet<WireId> = BTreeSet::new();
    for symbol in cx.by_device.get(&device).into_iter().flatten() {
        for index in 0..symbol.pins.len() {
            let Ok(index) = u16::try_from(index) else {
                break;
            };
            if let Some(net) = netlist.net_of(Endpoint::pin(symbol.id, index)) {
                wires.extend(netlist.net(net).wires.iter().copied());
            }
        }
    }
    let mut wire_total = 0.0;
    let mut unknown = 0;
    for id in wires {
        let Some(wire) = project.wire(id) else {
            continue;
        };
        match (wire_length(project, wire), wire_section(project, wire)) {
            (Some(l), Some(s)) => wire_total += wire_ohm(l, s),
            _ => unknown += 1,
        }
    }
    Some(Budget {
        supply_v,
        min_v,
        max_ma,
        series_ohm,
        wire_ohm: wire_total,
        unknown_wires: unknown,
    })
}

fn wire_section(project: &Project, wire: &novo_core::Wire) -> Option<f64> {
    wire.cross_section_mm2
        .or_else(|| {
            let (cable, core) = project.core_of_wire(wire.id)?;
            project.cable(cable)?.cores.get(core)?.cross_section_mm2
        })
        .filter(|s| *s > 0.0)
}

/// One finding per transmitter whose loop is over its budget, below the minimum voltage, or not
/// yet known well enough to say.
pub(crate) fn run(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    for device in cx.project.devices() {
        let Some(b) = budget_of(cx, netlist, device.id) else {
            continue;
        };
        let at: Vec<AnyId> = cx
            .by_device
            .get(&device.id)
            .map(|s| s.iter().map(|s| AnyId::Symbol(s.id)).collect())
            .filter(|v: &Vec<AnyId>| !v.is_empty())
            .unwrap_or_else(|| vec![AnyId::Device(device.id)]);
        let tag = &device.tag;
        let (severity, message) = match b.verdict() {
            Verdict::Fits => continue,
            Verdict::NoHeadroom => (
                Severity::Error,
                format!(
                    "Loop of {tag}: the {} V supply does not reach the {} V the transmitter needs (estimate)",
                    fmt(b.supply_v),
                    fmt(b.min_v)
                ),
            ),
            Verdict::TooMuch => (
                Severity::Error,
                format!(
                    "Loop of {tag}: {} ohm in series, the budget is {} ohm at {} mA ({} V supply, {} V minimum); {} ohm over (estimate)",
                    fmt(b.used_ohm()),
                    fmt(b.allowed_ohm()),
                    fmt(b.max_ma),
                    fmt(b.supply_v),
                    fmt(b.min_v),
                    fmt(-b.margin_ohm())
                ),
            ),
            Verdict::FitsSoFar => (
                Severity::Warning,
                format!(
                    "Loop of {tag}: {} of {} ohm used, but {} wire(s) of the loop have no length or no cross-section, so the budget is not proven (estimate)",
                    fmt(b.used_ohm()),
                    fmt(b.allowed_ohm()),
                    b.unknown_wires
                ),
            ),
        };
        let mut p = Problem::new(ProblemKind::PlantData, at, message);
        p.severity = severity;
        out.push(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(series: f64, wires: f64, unknown: usize) -> Budget {
        Budget {
            supply_v: 24.0,
            min_v: 12.0,
            max_ma: 22.0,
            series_ohm: series,
            wire_ohm: wires,
            unknown_wires: unknown,
        }
    }

    #[test]
    fn the_budget_is_supply_minus_minimum_over_the_largest_current() {
        // (24 - 12) V / 0.022 A = 545.45 ohm
        let x = b(250.0, 0.0, 0);
        assert!((x.allowed_ohm() - 545.4545).abs() < 1e-3);
        assert_eq!(x.verdict(), Verdict::Fits);
    }

    #[test]
    fn copper_wire_resistance_is_rho_l_over_s() {
        // 100 m of 1.5 mm2: 0.0172 * 100 / 1.5 = 1.1467 ohm
        assert!((wire_ohm(100.0, 1.5) - 1.1467).abs() < 1e-3);
    }

    #[test]
    fn too_much_series_resistance_is_over_the_budget() {
        let x = b(500.0, 60.0, 0);
        assert_eq!(x.verdict(), Verdict::TooMuch);
        assert!(x.margin_ohm() < 0.0);
    }

    #[test]
    fn an_unknown_wire_never_proves_the_loop_fine() {
        assert_eq!(b(250.0, 1.0, 2).verdict(), Verdict::FitsSoFar);
        assert_eq!(b(600.0, 1.0, 2).verdict(), Verdict::TooMuch);
    }

    #[test]
    fn a_supply_at_or_below_the_minimum_has_no_headroom() {
        let mut x = b(0.0, 0.0, 0);
        x.supply_v = 12.0;
        assert_eq!(x.verdict(), Verdict::NoHeadroom);
    }
}
