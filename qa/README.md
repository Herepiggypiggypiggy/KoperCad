# QA scenarios

Scenario files (`*.qa`) for `scripts/qa.sh` / `kopercad-cli qa run`. How to write
one, the step list, the checks and the report format are in
`docs/testing/qa-suite.md`. Add a file here and it runs with the rest.

Only `scenarios/`, `fixtures/`, `replay/`, `gates/` and this file live here. Evidence from runs goes to
the project mount, not the repository (`docs/testing/qa-suite.md`, "Where evidence lives");
old `qa/pr<N>-<sha8>/` paths named in `handoff/` are now under `/mnt/project-files/qa-archive/`.
