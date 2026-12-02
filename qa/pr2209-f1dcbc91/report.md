# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 8 run(s): 8 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796217492 (unix time), source at git ad13d13230.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Review notes: write a note on the page, see it in the panel and the status bar (190-review-notes-page-note) | Schematic | 1366x768 | pass | - | 3 |
| Review notes: write a note on the page, see it in the panel and the status bar (190-review-notes-page-note) | Schematic | 1920x1080 | pass | - | 3 |
| Review notes: right click on empty canvas adds a note at that spot (191-review-notes-right-click) | Schematic | 1366x768 | pass | - | 2 |
| Review notes: right click on empty canvas adds a note at that spot (191-review-notes-right-click) | Schematic | 1920x1080 | pass | - | 2 |
| Review notes: resolve, reply, reopen and filter the list (192-review-notes-filter-resolve) | Schematic | 1366x768 | pass | - | 3 |
| Review notes: resolve, reply, reopen and filter the list (192-review-notes-filter-resolve) | Schematic | 1920x1080 | pass | - | 3 |
| Review notes: printed as bubbles and a list in the PDF, and in the handover package (193-review-notes-pdf-handover) | Reports | 1366x768 | pass | - | 4 |
| Review notes: printed as bubbles and a list in the PDF, and in the handover package (193-review-notes-pdf-handover) | Reports | 1920x1080 | pass | - | 4 |

## Files kept

Exports the run wrote, copied next to this report:

- `files/193-review-notes-pdf-handover-1366x768-Motor_starter__example_.pdf`
- `files/193-review-notes-pdf-handover-1366x768-10_Review_notes.pdf`
- `files/193-review-notes-pdf-handover-1920x1080-Motor_starter__example_.pdf`
- `files/193-review-notes-pdf-handover-1920x1080-10_Review_notes.pdf`

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
