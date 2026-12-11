2026-12-09 11:15 UTC thread started, ladder planned and approved by the coordinator.
2026-12-09 11:50 UTC found the one-enclosure limit (8 feeders / ~200 wires, OverfullDuct); multi-section builder thread started separately.
2026-12-09 12:20 UTC ventilation unit and water treatment plant built, registered, gates run.
2026-12-09 12:50 UTC PR 2662 (draft) pushed; app, examples, workflow, theme tests and clippy pass; QA 26240/26241 pass at 1366 and 1920 on code sha aa634357 (evidence qa/pr2662-aa634357/ on the mount); marked ready.
- 2026-12-09: golden refresh for ventilation and water (#2685) and the production hall MCC (#2692, large tier: 21 motor feeders, 11 direct, 10 on drives, 15 pages, Steel 1200x2000x500) merged. 22 feeders made the plate 35 % oversized for the cabinet gate (planner packs about 2x looser than area-ideal), so the hall stops at 21.
- 2026-12-10: process site (#2729) merged. Star-delta starters added to the process site as +CAB9 (PR 2772, 51 motors, 45 sheets, walkthrough star-delta.json, scenario 26250).
- 2026-12-11: star-delta (#2772) merged. PLC and I/O section +CAB10 added to the process site (4 cards, 36 channels).
