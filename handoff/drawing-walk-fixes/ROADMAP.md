# Drawing walk fixes: roadmap

Scope: drawing and symbol findings of the 2026-12-17 learner walk (`handoff/lesson-walk-literal/FINDINGS.md`, walk-20261217 and walk2).

Done in the first pull request:
- H2: every 0V (and other sink) potential symbol in the shipped examples hangs from its pin, so wires drop straight in; the rung builder and the line-up generators do the same. Guard: `no_wire_loops_round_a_potential_symbol` in `crates/novo-examples/tests/example_drawings.rs`.
- M6: the safety relay and contact expander print every terminal name, with channel, reset and output captions.
- SO-05: the e-stop example redrawn without crossings (S0 above the relay, nested loops).
- SO-01/SO-02: full field-device tags (`=MCC+FLD-M2`) always sit right of the motor; `-M2` is found by search (guard test).
- SO-13/M2-4/WK-15: motors, contacts, main contactors and push buttons print their pin names.
- SO-14: the PE name sits right of its symbol by default (it hopped sides when neighbours were added).
- SO-17: lesson pages whose devices share one structure carry it, so tags print short.
- Diagonal cores: slanted wires in lesson projects get corners.

Next: a contact placed with `no K1` shows only the cross reference and no `-K1` tag (walk2 03-cross-references step 5): not reproduced headless, needs a GUI look.
Open: colour per channel for the two e-stop channels (SO-05 second half).
