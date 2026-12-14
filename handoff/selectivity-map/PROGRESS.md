2026-12-09 14:55 UTC engine, Map tab, Issues kind and tests written on claude/project-thread-mkbmbp; evidence and PR next
2026-12-09 17:30 UTC PR 2677 merged (head f4747918); follow-up branch claude/selectivity-pair-data: pair data on parts, CSV, exact-combination starter claim, tests pair_data.rs, QA 26780 and fixture pair-data.kopercad

## 2026-12-10 time selectivity (branch claude/selectivity-time)
Electronic trip unit read from device keys (`trip_unit`, `isd`, `tsd_s`, `ii`, `tr_s`, `icw_ka`...), Map cell "by time delay (estimate)", `ProjectDevice.short_time`, `Cell.by_delay/icw_ka`. Fixed a curve bug in `TripCurve::lsi`: above the short-time pickup the fast edge took the minimum of the long-time law and the delay, so a unit with a short tr tripped in milliseconds and hid time selectivity; the delay now governs. Tests `tests/time_selectivity.rs`, lib test in curves.rs. Maker data research: MAKER-DATA.md.

## 2026-12-10 voltage in pair rows
Rows carry `volts`; resolved per feeder voltage in `Study::report`, `SelectivityMap::build`, `starter_rows`. Tests tests/pair_voltage.rs, scenario 26800 with fixture pair-voltage (example pair_voltage_fixture).
