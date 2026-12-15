# Held lessons (standards rule, Tadjiro 2026-12-15 13:51Z)

Rule: no lesson whose content rests on a standard we have no readable copy of. Readable today (own summaries in
`handoff/norms/`): IEC 60204-1:2018 clauses 16, 17, 18.1, Annex I, 5.1, 13.1; IEC 60204-32:2008 docs and marking;
ISO 13850; IEC 60947-2; IEC 61439-1; NEN 1010 ch. 41-43, 44, 52-55, parts 6-8. Everything else below is held.

| Lesson (working id) | Level | Waits on |
| --- | --- | --- |
| ctl-fail-safe-stop (NC chain, stop overrides start, no automatic restart, reset edge-triggered) | TIN-216 | IEC 60204-1:2018 cl. 9 (control circuits and functions, stop categories), ISO 13849-1 |
| ctl-interlock (electrical and mechanical interlock, reversing, dead time) | TIN-216 | IEC 60947-4-1 (mirror contact, mechanical interlock), IEC 60204-1 cl. 9 |
| ctl-permit-chain (hoist limits, brake release, overload permits) | TIN-216 | IEC 60204-32 hoist control clauses (read only docs so far), EN 15011, EN 14492 |
| ctl-sequencing (start order, proving feedback, stop in reverse) | TIN-216 | IEC 60204-1 cl. 9 |
| ctl-io-list (spares, PNP/NPN, NC fail-safe inputs, naming) | TIN-216 | IEC 81346 for the naming part; IEC 61131-2 for input types |
| ctl-24v-budget (PSU headroom, MCB vs electronic breaker, redundancy) | ALU-305 draft | IEC 60204-1 cl. 7 and 9, IEC 61131-2; also build lanes B1-B3 |
| ctl-analog-loop (4-20 mA, burden, live zero, NE43) | ALU-305 draft | NAMUR NE43 and IEC 60381-1; build lanes B1-B3 |
| ctl-ground-loop (earthed output into earthed input, isolator) | ALU-305 draft | IEC 60204-1 cl. 9.4.3 and 13; build lanes B1-B3 |
| ctl-fieldbus-plan (PROFINET line and ring, 100 m, line depth) | ALU-305 draft | IEC 61158 / 61784-5, PI guidelines 8.062 and 8.072, IEC 62439-2 (MRP), EN 50174-2; build lanes B1-B3 |
| ctl-io-link (IO-Link hub, 20 m, port classes) | ALU-305 draft | IEC 61131-9; build lanes B1-B3 |
| ctl-remote-io (remote station, fail-safe substitute values) | ALU-305 draft | IEC 61131-2, IEC 60204-1 cl. 7; build lanes B1-B3 |
| ctl-crane-capstone (pendant, limits, brake, radio) | KOP-403 | EN 15011, IEC 60204-32, EN 13557, ISO 13849-1/-2; lanes A5-A10 |
| shield and segregation (A11) | ALU-311 (owned by the Aluminium EMC thread) | EN 50174-2, IEC 61000-5-2 |

Could go ahead without a new standard if Tadjiro agrees: a lesson that only teaches what the program does (trace a hoist circuit
in the live view, plant a fault, find it) and states no rule from a norm. None is written yet.
