2026-12-08 09:35 UTC thread started: examples' cabinets mostly empty (the owner screenshot, latest-build 240fd27e).
2026-12-08 09:50 UTC root cause measured on main 8b65980 and sent to the coordinator.
2026-12-08 10:20 UTC engine fix (rails and ducts start at first device), fit API, guard test.
2026-12-08 11:10 UTC test fallout fixed, scenario 26103 written.
2026-12-08 12:30 UTC cooling instead of a stretched box (heat sweep pair stored as vents and fans), replan slack removed; tests, clippy, goldens green.
2026-12-08 14:45 UTC EMC added to the guard (all 14 devices placed on head, plate 550 x 900); gate on f7d172a1 and clean main d5c1420e: 114 runs each, 0 failed, same 30 findings; guard scenario fails on main.

- Merged main twice (examples moved to novo-examples). Cooling pair stored by plan_cabinet; scorecard heat gate reads it via gallery::cooled_scenario. Head 45c9c458: gate 114/0 failed on head and clean main (14d54c40), guard 26103 fails on main. Evidence /mnt/project-files/qa/pr2592-45c9c458/. Limitation: Place all packs ~2x looser than area-ideal, so P3 fill 35-60% / 1.3x thresholds need a denser planner (follow-up).
