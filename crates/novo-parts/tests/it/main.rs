//! All integration tests of this crate, built as one test program (linking one is much faster
//! than linking one per file). Add a new test file here as a module.

mod assign_kind;
mod assign_ratings;
mod browser_rows;
mod cadmatch_real;
mod catalog_ratings;
mod catalog_roles;
mod circuit_library;
#[path = "../common/mod.rs"]
mod common;
mod dataportal;
mod describe;
mod fit;
mod heat_data;
mod import;
mod macro_extras;
mod macro_names;
mod macro_params;
mod macro_starters;
mod macros;
mod maker_packs;
mod model_turns;
mod operator_rows;
mod parts;
mod pin_positions_model;
mod price_units;
mod profile;
mod quality;
mod quality_duplicates;
mod quality_review;
mod schema_v2;
mod table_import;
mod traceparts_mock;
