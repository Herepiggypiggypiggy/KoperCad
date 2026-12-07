# Handoff: PSU and transformer output nets

Branch `claude/project-thread-mhhf87`, PR 2514 (even: even lead, Main A). Head at last write: 3fe88e88. Overlaps open #2444 (estimate tag): resync `novo-wiring/src/sources.rs` for whichever merges second; #2444's estimate becomes redundant.

How it works: a source symbol (converter/transformer behaviour) names each output pin `<full tag>:<pin>` (`-T1:L+`). The potential carries `source.pin` = `<symbol id>:<pin>`; only owned potentials follow later changes (`sources::refresh`: rename on tag change, voltage from device `output_voltage_v`/`secondary_voltage_v` else part). The app calls it from `sync_source_outputs` (frame.rs) after canvas and outside-canvas changes. A drawn same-kind feed on the net makes the source give way (`yield_on_net` when a wire is drawn, `pending` otherwise); another kind is still refused. Single-phase secondary: L+ line, L- neutral; centre tap M neutral. Dual rail: +V, 0, -V on DC kinds.

QA: scenarios 249001 to 249006, fixture `qa/fixtures/converter-nets.kopercad` (`cargo run -p novo-tests --example converter_nets_fixture -- qa/fixtures`). Evidence on the mount: `qa/pr2514-1838db88/pass1..4` and `qa/pr2514-3fe88e88/pass5-clean-checkout`.

Traps: new `.kopercad` fixtures shift hostile_inputs seeds only for `.novo` files (passed). Text-conflict baseline refreshed (`UPDATE_TEXT_BASELINE=1`). Lesson fixtures regenerated (`UPDATE_LESSONS=1`). IEC 61666 is private: cite clauses only (4.1, 4.2, Annex A).
