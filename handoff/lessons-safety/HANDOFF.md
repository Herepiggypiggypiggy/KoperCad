# Safety lessons handoff
Lessons: assets/lessons/safety-* (Dutch twins), paths safety-fundamentals (LEA-107) and machine-safety-1 (TIN-207), claims in lesson/claims_safety_tests.rs, walks 29550-29554. PR 2967 branch claude/safety-lessons-lea107-tin207.
Example: examples/estop-machine (id estop-machine, =ESM +CAB), PR 2996 branch claude/estop-machine-example, scenario 29960. Stored function ships meeting PL d (gallery test needs zero check warnings); lessons degrade it with set_safety. Built-in sim does not simulate the safety relay, so no walkthrough.
Evidence: /mnt/project-files/qa/pr2967-11a3c24b/, pr2996-599f4eef/. Nine regenerated walks of other lessons fail on main too (FINDINGS.md WK-01..09).
Collision: PR 2965 adds LivePole/Page arms too; 2967 merges first, 2965 rebases.
Traps: qa-gate list files take bare scenario names; touch novo-app/build.rs after switching worktrees; disk fills (delete incremental, test binaries); golden-outputs needs GOLDEN_ALLOW_CHANGE=1 when a command is added; a new gallery example touches ~20 files (see the commit of 2996).
