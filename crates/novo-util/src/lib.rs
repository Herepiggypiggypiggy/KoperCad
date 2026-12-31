//! Small helpers that several crates used to carry their own copy of.
//!
//! Pure functions, no dependencies, no state. Each helper is the one home of
//! behaviour that was duplicated; callers that differ in a detail (a fallback
//! name, a length limit, accent folding) keep a thin local wrapper and call
//! the shared core.

pub mod complex;
pub mod csv;
pub mod fmt;
pub mod power;
pub mod slug;
pub mod vec3;
