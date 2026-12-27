//! Shipped example projects and the example gate runner (`gates`).
//!
//! The app's "Motor starter (example)" and the shared test fixtures in
//! `novo-tests` use the same builders.

pub mod analog;
pub mod board;
pub mod build;
pub mod calc_inputs;
pub mod crane_profile;
pub mod defects;
pub mod external;
pub mod filing;
pub mod fit_blocks;
pub mod gallery;
pub mod gates;
pub mod lineup;
pub mod motor_starter;
pub mod plant;
pub mod pumping;
pub mod registry;
pub mod spec;
pub mod spec_export;
pub mod spec_validate;
pub mod terminal_sample;

pub use motor_starter::{
    IncomingSupply, MotorStarter, motor_starter, motor_starter_in, motor_starter_with_changes,
    motor_starter_with_supply_in,
};
pub use registry::{all_examples, external_registry, registry};
