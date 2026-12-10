//! The crane simulation project: the overhead crane cabinet of `example_crane` with its control
//! drawn the way a radio receiver is wired, so the whole machine can be run from the circuit.
//!
//! * Three receiver blocks (`-A1` hoist, `-A2` bridge, `-A3` crab) close dry contacts onto the
//!   enabled 48 V rail. Their emergency-stop chain and main contacts sit in the line contactor
//!   `-K0` rung. The virtual radio of the project (Simulate > Controller panel) is bound to those
//!   pins and presses them, so every motion goes through the drawn relays and contactors.
//! * The hoist motor `-M11` carries a hook load and the device links that make it a hoist for
//!   Simulate > Hoist run; the bridge `-M21` and the crab `-M22` carry a moving mass and their
//!   drive inputs, for Simulate > Drive run.
//! * The picture in Simulate > Machine view is set to the same axes (`crane3d.*` properties).
//!
//! The numbers are a generic 1 t, 24 m runway crane: planning values for a model, not a verified
//! design and not data from any customer's project. The end limits stop the fast step only.
//!
//! Ported to the spec pipeline: its source is `examples/crane-simulation/` (the machine
//! properties are device properties, the radio and its bindings an `addon_block`).

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name, `examples/crane-simulation/example.toml`).
pub const CRANE_SIM_EXAMPLE_NAME: &str = "Overhead crane simulation (example)";

/// The controller instance the project carries.
pub const RADIO: &str = "radio-1";

/// Draws the project into a project that has only its empty first page.
pub fn build_crane_sim_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::crane_simulation();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Crane simulation example".into(),
            reason: e.to_string(),
        })
}
