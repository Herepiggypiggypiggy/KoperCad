# Selective QA gate: roadmap
Scope: the per-change QA proof runs only the scenarios of the areas the change touches plus a core; the full 64-scenario gate runs nightly on main.
Done: selector `scripts/qa-select.sh`, map `qa/gates/selective.map`, `core.list`, `areas.list`, `qa-gate.sh --select/--list-file`, `qa-compare.sh`, nightly full run in `restructure-gate.yml`, CI check, docs `docs/testing/selective-gate.md`.
Next: after real use, tighten rules that over-select (frame, rail) and add a rule for every miss the nightly run finds; measure real times and refresh `qa/gates/timings.tsv`; a PR comment bot is NOT wanted (never contact anyone on GitHub without permission).
Open: validation here was by selection only (PR 2594's change selects 9202 and 2032); nobody has run the selective gate end to end on a box with a screen yet.
