# Safety documentation pack: roadmap
Scope: the documents a machine builder owes besides the circuit (research: handoff/research/safety-design-methods.md, gaps G1, G2, G8, G9, G10).
Done (PR 1): record `safety.doc` (machine limits, hazard register with risk graph before/after, requirements per function, validation records with staleness), generated test list, Dutch PDF pack, handover file 12, CSV exchange (export, import, parts data).
Next, in order:
1. Sibling lanes merge (SRS data model, risk module, validation/fault injection): move our record onto theirs, drop duplicates.
2. Table K.1 values and subsystem catalogue feed the calculation section (needs licensed 13849-1).
3. Safe distance and stopping time rows (G5) in the pack once that lane lands.
4. Per-function sheets with block detail (reuse `safety_sheets`) inside the pack.
5. Operating-instructions page: proof test interval and mission time list.
Open: SISTEMA .ssm/.slb are not openly specified; only ask IFA with Tadjiro's permission.
