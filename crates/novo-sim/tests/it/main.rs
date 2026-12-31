//! All integration tests of this crate, built as one test program (linking one is much faster
//! than linking one per file). Add a new test file here as a module.

mod analog;
mod cog;
mod cog_models;
mod cog_walkthrough;
mod controller;
mod coupling;
mod devices;
mod explain;
mod faults;
mod live;
mod loads;
mod logic_timing;
mod lost_supply;
mod motor;
mod network;
mod nfpa_keys;
mod order;
mod pins;
mod plc;
mod plc_declared_output;
mod plc_faults;
mod program;
mod program_fbd;
mod program_il;
mod program_loop;
mod program_pous;
mod project_faults;
mod rest;
mod safety_relay;
mod timers;
