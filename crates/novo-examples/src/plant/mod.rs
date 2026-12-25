//! Virtual plant models for PLC commissioning (PLC kit lane 2: T20 plant, T21 product flow).
//!
//! Pure and headless: no UI, no GPU, no clock. A plant is stepped with a fixed `dt` by whoever runs
//! the PLC (the scan engine, a test, a QA scenario). The two sides meet in an [`IoImage`], a map from
//! channel address (`%I0.0`, `%Q0.1`, `%IW64`, the style `novo-plc` writes) to a value.
//!
//! Every model is a plain state machine or an exact discretisation of its equation, and every test
//! checks it against a hand calculation (see the tests in each file).
//!
//! * [`io`]: the image type and the [`Plant`] trait.
//! * [`fault`]: field-side faults (stuck, wire break, bounce, noise) with a seeded generator.
//! * [`process`]: first-order lag with dead time, tank level, heater.
//! * [`actuator`]: pneumatic cylinder with end switches, valve with position feedback, motor.
//! * [`sensor`]: digital sensor with fault and debounce, 4-20 mA transmitter and card scaling.
//! * [`flow`]: product flow on conveyors (T21).
//! * [`scene`]: 3D scene data for the training plants (T22).
//! * [`bench`]: [`Bench`], a plant built from elements bound to addresses.

pub mod actuator;
pub mod bench;
pub mod bottling;
pub mod carpark;
pub mod cells;
pub mod custom;
pub mod demo;
pub mod fault;
pub mod flow;
pub mod from_io;
pub mod gallery;
pub mod heating;
pub mod io;
pub mod lift;
pub mod mixer;
pub mod neutral;
pub mod packline;
pub mod palletiser;
pub mod pickplace;
pub mod pneumatic;
pub mod process;
pub mod robot;
pub mod scene;
pub mod sensor;
pub mod stacker;
pub mod trend;

pub use bench::{Bench, Element};
pub use fault::{FieldFault, Rng};
pub use io::{IoImage, IoValue, Plant};
