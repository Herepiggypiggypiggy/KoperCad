# Safety validation: handoff
Branch claude/project-thread-1ez2t3 (repo kopercad). Code: crates/novo-checks/src/validation.rs, tests in crates/novo-checks/tests/safety_validation.rs, UI crates/novo-app/src/app/safety/validation_ui.rs, app test in calculations/window_tests.rs.
Traps: tag names in sim pins need full tags (`full_name`), short tags work only in Defect names. Start buttons are found heuristically; "Start with" overrides. New project info key `safety.validation` (not in golden unless stored).
Evidence for the PR (QA scenario, both sizes) goes on the mount only; routed via the coordinator.
