//! Pump station arithmetic: pump and system curves, the duty point, the affinity laws, shaft power,
//! NPSH, the wet-well volume, the duty and standby scheme and the motor size pick; the air side
//! ([`air`]) and water treatment ([`treatment`]) of the same kit.
//!
//! Pure functions and plain data, no drawing and no UI. The pump station configurator (kit
//! `process-pumping`, generator `generate.pump_station`) calls it to size a station before it draws
//! it, and the same numbers are written next to the result with their label. Every function says in
//! its comment whether it is an exact formula on its inputs or a planning estimate; the result type
//! [`Basis`] carries that label so the screen can show it.
//!
//! Units: flow in m3/h, head in m, pressure in kPa, power in kW, length in m, diameter in mm,
//! temperature in degrees C. Water properties come from [`water`].
//!
//! This module is meant to move into the shared `novo-plant` crate (module `hydraulics`) when that
//! crate exists; nothing here depends on the rest of `novo-examples`.

pub mod air;
pub mod air_unit;
pub mod booster;
pub mod cooling;
pub mod dosing;
pub mod duty;
pub mod filter;
pub mod hydraulics;
pub mod pit;
pub mod pump_run;
pub mod pump_set;
pub mod site_test;
pub mod sizing;
pub mod treatment;
pub mod typical;
pub mod water;

/// How a number was obtained, shown beside it in the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// An exact formula on the inputs (the inputs themselves may be estimates).
    Formula,
    /// A planning rule or a model with stated limits.
    Estimate,
}

impl Basis {
    pub fn label(self) -> &'static str {
        match self {
            Basis::Formula => "formula",
            Basis::Estimate => "estimate",
        }
    }
}

/// Standard gravity in m/s2.
pub const G: f64 = 9.80665;
