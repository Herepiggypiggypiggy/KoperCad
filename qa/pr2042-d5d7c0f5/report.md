# PR 2042 evidence, head d5d7c0f5

Built from this head. All runs pass; nothing needed baselining on clean main.

| Batch | Scenarios | Sizes | Result |
|---|---|---|---|
| A (report-A.md) | 186716 (Tag letters, contactor -Q), 1702 and 186717 (warning triangle opened, sentence read), 186718 (search focus on open, New part refuses a negative size), 186719 (tag letter change is one named Undo) | 1366x768 and 1920x1080 (186717 at 1920 only, 186718 and 1702 at 1366 only) | 7 runs, 0 failed |
| B (report-B.md) | 1799, 186710, 621, 1584 (search, Escape, keyboard) | both | 6 runs, 0 failed |
| C (report-C.md) | 727, 7373, 9201, 701, 1581 | both | 10 runs, 0 failed |
| D (report-D.md) | 1582, 1583, 1955, 2008, 61, 742, 743 | both | 12 runs, 0 failed |

The S4 "controls may overlap" findings are the start screen behind modal dialogs and docks that stack on purpose, as on clean main. Pictures of batch A (the new and changed scenarios) are in this folder under shots/ because the shared mount refused writes (input/output error); batches B to D passed with check_layout and their reports are report-B.md to report-D.md.
