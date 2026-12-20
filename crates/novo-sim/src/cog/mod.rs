//! A cog is custom device behaviour: a `.cog.toml` file binds a device's terminals to the
//! inputs and outputs of a Structured Text program, so any device (safety
//! relay, timed relay, phase monitor, ATS controller, a fault output) can be
//! simulated by a program written once and shared as a file.
//!
//! Cog files and programs are untrusted input. The program runs in the
//! interpreter of [`crate::program`], which has no file, network or clock
//! access, with a tightened watchdog; the TOML is validated strictly; and
//! `program=` can only name a file inside the model's folder.

mod builtin;
mod embedded;
mod engine;
mod files;
mod model;
mod spec;

pub use builtin::{SAFETY_RELAY, builtin, builtin_name, is_builtin};
pub use embedded::{embedded, embedded_lookup, st_key, toml_key};
pub use engine::{COG_KEY, CogBench, Lookup, MAX_RUNNING, Monitor, PARAM_PREFIX, Problem, clean};
pub use files::{MAX_LISTED, list_cogs, load_cog, valid_file_name};
pub use model::{COG_LOOP_LIMIT, COG_SCAN_BUDGET, Cog, MAX_MEMORY_BITS, MAX_ST_BYTES, MAX_VARS};
pub use spec::{
    Action, CogError, CogSpec, MAX_BINDINGS, MAX_PAIRS, MAX_PATH, MAX_TERMINAL, MAX_TOML_BYTES,
    MAX_TOTAL_PAIRS, Param, Sense, valid_terminal, validate_path,
};
