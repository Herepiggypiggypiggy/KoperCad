# Restructure gates G1 to G5

A restructure PR changes no behaviour (plan: `handoff/codebase-map/RESTRUCTURE-PLAN.md`). It proves that
with five gates, each one script (index in `scripts/README.md`). Run them from the PR's exact head and
paste the last line of each into the PR with the head sha.

| Gate | Command | Required for |
| --- | --- | --- |
| G1 build and lint | `scripts/gate.sh g1` | every PR |
| G2 tests | `scripts/gate.sh g2` (changed crates and dependants), once `scripts/gate.sh g2 --workspace` before READY | every PR |
| G3 public surface | `scripts/gate.sh g3` | crates with a public API |
| G4 QA gate | `scripts/gate.sh g4 --select --out /mnt/project-files/qa/<name>` (selective, see `selective-gate.md`); without `--select` the full list | `novo-app`, `novo-canvas`, `novo-editor`, `novo-view3d`, `novo-theme` |
| G5 golden outputs | `scripts/gate.sh g5` | reports, checks, pdf, interop, workflow, parts |

Reading the output:

- The last line is `GATE Gn: PASS`, `GATE Gn: FAIL` or `GATE Gn: SKIPPED (reason)`; the exit code is 0, 1 or 3.
  A PR that cannot show a gate says which one and why; a SKIPPED line is that statement.
- G2 also prints `TESTS passed=N failed=N ignored=N`. Run it on clean main (name the sha) and on the head:
  the numbers must match unless the PR moves tests, in which case it lists them.
- `--dry-run` prints what a gate would run. `BASE_REF=<sha>` changes the base G2 diffs against
  (default: merge base with `origin/main`).
- G3, G4 and G5 are built by the QA-gate lane (`scripts/public-items.sh`, `qa/gates/restructure.list`,
  `scripts/golden-outputs.sh`). Until those files are in the checkout the gate reports SKIPPED; the gate
  scripts start using them as soon as they exist, with no change here.
- G3 and G5 compare, never just print: G3 diffs the base's `pub` list with the head's, G5 runs `golden-outputs.sh --check`, which hashes the same outputs on the base commit (merge base with origin/main, in a temporary worktree) and on the head; both exit 1 on a difference. No hash file is committed (it conflicted on nearly every merge). A PR that is meant to change an output carries the label `golden-outputs-change` (or sets `GOLDEN_ALLOW_CHANGE=1` locally) and a line `Golden outputs changed: <file>, reason: <why>` in its description (CI checks the line with `scripts/gates/golden-reason.sh`): the differences are printed and the gate passes. `scripts/gates/test-gates.sh` checks that the gates fail when they should. The nightly run compares with the head of the previous scheduled run (any result) and passes an output change only for the files that a pull request merged since then, carrying the label, names in its `Golden outputs changed:` line (`scripts/gates/nightly-g5-base.sh`, `GOLDEN_ALLOW_FILES`); any other changed output fails; before 2026-12-21 it compared with the last green night, so one red night kept it red for good.
- Evidence (pictures, reports) goes to the project mount, never into `qa/`.

Per change, G4 runs selectively (`docs/testing/selective-gate.md`): only the areas the change touches plus a core, compared with clean main over the same scenarios (`scripts/qa-compare.sh`). The full list runs nightly on main and on demand. CI runs G3, G4 and G5 too, on demand: add the label `restructure-gate` to the pull request (it re-runs on every push while labelled), or start `.github/workflows/restructure-gate.yml` by hand. The QA part takes about 40 minutes and uploads `gate.md` (with the commit sha), timings and the summary as an artifact for 14 days, never into the repository.

CI already runs the G1 commands (`lint` job in `.github/workflows/ci.yml`) and the full test run, so a green
Linux CI is the same fact as G1 plus the workspace G2 on that head; the scripts are for running them before
pushing and for the numbers a PR must quote.
