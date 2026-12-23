# PLC plant models: roadmap

Lane 2 of the PLC kit (plan `handoff/kits/plc-kit-plan.md`, addendum 2026-12-23). Pure modules in `novo_examples::plant`, no `novo-plant` crate.

- T20 plant models: lag with dead time, tank, cylinder, valve, motor, sensors, faults, bench (PR 1).
- T21 product flow: belts, bodies, queueing, jams, stations, throughput (PR 2; split with the conveyor kit thread, who reviews against section 5b of its plan).
- T22 3D scene data: generic conveyor/sorting, tank/pump, door/gate training scenes (PR 3).
- Later: bind to the scan engine (`novo_sim::program::Controller`), analog PID loops, bound-by-address plants from a drawing.
