//! All integration tests of this crate, built as one test program (linking one is much faster
//! than linking one per file). Add a new test file here as a module.

mod assembly;
mod autopilot_cables;
mod autopilot_drawn_cable;
mod autopilot_entry;
mod autopilot_rules;
mod bench;
mod cable_schedule;
mod cut_lengths;
mod defaults;
mod designer;
mod diagrams;
mod enclosure_bom;
mod entry_bom;
mod entry_lengths;
mod fingerprints;
mod handover;
mod i18n;
mod io;
mod issues_numbering;
mod kitting;
mod live;
mod packet;
mod panel_contents;
mod plugs_schedule;
mod query;
mod reports;
mod section_wiring;
mod single_line;
mod terminal_blocks;
mod terminal_plan_block;
mod termination;
mod wire_defaults;
mod wire_rules;
mod wirecut;
mod wireit;
