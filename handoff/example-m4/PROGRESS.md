# Progress: M4

- 2026-12-08 19:xx UTC: MCC exported to a spec; G-wiring done (3 overlaps fixed with junctions), 5 entries, walkthrough (17 checks), goldens, README, scenario 26172; G-cabinet and G-heat stay partial (fill 32 %, heat margin 2.3 K, 27 of 30 devices with a limit).
- 2026-12-08: starter catalogue: `max_ambient_c` (estimated) for 15 parts; goldens of roller door and pump station rewritten because the project JSON changed.
- 2026-12-08: EMC as a spec: all 11 devices have parts, G-parts done, G-sim done (pump starter walkthrough), goldens, README, scenario 26173; G-checks (2 warnings) and G-wiring (10 open pins) left as documented.
- 2026-12-08: templates: README, goldens and Start centre command ids; G-docs and G-golden done for all three.

## 2026-12-09 final
Head db6cd015, evidence qa/pr2624-db6cd015/ on the mount (head, main, guard-head, guard-main, compare PASS, golden.txt, scorecard). CI green. Superseded: qa/pr2624-5d954e01, qa/pr2624-f299575c await delete OK.
