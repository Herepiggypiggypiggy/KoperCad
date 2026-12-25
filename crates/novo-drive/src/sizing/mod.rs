//! Crane and machine sizing engines: duty class, rope and wheel loads, travel drive sizing,
//! brake sizing and stopping distance (plan `docs/design/crane-kit.md`, thread K4).
//!
//! These are general mechanics, so any machine can use them. Every function is checked against a
//! hand calculation in its tests.
//!
//! Honesty rules, shown next to the numbers in the UI:
//! - Formulas written here are physics or our own wording of a public method ([`Fidelity::Exact`]
//!   when the arithmetic is the whole answer, [`Fidelity::Model`] when a coefficient is a model).
//! - Class tables (load spectrum limits, utilization limits, group matrix) and design
//!   coefficients (rope safety factor, dynamic factor, brake factor) are tagged
//!   [`TableStatus::Unverified`] until a licensed copy of EN 13001, EN 15011 and ISO 4301 has been
//!   compared with them. They are plain data that a caller can replace. No norm text is copied.
//! - A calculation aid, not a lifting-equipment design approval and not a certification.

pub mod anti_collision;
pub mod brake_cycle;
pub mod brake_stop;
pub mod cable_run;
pub mod class_tables;
pub mod crane_config;
pub mod drive_design;
pub mod duty_check;
pub mod handover;
pub mod inspection_book;
pub mod load_spectrum;
pub mod rope_wheel;
pub mod rules_file;
pub mod runway_clearance;
pub mod travel;

/// Whether a table or coefficient has been checked against the licensed standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableStatus {
    /// Typed from memory of the public method; compare with the standard before relying on it.
    Unverified,
    /// Compared with a licensed copy of the standard.
    Verified,
}
