# PR 2061 evidence

Head 7a280a7885a3e7fdf48fa107a71cdb276ee8a993, source at git 7a280a7885 (HEAD.txt, report.md).
Both sizes (1366x768, 1920x1080), `scripts/qa.sh --only routes`.

| Run | Runs | Passed | Failed | Findings |
|---|---|---|---|---|
| This head | 8 | 8 | 0 | 0 |
| Clean main (no scenario 2172) | 6 | 6 | 0 | 0 |

Scenario 2172 (Routes chips one per line) passes at both sizes with no layout finding.
Pictures stay on the working machine; the repo keeps only these files.
