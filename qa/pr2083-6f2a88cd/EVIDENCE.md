# PR 2083 evidence
- report-47.md, report-9528.md: scenarios 47-export-files-wiring-dxf-change-report and 9528-job-flag-change-report, 1366x768 and 1920x1080, all pass, "source at git 6f2a88cd".
- Before-state (clean main 8446dafa): scenario 47 PASSED there in two runs here, so the scenario does not reliably catch the bug (its typing and Enter timing differs). The bug is shown by probe-issue-focus.qa (Cabinet, Issue revision, type text): BEFORE picture on 8446dafa shows the field still empty with the hint "Motor M3 added"; AFTER picture on 6f2a88cd shows the typed text. 47 was red earlier on main 039e75d9, before main moved.

## Scenario 2190-issue-revision-field-takes-typing (added to qa/scenarios)
Guards the fix: expects the typed text on screen and the hint gone, at 1366x768 and 1920x1080.
- report-2190-before-8446dafa.md: FAILS at both sizes on clean main 8446dafa ("Test change for the change report" not on screen).
- report-2190-after.md: passes at both sizes on the fix (code identical to 6f2a88cd; the checkout had only evidence commits on top, source at git 1a100540).
