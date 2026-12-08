# Transformer taps: roadmap
Scope: a per-device tap editor for single-phase transformers; taps carry potential into net naming and the simulator. Follow-up to PR 2600 (coil-style transformers).
Done (local, on top of 2600): engine `novo-wiring/src/taps.rs`, secondary taps as named potentials (`sources.rs`), inspector Taps section, sim phase-digit fix, tests, QA 260002.
Next: after 2600 merges rebase on main, open PR (even/odd parity picks the reviewer), evidence qa/pr<N>-<sha8>/ (114-run gate head and main, guard, both sizes, golden 14/14, no logs).
Later ideas: primary tap voltage check against the supply potential (finding), tap voltage on the sheet next to the pin, three-phase taps (sibling NFPA/three-phase thread owns symbols).
