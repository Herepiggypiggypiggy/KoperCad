# Risk assessment (ISO 12100) roadmap

Scope: hazard register stored in the project, estimate before/after, link to safety functions, PDF.

Done (first PR): `novo_safety::Estimate` (four scales, class table, required SIL and PL), `novo_checks::risk` (stored register under `risk.assessment`, findings, apply to function), `novo_reports::risk` (PDF tables), window Check > Risk assessment (`check.risk`).

Next, in order:
1. Problems in the Issues list from the findings (new ProblemKind: needs lib.rs table, severity, label, key, golden fixture update).
2. Risk table on the Safety functions sheet and the handover pack (`8 Risk assessment.pdf`).
3. Life-phase checklist templates per example (conveyor, crane, filling line) so the lesson "Risk assessment in 15 minutes" can start filled.
4. Other estimation methods (plain 4x4 matrix) as a project choice.
5. Staleness: mark a function stale when its hazard estimate changes after the function was rated.

Open questions: licensed IEC 62061 / ISO 12100 copies to confirm the table and scales (everything is marked estimate until then).
