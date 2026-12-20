# plc-output-source: roadmap
Scope: a PLC digital output declared as a source (pin feed of the card supply, `declare_plc_outputs`) must be off unless a running program or a manual force drives it.
- [x] Root cause: `solve_with` treated every net with a defined potential as a permanent source, so the declared feed on the DQ pin energised the coil with no program.
- [x] Fix in `crates/novo-sim/src/lib.rs` (feed owned by an output symbol only counts while that output is in `drives`).
- [x] Tests `crates/novo-sim/tests/plc_declared_output.rs`: no program, manual force, program on, program off.
- [ ] QA guard scenario (UI) and PR.
- [ ] After merge: tell coordinator so the plant thread (M3, PR 2625) can add PLC-driven coils to walkthroughs.
