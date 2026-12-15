2026-12-15 13:43 UTC Thread started: ALU-307 and ALU-314 requested.
2026-12-15 13:49 UTC Coordinator moved ALU-307 to the advanced power thread; told that thread nothing was started.
2026-12-15 14:05 UTC Looked at the real screens (BOM, Size enclosure, Parts Quality and Duplicates): no prices anywhere, so ALU-314 is written as three honest `early` lessons plus COST-LANE.md.
2026-12-15 14:25 UTC Found L1 (only roller-door opens as an `@example:<id>` lesson base) and A2 (Parts window covers the Learn card at 1920); rebased the lessons on roller-door.
2026-12-15 14:35 UTC Claims, lint, quality --strict, baseline, replay and drift green. Walks 31440 and 31441 pass at 1366 and 1920, 31442 passes at 1366 and stops at step 4 at 1920 (A2), 31443 real clicks pass at both sizes.
2026-12-15 14:55 UTC PR 2902 opened from head 4aeaa1d6; evidence on the mount qa/alu-314-4aeaa1d6/. Final walks: 31440, 31441 pass at both sizes, 31442 stops at step 4 at 1920 (A2), 31443 passes at both.
