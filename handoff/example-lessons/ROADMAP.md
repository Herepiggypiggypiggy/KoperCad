# Roadmap: lessons and docs for spec-built examples (M5)
Done: `@example:<id>` lesson project ref (roller-door), lesson "read-an-example", docs/examples/BUILDING.md, door README link.
Next: as pump, crane, plants and MCC become spec-built, point lessons at them (add ids to the match in `open_lesson_project`), add a README per example, keep `every_shipped_lesson_replays_alone_on_a_fresh_app` green.
Open: motor starter stays imperfect until the owner decides; do not change it.

## After the next example PRs merge (drafts at 2026-12-08 20:02Z)
- #2625 M3 (conveyor-line, bottle-filling-line, plc-cabinet) and #2624 M4 (motor-control-centre, emc, pump-station, templates): both draft, still changing, and #2624 edits `assets/lessons/emc-net-classes/project.json`. Do not build on them until merged.
- Then: add their ids to the match in `open_lesson_project` (`crates/novo-app/src/app/learn/mod.rs`), check lessons that quote their data (claims tests, `emc-*`, `plc-*`, `conveyor-line`) still replay, extend the table in `examples/README.md`, link READMEs from lessons, rerun `every_shipped_lesson_replays_alone_on_a_fresh_app`.
- M2 crane PR follows #2621.
