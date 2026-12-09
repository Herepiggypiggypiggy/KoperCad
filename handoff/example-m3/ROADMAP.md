# Roadmap: M3 plant examples (conveyor line, bottle filling line, PLC cabinet)

Goal: each plant is a spec folder in `examples/<id>/`, built by the generic builder, every scorecard cell green.
Design: `docs/examples/PIPELINE.md`.

- [x] Spec holds PLC cards (`[[card]]` in devices.toml) and channel symbols (`kind = "channel"` in drawing.toml); exporter writes both
- [x] Conveyor line, bottle filling line, PLC cabinet exported and edited as spec folders; legacy builders replaced by spec wrappers
- [x] Conveyor: sensors are switching contacts (a three-wire PNP load cannot be switched in the simulation), signals are interruption points, timer delays set, walkthrough
- [x] Heat: terminal strips carry the maker's +110 C limit (Phoenix UT 2,5), so G-heat is done for every example
- [x] Walkthroughs (conveyor start sequence, filling and PLC emergency stop relay), PLC programs `plc/program.st` run against the drawing (`tests/plc_programs.rs`)
- [x] READMEs, goldens, QA scenarios 26171-26173, baseline updated
- [x] Cable entries: `entries = true` in cabinet.toml adds one gland per cable (supply cable included)
- [ ] G-cabinet fill-low and oversized: the gate compares the plate with a different smallest-fit than the builder picks (cabinet-gate thread)
- [ ] Real catalogue parts: starter catalogue has no 1.1 kW motor, 4-6.3 A MPCB, photoelectric sensor, PLC cards with channel layout; ask the parts lane or add cited catalogue entries
- [ ] G-visual: evidence run at 1366x768 and 1920x1080 on the mount (`qa/pr<N>-<sha8>/`)
- [x] PLC-driven coils stay off without a program (#2627); walkthroughs check them
