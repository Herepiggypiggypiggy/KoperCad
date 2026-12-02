# PR 2169 evidence

Program source at git c1b8d9ba15ec5e97feb0cb2c71d9f5e603a4a343 (see HEAD.txt), sizes 1366x768 and 1920x1080, check_layout in every run.

- 2060-heat-delta-says-levels-differ: pass at both sizes (report-2060-head.md); picture in shots/.
- 112-3d-heat-panel-row-and-advice (regression): pass at both sizes (report-112-head.md).
- Guard: the same scenario FAILS on clean main f7cc2729e8 at both sizes, `not your edit` not on screen (baseline-main-f7cc272-2060.md, pictures shots/main-*).
