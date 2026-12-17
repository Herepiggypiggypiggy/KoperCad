# Progress: M2 machine examples

2026-12-08 19:10 UTC thread started; read pipeline, M1 handoff, scorecard (cranes 4/12 gates).
2026-12-08 20:10 UTC spec extended (pin-named further symbols, properties, add-on blocks, device text props); cranes round trip.
2026-12-08 20:40 UTC cranes built from spec folders; wiring, sim, golden, outputs, docs green; template README and command.
2026-12-08 21:00 UTC local commit b883a14 on #2621; trial merge with #2592 gives heat margin 21.6 K. Waiting for both merges.
2026-12-08 21:20 UTC merged main (#2626); phase monitoring relay cog (-B1, lamp -H1, PH_OK interruption gates the main contactor rung) in both cranes; walkthrough 18 checks incl. phase loss.
2026-12-08 22:00 UTC safety relay cog (-K1, two-channel -S0, reset -S1, lamp -H2) in both cranes; walkthrough 22 checks. Spare contacts 23/24/33/34 of iec|nfpa/safety/relay marked optional (spare, as design checks allow).
2026-12-09 crane cabinet fits stock 600x1800 box with fan pair; live tests press reset and allow cogs; goldens refreshed; baseline holds; pushed bdd1e3a; QA evidence and PR next.
