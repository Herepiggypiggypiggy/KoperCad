# Handoff: potentials at the source

Branch `claude/project-thread-j8u8c8`.

- `crates/novo-wiring/src/sources.rs`: `outputs` (rule from the symbol behaviour: converter and transformer ports), `declare` (called by `edit::place`), `declare_all` (old projects, examples via `example_kit::finish`), `declare_plc_outputs` (digital output channels carry the supply of the card's `plc.supply`).
- `crates/novo-symbols`: converter behaviour key `carries` (soft starter), see FORMAT.md.
- `crates/novo-checks/src/potential_look.rs`: `phase_of`, `label`, `wire_potential` (names, legend label, phase, voltage, origin Declared or Carried); no colours. Phase comes from the potential name (`L1`..`L3`, drive `U V W`, `T1-2V`), never from pins.
- `crates/novo-reports/src/snapshot.rs`: every wire in Ask Claude's snapshot has `carries`.
- Tests: `crates/novo-tests/tests/suite/potentials_at_source.rs` (known circuits), `crates/novo-app/src/app/potential_audit_tests.rs` (every gallery example).

Traps: drive output potentials are named `U`, `V`, `W` (shared by name across drives; nets stay separate). A DC supply defaults to `+24V` with no voltage claimed until `output_voltage_v` is stated. `declare_all` never overrides a net that already defines a potential.
