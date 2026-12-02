# PR 2172 evidence

Code head c760ea11055a9b8357b5eb4203fa33ba94477641 (HEAD.txt); sizes 1366x768 and 1920x1080; check_layout in every run.

- 2061-heat-converged-shows-balance: pass at both sizes (report-2061-head.md), picture in shots/.
- 2060-heat-delta-says-levels-differ (longer waits): pass at both sizes (report-2060-head.md).
- 112-3d-heat-panel-row-and-advice (regression): pass at both sizes, source at git c760ea1105 (report-112-head.md).
- Guard: 2061 FAILS on clean main 3285a16a08 at both sizes, `Heat balance` not on screen (baseline-main-3285a16-2061.md, pictures shots/main-*).

Note: the 2060 and 2061 reports say "source at git 2375400910", the merge of main into this branch built before the scenario-only commit c760ea1; the Rust code is identical between the two (c760ea1 changes only qa/scenarios/*.qa), and 112 was built at c760ea1.
