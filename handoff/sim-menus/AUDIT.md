# Audit of the simulation windows (2026-12-23)

Pictures in `audit/` (1366x768 and 1920x1080, motor starter example). Order is the order to fix.

| # | Window | Finding | Fix | Status |
|---|--------|---------|-----|--------|
| 1 | Simulate motor start | Setup: the load percentage field is cut off at the right edge; the inertia and kA fields have no row name; no shared label column | label column, one row per field | fixed |
| 2 | Safety functions | rows mix several names and controls; names do not share a column (Severity, Days per year, Devices in series, Input contacts) | setup grid, one name per row | fixed |
| 3 | Protective devices | at 1366 the sentence beside Close runs off the pane | wrap it onto its own line | fixed |
| 4 | Winch scenarios | number fields have two widths | one width | fixed |
| 5 | Fault scenarios | export buttons share a row with a long sentence | sentence on its own line | fixed |
| - | Live potentials, Drive run, Hoist run, Controller, PLC program, EMC check | no grouping or alignment fault seen in these states | none | |

Not covered: Safe distance and stop (the second view of Safety functions), and any window state that needs a run
beyond what the example project reaches. Airflow is part of the Heat panel (PR 3254).
