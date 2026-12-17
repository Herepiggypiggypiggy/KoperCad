# Progress
- 2026-12-15: read PIPELINE, CURRICULUM, ADVANCED-PLANS and the research; placement sent to the Tin, Aluminium and Koper threads.
- 2026-12-15 13:55 UTC: The owner's standards rule received: every lesson held, list in HELD.md. No lesson files written.
- 2026-12-15 13:53 UTC: The owner lifted the hold: norm content only from norms we hold. Device linked, read 60204-1:2018 cl. 9 and 60204-32:2008 cl. 9/14, wrote two private summaries to handoff/norms/.
- 2026-12-15 14:10 UTC: batch 1 written (ctl-stop-wins, ctl-reversing-interlock, ctl-end-limit, ctl-brake-follows-drive), TIN-216 and path control-craft added, QA walks 29700-29703 generated. Waiting on the novo-app replay test build.

## 2026-12-15 batch 1 result
- Shipped: ctl-stop-wins (TIN-216 path control-craft). Real-input walk qa/scenarios/29710 (1366x768) passes; replay, quality, lint, drift, baseline, novo-learn and novo-cli tests pass.
- Drafts ctl-reversing-interlock, ctl-end-limit, ctl-brake-follows-drive were moved out of the repo (copies on the project mount under held-lessons/): the first needs its real-input walk, the other two need @example:hoist-basic fixed (limit does not cut its rail, brake coil energised at rest) and a `hoist-basic` arm in learn/mod.rs.
- Walk traps: click_device on a live sheet hits nothing, click_pin starts the wire tool (selection still happens); the Defects card Repair button is clipped under the Live and Inspector cards at 1366x768 (needs a scroll); "Do it for me" does not repair; a `not fault` check ticks when live is off, so repair checks need `live`.
- Next: ctl-no-restart, then walks for the held ones.
