//! Shipped example projects. Depends on `novo-core` only.
//!
//! The app's "Motor starter (example)" and the shared test fixtures in
//! `novo-tests` use the same builders.

pub mod blocks;
pub mod build;
pub mod cabinet;
pub mod kit;
pub mod motor_starter;
pub mod spec;
pub mod spec_validate;

pub use motor_starter::{
    IncomingSupply, MotorStarter, motor_starter, motor_starter_in, motor_starter_with_changes,
    motor_starter_with_supply_in,
};
