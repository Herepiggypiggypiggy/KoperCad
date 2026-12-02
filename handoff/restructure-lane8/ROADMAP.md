# Restructure lane 8: dead code and duplicates

Scope from RESTRUCTURE-PLAN.md section 7 and graph/whole-workspace-REPORT.md. No behaviour change.

1. Unused functions: remove those the compiler and grep prove unused (PR for 14 done). Keep scripting, QA and
   documented API, and constructors/accessors that complete a type.
2. Duplicates: novo-reports dependency list (done); hoist_run LiveCircuit vs novo-sim PlantPort (next);
   three complex types (waits for a shared home, see HANDOFF); novo-machine helpers x4; novo-interop draw helpers.
3. novo-cfd solver.rs vs solver/steady: findings reported, no change (see HANDOFF).

Rules: at most 2 open PRs per lane; one theme per PR; even PR number to even lead and Main A, odd to odd.
