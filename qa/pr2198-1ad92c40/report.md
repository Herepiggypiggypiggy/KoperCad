# PR 2198 evidence

Code head 1ad92c4019d5ef147413c879fa199c2e0937903c (HEAD.txt); sizes 1366x768 and 1920x1080; check_layout in every run.

- 2063-heat-saved-result-is-the-solver-run: pass at both sizes, source at git 1ad92c4019 (report-2063-head.md); picture of the reopened Heat panel in shots/ ("Saved result", "Too hot: T1 reaches 96 C, 9 K over its air limit").
- 2057-heat-summary-survives-save-and-reopen (regression): pass at both sizes (report-2057-head.md).
- Guard: 2063 FAILS on clean main 8de6c39 at both sizes (`9 K over its air limit` not on screen, `1 K over its air limit.` on screen; baseline-main-8de6c39-2063.md, pictures shots/main-*).
