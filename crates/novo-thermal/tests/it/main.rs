//! All integration tests of this crate, built as one test program (linking one is much faster
//! than linking one per file). Add a new test file here as a module.

mod advice;
mod bridge;
mod circulation;
mod common;
mod duct_wires;
mod fan_gain;
mod fan_position;
mod gaps;
mod outside;
mod physics;
mod placement;
mod radiation_geometry;
mod shell;
mod sweep;
mod sweep_identical;
mod validation_iec;
mod whatif;
