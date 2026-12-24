# PLC plant models: handoff

- Code: `crates/novo-examples/src/plant/` (io, fault, process, actuator, sensor, bench). Entry: `Bench` built from `Element`s (`CylinderEl`, `TankStation`), stepped as a `Plant`: `step(dt, &outputs) -> inputs`.
- Interface with the scan engine (agreed 2026-12-23): `IoImage` keyed by address text, `Bool/Int(i64)/Real`, analog words are raw counts. `plant::io` is a local copy until `novo_sim::program::{IoImage, IoValue}` lands, then it becomes a re-export.
- Honest limits: the 4-20 mA card scaling (27648 counts, underflow at 1.185 mA) is the usual S7 convention, tagged estimate; no module datasheet read.
- Trap: integer-millisecond rounding in `DigitalSensor::read` bounce (float accumulation).
- Closed loop: `plant::demo::CoSim::new(DemoKind)` runs `novo_sim::program::Controller` against a demo plant, one scan per step (`report.outputs` -> `plant.step(period)`); `set_operator` presses buttons; `scene()` gives the 3D scene. `plant::io::IoImage` normalises addresses and converts to the scan engine's image.
- App: PLC program window > "Training plants…" opens the Training plant window (`crates/novo-app/src/app/plc/plant.rs`): pick plant, edit program, Run plant, operator buttons, 3D picture. Button labels say "plant" so lesson/QA clicks on "Run" keep hitting the PLC window.
