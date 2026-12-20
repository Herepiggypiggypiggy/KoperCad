//! Crane profile foundations: the standard profile reader and the pure rules that apply it
//! (device tags, page columns, cable numbers, facing of two cranes, terminal strip allocation and
//! interruption point pairing).
//!
//! A standard profile is the kit's `standard-profile` content kind (`*.standard.toml`). Nothing here
//! knows a company: every code, rail name, strip and cable class comes from the profile.

pub mod assemble;
pub mod condition;
pub mod emit;
pub mod mechanical;
pub mod module_set;
pub mod naming;
pub mod pages;
pub mod pairing;
pub mod profile;
pub mod report;
pub mod resolve;
pub mod run;
pub mod tables;
pub mod terminals;

#[cfg(test)]
mod cases;

#[cfg(test)]
mod core_cases;
#[cfg(test)]
mod generate_tests;

#[cfg(test)]
mod ext_device_tests;
