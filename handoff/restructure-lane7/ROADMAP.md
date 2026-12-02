# Restructure lane 7: QA gate and safety net

Scope (plan: handoff/codebase-map/RESTRUCTURE-PLAN.md lane 7). No product code behaviour change.
1. Unique scenario numbers, alias file, INDEX.md, uniqueness test (PR 1).
2. qa/gates/restructure.list, about 60 scenarios, proven at both sizes on clean main, plus a guard that fails it (PR 2).
3. scripts/golden-outputs.sh (G5) and scripts/public-items.sh (G3) (PR 3).
Open: Windows story is bash (Git for Windows, per user) for every script; no admin rights.
