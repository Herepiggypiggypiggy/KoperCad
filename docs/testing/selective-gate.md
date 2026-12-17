# The selective QA gate

The full QA gate (`qa/gates/restructure.list`: 64 scenarios, 114 runs at 1366x768 and 1920x1080, about 45 minutes) was
built as a safety net for the restructure. Run twice per change (the head and clean main), most of it is
irrelevant: a tool bar fix does not need the heat or parts runs. The selective gate runs the scenarios of the
areas a change touches, plus a small core, and keeps the full gate as a safety net on main.

## The rule for a pull request

Run in a scratch folder (outside the repository and off the mount), compare there, and copy only the reports to
the mount. `qa-compare.sh` needs `results.json`; the evidence on the mount must not contain `results.json`, logs or
`app.log` (the evidence rule).

1. Select and run on the head:

   ```
   scripts/qa-gate.sh --select --out /tmp/qa-pr<N>/head
   ```

   `--select` takes the files changed since the merge base with `origin/main` (add `--base REF` to choose another
   base), asks `scripts/qa-select.sh` what must run, runs it, and writes `selected.list` (the scenarios) and
   `selection.txt` (each file, the rule that took it and the areas) next to `report.md`, `results.json` and
   `gate.md`. The first line of `gate.md` says `Selective QA gate (selective)` or, when a shared file forced the
   whole list, `Restructure gate`.

2. Run the same scenarios on clean main (a clean checkout of main) and compare:

   ```
   scripts/qa-gate.sh --list-file /tmp/qa-pr<N>/head/selected.list --out /tmp/qa-pr<N>/main
   scripts/qa-compare.sh /tmp/qa-pr<N>/head /tmp/qa-pr<N>/main | tee /tmp/qa-pr<N>/compare.txt
   ```

   `qa-compare.sh` lists findings and failed runs sorted, and says NEW, FIXED or SAME against main for the
   scenarios both ran. It exits 1 when the head has a failed run or an S1 to S3 finding that main does not have
   (S4 "may overlap" notes are listed, never blocking). Name the main sha in the report.

3. Copy to `/mnt/project-files/qa/pr<N>-<sha8>/` only: `head/` and `main/` with `report.md`, `gate.md`,
   `selected.list`, `selection.txt`, `timings.tsv` and the screenshots under `shots/` (not `results.json`, `logs/`,
   `app.log`), plus `compare.txt`, `HEAD.txt` and a `README.md` naming the head and main shas. Put the `gate.md`
   first line, the `qa-compare.sh` result and the sha of the head in the pull request. The rest of the evidence rule
   is unchanged (1366x768 and 1920x1080, `check_layout`, a guard scenario that fails on main for a bug fix).

A change that no scenario can notice (docs, handoff, tests, scripts that are not QA) selects nothing:
`--select` says so and passes, so say that in the pull request instead of showing a run.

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

The full gate no longer runs on every change. It runs:

- every night at 03:00 UTC on main, in `.github/workflows/restructure-gate.yml` (job `G4 QA gate`; the artifact
  `restructure-gate-qa` has `gate.md` with the sha, `timings.tsv` and the report, kept 14 days). GitHub's Linux runner
  has Xvfb and a software Vulkan driver, which is what the gate needs, so no GPU is required;
- by hand: `scripts/gates/g4-qa-gate.sh --out DIR` (no `--select`), or Actions > Restructure gate > Run workflow;
- on a pull request that carries the label `restructure-gate`, as before (restructure pull requests keep using it).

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

Run `scripts/qa-evidence-check.sh /mnt/project-files/qa/pr<N>-<sha8>` (add `--fix` to delete app.log, other logs and results.json). It checks full shas in HEAD.txt and MAIN.txt, that compare.txt is real qa-compare output ending in RESULT: PASS, that golden.txt says all outputs match, that both window sizes are present, and that no banned files are left. These were the usual reasons for NOT READY.
