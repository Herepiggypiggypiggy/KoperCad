# Restructure lane 9: CI and scripts

Scope (plan: handoff/codebase-map/RESTRUCTURE-PLAN.md lane 9, amended by the coordinator). No behaviour change; CI behaviour, the evidence guard (lane 0) and per-user no-admin tooling stay as they are.
1. PR 1: scripts/README.md index, scripts/gate.sh and scripts/gates/g1..g5 (one script per gate, G3/G4/G5 call lane 7's files when present), docs/testing/restructure-gates.md.
2. PR 2: workflow dedupe: the Windows "failing tests in the job summary" step (ci.yml and windows-pr.yml) into one script; the controllers add-on job (ci.yml and package-windows.yml) into a composite action; scripts/latest-build moved out of scripts/.
3. PR 3: QA gate as a CI job for restructure PRs, after lane 7's qa/gates/restructure.list merges.
Not touched: qa-evidence-guard.yml (lane 0).
Open: .ps1/.sh twin tests (sign-addon, ask-claude-eval) after PR 2.
Carry into PR 2 (Main B nits on #2235): (1) g2-tests.sh: capture `cargo metadata` output first, exit 1 when it fails or the dependants list is empty (today it would say SKIPPED); (2) `gate.sh list` prints a full one-line summary per gate, not a cut first comment line.
