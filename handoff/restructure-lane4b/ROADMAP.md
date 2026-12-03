# Restructure lane 4B: app split part B

Scope: state extraction and folder moves for the feature areas of `novo-app/src/app/`, one area per PR, no behaviour change
(plan: handoff/codebase-map/RESTRUCTURE-PLAN.md, lane 4B, order by measured coupling in section 7).
Order: leaves (lesson, crane, assembly, template, standards, safety, calculations, cable, rail, addons, eplan, wire), then mid areas,
then the shared kernel interface, then view3d, cabinet, heat, commissioning last.
Per area: area folder `app/<area>/mod.rs`, state struct, methods on `&mut XState` where they stay inside the area, cross-area ones stay
`impl NovoApp` and are listed in the PR, tests move to `app/<area>/tests/`.
Proof per PR: identical test count, identical public items (scripts/public-items.sh), QA gate scenarios at 1366x768 and 1920x1080 vs clean main.

Next: wait for lane 4's published layout (handoff/restructure-lane4/), then start with the first leaf area.
