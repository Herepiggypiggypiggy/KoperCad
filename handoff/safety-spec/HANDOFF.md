# Handoff: safety spec

Branch claude/project-thread-h46nae (kopercad). Research: handoff/research/safety-design-methods.md on the project mount.
Code: crates/novo-checks/src/safety_spec.rs (pure), tests crates/novo-checks/tests/safety_spec.rs, UI crates/novo-app/src/app/safety/functions.rs (`spec_section`), report rows in crates/novo-reports/src/safety.rs.
Storage: optional `spec` inside the stored function JSON (skipped when none, so old files and the golden fixture are unchanged).
Findings: Conflict (spec vs design) and Missing (not written yet); level conflicts use ProblemKind::SafetyLevelNotMet, the rest SafetyBinding.
Traps: findings text containing "achieves" selects the level kind; golden fixture untouched; run scripts/fmt.sh; test changed crates only.
Honesty: UI and docs say it is written by the user and compared for agreement; 2015 simplified method, 2023 asks for more.
