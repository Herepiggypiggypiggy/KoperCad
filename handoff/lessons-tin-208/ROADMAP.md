# TIN-208 Power and protection I: roadmap

Scope (coordinator brief): the four lessons cable-drop, short-circuit, protection-curves, single-line, per docs/learning/CURRICULUM.md, brief group G1 of handoff/research/advanced-lessons-brief.md. Safety part of TIN-207 belongs to the safety thread (...29cdNhBwQYrtWLav14cSaZ). Selectivity and coordination (ALU-307) belong to the advanced power thread (...4xahwMmVm1V3rzhTRY5kzJ).

Done
- tin208-cable-drop (11 steps), tin208-short-circuit (11), tin208-protection-curves (9), tin208-single-line (8). Path `tin-208`; programme TIN-208 points at it. Status `early` until a reviewer accepts the walks.
- Old lesson `protection-and-single-line` retired, replaced by tin208-protection-curves.
- App: `@example:pump-station` and `@example:motor-control-centre` now open as lesson bases (learn/mod.rs).
- Claims tests: crates/novo-app/src/app/lesson/claims_tin208_tests.rs (5 tests), registered in assets/lessons/claims.toml.
- Real-input walks at 1366 and 1920: qa/scenarios/29580..29583 and 29580b..29583b (QA split proposed to safety thread: they 29550-29579, this lane 29580-29599).

Next / open
- Flip status early -> ready when a reviewer accepts the evidence.
- Not written (outside the four named lessons, brief G1): transformer/busbar sizing, assembly heat. Ask coordinator who takes them.
- Engine lane wanted: a `wire_field` check and anchors for the wire panel and Electrical inputs; today 5+ typed steps per lesson are `manual`.
- Learn card plus Inspector are cramped at 1366 (Inspector shows only the first rows); see PR 2886 and 2893 area.
