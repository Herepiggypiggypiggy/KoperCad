# PR 2055 evidence

Head cba0726da566b93241011ca3122898f79b7ba225, source at git cba0726da5 (see HEAD.txt and report.md).

Both sizes: 1366x768 and 1920x1080, `scripts/qa.sh --only alculations`.

| Run | Runs | Passed | Failed | Findings (all S4 layout hints) |
|---|---|---|---|---|
| This head | 16 | 16 | 0 | 9 |
| Clean main 53b5acb3c1 (no scenario 2170) | 8 | 8 | 0 | 14 |

Scenario 2170 (the new one) passes at both sizes with no findings and expects the full "needs inputs:" wording and "failing".
Pictures are not committed (repo stays small); they were produced at the same head.
