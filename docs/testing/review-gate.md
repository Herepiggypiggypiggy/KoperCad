# Review gate

A pull request merges into main only with the commit status `review-gate` on its exact head.

- Program code, calculations, lessons and texts: a lead runs the merge gate (hidden codes on every changed line
  and picture, specific findings, test row). The status is recorded on PASS.
- Documents and CI files only: a lead reads the whole diff and records
  "docs/CI only, whole diff read by <lead>". Documents means `docs/`, `handoff/`, `plans/`, the root `README.md`, `CLAUDE.md` and `RELEASE_NOTES.md`; CI
  means `.github/`. The workflow refuses every other file, and the files under `docs/` and `handoff/` that the
  program or a test reads. A change that makes code read another such file adds it to that list.

Cloud sessions cannot write commit statuses, so a lead records a pass by starting the "Review gate" workflow
(`.github/workflows/review-gate.yml`). The block catches a merge that skipped the review. It cannot catch a lead
who records a pass that never happened; the daily audit compares each status with the gate results.

The script and the working rules are kept with the project files (`coordination/review-gate/`).
