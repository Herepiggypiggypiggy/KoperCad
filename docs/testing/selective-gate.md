# The selective QA gate

The full QA gate (`qa/gates/restructure.list`: 64 scenarios, 114 runs at 1366x768 and 1920x1080, about 45 minutes) was
built as a safety net for the restructure. Run twice per change (the head and clean main), most of it is
irrelevant: a tool bar fix does not need the heat or parts runs. The selective gate runs the scenarios of the
areas a change touches, plus a small core, and keeps the full gate as a safety net on main.

## The rule for a pull request (owner decision 2026-12-17, replaces the clean-main comparison)

A pull request shows:

1. **CI** green on the exact head (hosted, or `handoff/local-ci` when hosted CI is stuck for more than 2 hours).
2. **Its own scenarios**: the scenarios the pull request adds or changes under `qa/scenarios`, run at 1366x768 and
   1920x1080 on the exact head, plus any extra scenario you name with `--also` (a guard that fails without a bug fix).
3. **Golden outputs only when the pull request changes outputs** (`--golden`, and the `golden-outputs-change` label).

One command builds the folder and checks it:

```
scripts/qa-evidence-build.sh <PR number> [--also qa/scenarios/<guard>.qa] [--golden]
```

It writes `/mnt/project-files/qa/pr<N>-<sha8>/` (`HEAD.txt` with the full sha, `BASE.txt`, `README.md`, `gate.md`,
`report.md`, `summary.md`, `selected.list`, `timings.tsv`, at most 20 loose key pictures and the rest in
`shots.tar.gz`; never `results.json`, logs or `app.log`) and runs `scripts/qa-evidence-check.sh` on it. A pull request
that adds or changes no scenario gets a README that says so and needs no run (a behaviour change should still bring a
scenario). `--repack FOLDER` fixes a folder with too many loose pictures. Name the folder and the head sha in the
pull request.

What is **not** asked of a pull request any more: a run of the selected areas, a second run on clean main, and
`qa-compare.sh`. Those cost about 40 minutes per side and mostly found what the nightly gate finds anyway. The full
gate on main is the safety net (next section); a red night opens an issue that names the scenario and the pull requests
merged since the last green night, and the owner of the suspect change fixes it. `scripts/qa-gate.sh --select` and
`scripts/qa-compare.sh` stay available for a lead who wants the old comparison for a risky change; `qa-compare.sh`
still needs `results.json`, so run it in a scratch folder, not on the mount.

## What gets selected

`scripts/qa-select.sh` reads three files in `qa/gates/`:

| File | What it holds |
| --- | --- |
| `selective.map` | One rule per line: a path glob, then the areas it touches (or `none`, `core`, `refs`, `full`). First match wins. Groups (`@chrome`, `@cabinet`, `@check`, `@reports`, `@sim`, `@frame`) are lists of areas. |
| `areas.list` | Extra scenarios per area (`[Area]` then file names), for areas that `restructure.list` covers thinly or not at all. |
| `core.list` | The core that runs for every change that touches the app: start, workspaces, menus, command search, a golden project, the export journey, reopen, hostile resize, an empty project, the regressions scenario (about 8 minutes). |

Areas are the `@area` header of the scenarios (`qa/scenarios/INDEX.md` lists them). A touched area runs the
scenarios of `restructure.list` that carry that `@area`, plus the `areas.list` extras of that area. On top of that the
scenario files the change adds or edits always run.

Falls back to the **full** list (`restructure.list`), on purpose, for:

- a file that everything can notice: `novo-core`, `novo-canvas`, `novo-storage`, `novo-util`, `novo-theme` (except
  `icons.rs`), `novo-cli` (it holds the QA runner), `Cargo.toml`/`Cargo.lock`, `app.rs`, `lib.rs`, `gpu.rs`,
  `control.rs`, the command table `actions.rs`, the QA scripts and `qa/gates/*`;
