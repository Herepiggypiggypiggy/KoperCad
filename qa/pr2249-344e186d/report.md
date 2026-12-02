# Evidence: QA scenarios 2041, 2042 and 1860-heat-door-seal-filter-mat

source at git 344e186d966f8d32e9834c8edc3a0cffbf54e8c5 (test-only change; no code differs from main 3bcc405e5673bafffe129b89c9e2161e452bbdef)

- 2041 (1366x768) and 2042 (1920x1080) pass: head/report-2041-2042.md. The stale slider click is replaced by Play then Pause, which stops near the start of the heat-up (8 min of 60 in the picture); the scenario now also expects "under its air limit".
- 1860-heat-door-seal-filter-mat (1920x1080) passes: head/report-1860.md (the one S4 layout-maybe note is an existing docked-panel overlap). The second scroll that hid the "Dust on it" row is removed and the panel is scrolled back before the filter menu.
- On main: 2041 fails (baseline/report-2041-main.md, 1366x768), 2042 fails (baseline/report-2042-main.md, 1920x1080) and 1860 fails (baseline/report-1860-main.md, clean main 98761a7a).
