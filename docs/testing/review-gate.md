# Review gate

A pull request merges into main only with the commit status `review-gate` on its exact head.

- Program code, calculations, lessons and texts: a lead runs the merge gate (hidden codes on every changed line
  and picture, specific findings, test row). It posts the status on PASS.
- Documents and CI files only: a lead reads the whole diff and posts the status
  "docs/CI only, whole diff read by <lead>". The script refuses if any other file changed.

The script and the working rules are kept with the project files (`coordination/review-gate/`).
