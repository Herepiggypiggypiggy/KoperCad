# PLC plant models: progress

- 2026-12-23 T20 written: 30 tests with hand calculations (step response 1-e^-1, linear tank fill, steady level (q/k)^2, cylinder travel time, 27648 counts, pump station fill 301 s).
- 2026-12-23 T20-T22 merged as PR 3229.
- 2026-12-24 Closed loop: `plant::demo` (CoSim, three demos with ST programs, 10 tests). App: PLC program window > Training plants… (`app/plc/plant.rs`), scenario 29930. Follow-ups: tighter camera framing, per-section counters and named ids for the conveyor kit, drawing-bound plants (T0 binding), tank and door scenario shots.
- 2026-12-24 Second PR (stacked on 3479): T0 binding for plants (`CoSim::step_with`, `bound_inputs`; window checkbox "Run on the drawing's PLC", `PlcRun::step` overrides the plant's sensors into the scan and steps the plant with the scan's outputs; scenario 29933), one camera rule from the plant's size, per-section counters/states (`SectionCounters`, `Line::section_state`, `Counters::good/rejected`), run feedback bit (`FlowEl::running_feedback`), names (`belt_ids`: belt n = -M/-Q/-K (10+n), `sensor_ids`: FLD-B n, both counted from 1).