- a file that no rule knows (the safe default): a new file under `crates/novo-app/src` fails
  `scripts/qa-select.sh --check`, which CI runs, until it gets a line in `selective.map`.

A fixture or replay file under `qa/fixtures` or `qa/replay` selects the scenarios that name it and the Hostile
ones (a new fixture shifts their random seeds).

Look at what a change would run, without running anything:

```
scripts/qa-select.sh --explain                 # files changed since the merge base, with the reason for each
scripts/qa-select.sh --files FILE --explain    # a list of file names, e.g. a PR's file list
```

`--explain` ends with the number of scenarios and runs and a rough time (from `qa/gates/timings.tsv`).

## Keeping the map right

- New file or folder under `crates/novo-app/src`: add its line to `selective.map` in the same pull request (CI fails
  otherwise). Name the areas whose scenarios would notice a break in it; fewer areas is faster, a missing area is a
  hole.
- New area, or an area with no scenario in `restructure.list`: add one or two cheap scenarios under `[Area]` in
  `areas.list`. `--check` fails for an area with nothing to run.
- A bug that the full gate found in an area the map did not select is a map defect: fix the rule in the same pull
  request that fixes the bug. `scripts/gates/test-select.sh` holds the real case that started this (PR 2594, bottom
  tool bar: the full gate failed 9202 and 2032; the map alone selects both, see `qa/gates/select-cases/`).
  Add a case file for the next one.
- Scenario numbers, sizes and the `INDEX.md` rules are unchanged.

## The safety net: the full gate on main

The full gate does not run on pull requests. It runs:

- every night on main (started at 21:05 UTC, fallback schedule 22:10), in `.github/workflows/restructure-gate.yml` (job `G4 QA gate`; the artifact
  `restructure-gate-qa` has `gate.md` with the sha, `timings.tsv` and the report, kept 14 days). GitHub's Linux runner
  has Xvfb and a software Vulkan driver, which is what the gate needs, so no GPU is required;
- by hand: `scripts/gates/g4-qa-gate.sh --out DIR` (no `--select`), or Actions > Restructure gate > Run workflow;
- on a pull request that carries the label `restructure-gate`, as before (restructure pull requests keep using it).

A red night (or a red manual run on main) opens a GitHub issue "Nightly gate red <date>" through
`scripts/gates/nightly-report.sh`: the failing scenarios, the pull requests merged since the last green run, and a link to
the run. A second red run the same night comments on that issue. Close it when a nightly run is green again.
A red night means a change got through the selection. The first thing to do is look at which pull requests merged
since the last green night, find the scenario's area, and fix the rule in `selective.map` together with the bug.
Leads run the full gate by hand before a release, and after a merge of a change that the map sent to `full`.

## Numbers

Over the 21 most recent merged pull requests (checked when this was built, estimates from `qa/gates/timings.tsv`):
one (tests and docs only) selected nothing, one fell back to the full list (45 minutes), and the other 19 selected
11 to 29 minutes, median about 20, against 45 for the full list. The core alone is about 8 minutes. A change to the
window framework (`frame.rs`, `panel.rs`, `panel_dock.rs`) or the bottom tool bar still selects about 40 scenarios,
because every workspace shows them. The estimate prints with `--explain`. The head and main sides can run at the
same time on two checkouts, which halves the wall time again.

## Check the evidence folder before review

`scripts/qa-evidence-build.sh` runs `scripts/qa-evidence-check.sh` at the end. Run the checker by hand on a folder made another way (add `--fix` to delete app.log, other logs and results.json). It checks the full sha in HEAD.txt, README.md, that the pull request's scenarios ran at both window sizes with exit code 0 (or that the README says none were added or changed), that golden.txt, when there is one, says all outputs match, that there are at most 24 loose pictures, and that no banned files are left. Older folders with MAIN.txt and compare.txt still pass. These were the usual reasons for NOT READY.
