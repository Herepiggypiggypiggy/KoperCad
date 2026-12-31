//! All integration tests of this crate, built as one test program (linking one is much faster
//! than linking one per file). Add a new test file here as a module.

mod arrow_move;
mod coincident;
mod contact_row;
mod contacts_to_poles;
mod corners_nudge_preview;
mod drag_keeps_wires;
mod editing;
mod feed_names;
mod guards;
mod letter_rules;
mod nfpa_keys;
mod open_end;
mod part_number_key;
mod pin_kind_wiring;
mod plan_lines;
mod row_refusal;
mod shift_move;
mod undo;
mod wire_guide;
mod wiring_fixes;
