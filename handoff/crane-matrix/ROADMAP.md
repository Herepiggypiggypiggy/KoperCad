# Crane matrix thread (lane L8 and L9 of the crane configurator port)
Scope: option-matrix enumerations (pairs + random) over the crane wizard, golden design reports, nightly job, provenance (privacy) test. Plan: handoff/crane-configurator-port/PLAN.md.
Done: matrix runner with minimiser, known-refusals list and ratchet (crates/novo-tests/tests/crane_matrix.rs); golden reports (5); nightly workflow crane-matrix.yml; privacy screen crane_privacy.rs (shape rules + private term list + sha256 lines); docs/testing/crane-option-matrix.md.
Done: lane P gate (PR 3150) swapped into gate(), ratchet rewritten 2026-12-18 17:50 UTC. Next: lower the ratchet as fixes land.
Open questions: screeners A/B answer pending; lane P gate signature pending.
