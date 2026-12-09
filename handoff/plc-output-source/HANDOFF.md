# plc-output-source: handoff
Branch `claude/project-thread-jf250x`, from main 833332240. Fix is in `solve_with` (novo-sim lib.rs): potentials whose only definition is the pin feed of a `plc/digital_output` symbol are live only when that output has a drive entry (output_drives from forced or program). Guard tests fail on main, pass on the fix.
Resume: `cargo test -p novo-sim -p novo-checks -p novo-examples -p novo-wiring` (all green). Open: QA evidence (qa/pr<N>-<sha8>/ on the mount), PR, notify coordinator at merge.
Not changed on purpose: the declared feed stays in the model (naming, checks, wire labels still show +24V on the DQ net); explain.rs "why" still reads `defined` and may say an off output carries 24 V (follow-up if seen).
