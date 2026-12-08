# Selective QA gate: handoff
Branch claude/project-thread-3hg3vu (repo kopercad). See PROGRESS.md for the PR number.
How it works: docs/testing/selective-gate.md. Pick: `scripts/qa-select.sh --explain`. Run: `scripts/qa-gate.sh --select --out DIR`; main side: `scripts/qa-gate.sh --list-file DIR/selected.list --out DIR2`; compare: `scripts/qa-compare.sh DIR DIR2`.
Tests: `scripts/gates/test-select.sh` (CI lint job runs it). Real-case file: qa/gates/select-cases/pr2594-bottom-tool-bar.files.
Traps: first matching rule wins in selective.map; a new file under crates/novo-app/src needs a rule (check fails otherwise); an area needs a scenario in restructure.list or areas.list; qa/gates/* and the QA scripts force the full gate.
Reviewers must accept the new evidence rule only after it merges; the coordinator tells them.
