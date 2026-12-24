//! The DESIGN.md §6 journeys the schematic editor owns (place, connect,
//! rename, potential sources),
//! driven headless through the editor the way the canvas drives it: pointer
//! positions, clicks and keys in, model edits out.

mod common;
mod delete;
mod grid;
mod modes;
mod moving;
mod naming;
mod overlap;
mod placing;
mod potentials;
mod wiring;
