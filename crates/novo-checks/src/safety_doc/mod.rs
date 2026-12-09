//! The safety documentation pack: what a machine builder owes besides the
//! circuit. Machine limits and a hazard register (risk assessment in the
//! spirit of ISO 12100), a requirements record per safety function, the
//! tests that validate each function and the records of those tests.
//!
//! **Calculation aid and record keeping, not a certification.** KoperCAD
//! computes the required level from the entered risk graph choice and says
//! what the drawing and the calculation show; the statements ("tested by",
//! "measured") are a person's. No clause text of any standard is copied.
//!
//! Everything lives in one project property, [`DOC_KEY`] (JSON), so it
//! saves, undoes and travels with the project. Safety functions themselves
//! stay in [`crate::safety`]; this module only refers to them by name.
//!
//! * [`model`]: the stored record and its read/write.
//! * [`validation`]: the test list generated per function, staleness.
//! * [`pack`]: everything the sheets print, read from the project.
//! * [`exchange`]: the CSV exchange format (export, import, parts data).

pub mod exchange;
pub mod model;
pub mod pack;
pub mod validation;

pub use model::{
    DOC_KEY, Hazard, MachineLimits, Measure, SafetyDoc, Srs, TestRecord, encode, read, unreadable,
};
