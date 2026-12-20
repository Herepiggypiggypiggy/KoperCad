# Re-walk 2 (build 4) rows for ALU-304: what was done

Rows from `handoff/lesson-walk-literal/FINDINGS.md`, section "Re-walk 2, build 4". Branch `claude/alu-304-rewalk2`.

## Fixed in this PR
| Row | Fix |
| --- | --- |
| R2B44-1, R2B45-1, R2B46-2, R2B47-1, R2B66-2 (expand-state trap) | A header anchor now ticks only when the click leaves the row open (`validation_ui.rs`: `clicked() && body_returned.is_some()`); the how lines say that an open row needs a second click; the technical-file plan step says to keep the plan open. |
| R2B46-1 | New anchor `safety.test.fault_weld` on the first welded-output test of a device; pre-test steps 5 and 6 point at it. |
| R2B66-1, R2B43-3 | faults step 6 ticks on `validation { test = "fault", outcome = "not_applicable", with_note = true }`, not on a click in the Note box (new `with_note`, `with_by`, `with_measured` in the validation check). |
| R2B45-2 (typed digit) | By and Measured steps tick on the saved value; the text says to press Enter (the window stores an edit once nothing is focused). The lost first character itself is an app item (see below). |
| R2B43-1, R2B43-4 | Plan title reads "0 of 6 passed · 1 not applicable"; the predict options no longer quote the title. |
| R2B43-2 | faults step 5 says the reason is written in the next step, and step 6 requires a written reason. The app still counts a bare Not applicable as done (app item). |
| R2B43-6 | faults step 3 says the fault rows start with "Fault:". |
| R2B43-8 | faults step 6 says the date fills in itself and By is the learner's to add. |
| R2B44-3, R2B45-6, R2B46-5 | predict options balanced in length. |
| R2B44-4 | test-plan step 7 says the function is category 1, one channel. |
| R2B46-6 | pre-test step 7 says this one-channel example shows no green line. |
| R2B47-2 | technical-file step 4 names the real file location. |
| R2B47-3 | the window's "Export one sheet per function (PDF)" button now counts as the command `export.safety_sheets`. |

## Not changed, with the reason
- R2B45-8: alu-304-faults needs alu-304-record, and the record card says the faults come next. No mismatch.
- R2B43-9, R2B47-4: LOW wording about pre-tests; the pre-test lesson now carries it.

## App items (not in this PR)
R2B45-2 first typed character lost after a click; R2B43-5, R2B66-5, R2B44-2, R2B46-7 Safety window height and scroll; R2B43-7 and R2B46-4 angle bracket and wording in app text; R2B45-3 Failed accepted with By empty; R2B43-2 bare Not applicable counts as done; R2B45-4 25 px boxes; R2B45-5 ring on the wrong row; R2B45-7 title/red row; R2B66-3 Next moves, auto-advance; R2B66-4 empty Done card; R2B43-... auto-advance inconsistencies (R2B44-5).
