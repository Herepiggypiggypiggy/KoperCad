# Earth faults and disconnection times (C1, C2)
Design and API: docs/design/earth-fault.md. Tests: crates/novo-checks/tests/earth_fault.rs.
Traps: a wire without length between two switching devices counts as board wiring (0 m); any other
missing length or section makes the circuit "unknown", which raises no problem.
