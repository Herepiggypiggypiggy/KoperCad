//! Shared fixtures for cross-crate integration tests (owned by the tester
//! thread).
//!
//! The fixtures build the roadmap's gate scenarios through the public
//! `novo-core` API only, the same way the editor, scripts and storage will.
//! Integration tests live in `tests/`; other crates may also use these
//! fixtures as a dev-dependency.

pub mod big;
mod build;
pub mod closed_winch;
pub mod distribution;
pub mod example_texts;
pub mod heat_cabinet;
pub mod hoist;
pub mod hoist_drive;
pub mod motor_starter;
pub mod protection_plant;
pub mod radio_hoist;
pub mod radio_machine;
pub mod stress;
pub mod text_conflicts;
pub mod text_stress;
pub mod travel;

pub use big::{Big, BigSpec, big_project};
pub use distribution::{
    Board, Signals, distribution_board, distribution_board_in, distribution_board_wide,
    distribution_board_with_signals,
};
pub use motor_starter::{
    MotorStarter, motor_starter, motor_starter_in, motor_starter_with_changes,
};
pub use radio_hoist::{RadioHoist, radio_hoist, radio_hoist_with_controller};
pub use radio_machine::{RadioMachine, radio_machine, radio_machine_with_controller};
pub use stress::stress_page;
