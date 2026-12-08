# Transformer taps: handoff
Branch `claude/transformer-taps-1`, built locally on top of PR 2600's head (`claude/project-thread-s18p95`). No PR yet by order of the coordinator: wait until 2600 merges, then rebase onto main (`git rebase --onto origin/main <2600 head> claude/transformer-taps-1`) and open the PR.
Model: device properties `taps.primary`, `taps.secondary` (`name=volts,...`), `taps.centre`, `taps.screen`, `taps.pe`. `taps::apply` rewrites the instance pins, `art.drawing` and `art.tag`, remaps wires/feeds by pin name (rename keeps the pin through `Tap.was`), refuses to remove a wired pin. Voltages are to the 0 V end (L-, or M when centre-tapped); L+ is `secondary_voltage_v`.
Nets: `sources::outputs_with` names each secondary tap `<tag>:<tap>` (Line, tap voltage). The simulator reads them as sources unchanged; `novo-sim` `phase_digit` ignores names with `:` so tap numbers are not phases.
UI: inspector section Taps (`app/inspector_taps.rs`, action `SetTaps`, `set_taps` in inspector.rs). Not in Ctrl+K on purpose (no menu ceiling/snapshot churn).
Tests: `novo-wiring` taps unit tests, `novo-tests` suite `transformer_taps`, QA 260002 (needs openbox, mesa-vulkan-drivers, libxkbcommon-x11-0 on a fresh cloud box).
Traps: `scripts/fmt.sh` reformats `novo-symbols/tests/library.rs` (2600's file): revert it. Pin template got `Extra::Number` for numeric tap names.
