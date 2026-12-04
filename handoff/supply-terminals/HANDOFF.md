# Supply terminals handoff
- The example builder `novo_examples::motor_starter_with_supply_in` draws -X0 (L1 L2 L3 PE on the main page, L and N for the control supply on page 2) and cable -W0 (4G4, 25 m, four cores). The app example uses it; the Gate 1 fixture (`motor_starter_in`) is unchanged so the many fixture tests keep their counts.
- The other shipped examples (MCC, crane, pump, door, conveyor, filling, PLC) already had -X0.
- Control L is its own incoming terminal (potential L, 230 V), not taken from L1: the model would report a potential conflict otherwise.
- Tests: `crates/novo-tests/tests/supply_terminals.rs`. Numbers pinned elsewhere were updated (work cards lesson 42 -> 50 steps, strip 17 -> 18).
