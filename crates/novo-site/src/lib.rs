//! Site core for the Factory builder kit (plan `handoff/kits/factory-builder-plan.md`).
//!
//! Pure and headless: no UI, no GPU, no add-on code. The crate will hold the
//! `module_interface` schema that machine kits describe themselves with, the
//! port matcher (`site::connect`), and later the site world scheduler. Kits
//! meet through this data schema, never through each other.

pub mod model;
pub mod plan;
