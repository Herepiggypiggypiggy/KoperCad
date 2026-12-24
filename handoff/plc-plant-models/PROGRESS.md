# PLC plant models: progress

- 2026-12-23 T20 written: 30 tests with hand calculations (step response 1-e^-1, linear tank fill, steady level (q/k)^2, cylinder travel time, 27648 counts, pump station fill 301 s).
- 2026-12-23 T20-T22 merged as PR 3229.
- 2026-12-24 Closed loop: `plant::demo` (CoSim, three demos with ST programs, 10 tests). App: PLC program window > Training plants… (`app/plc/plant.rs`), scenario 29600. Follow-ups: tighter camera framing, per-section counters and named ids for the conveyor kit, drawing-bound plants (T0 binding), tank and door scenario shots.
