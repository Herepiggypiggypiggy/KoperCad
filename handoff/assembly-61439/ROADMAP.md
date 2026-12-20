# Assembly IEC 61439 (norms audit lane C)

Scope: assembly documentation and design verification records for IEC 61439-1/-2, routine verification, rating plate and documentation list (clauses 6, 10, 11), plus breaker Icu/Ics/Icm/Icw checks against the prospective short-circuit current (IEC 60947-2 clause 4.3, back-up per Annex A, already in `novo-checks::protection`).

## Done
- `novo-checks::assembly` (no new crate): ratings and plate fields, peak factor and Icw/Icc assessment with the 10 kA / 17 kA exemption, breaker rows and rules (Ics, Ics/Icu ratio, Icm, Icw, category), design verification (12 items, record + calculated evidence + status), routine verification (9 items per unit, dielectric test values), store in project properties `assembly.*`.
- `novo-reports::assembly_doc`: the PDF/Excel sheet.
- App: File > Project settings > Assembly (IEC 61439) and Ctrl+K, command `check.assembly`, tabs Ratings, Design, Routine, Devices, Export PDF.

## Next
1. DONE (follow-up PR): 10.10 keeps the Assembly heat verdict (`assembly.heat`, `assembly/heat.rs`), button on the 10.10 item; stale when device losses change.
2. Per-point prospective current: the protection study uses the supply value for every device; a device property `ik_ka` overrides it. Better: compute it down the feeder with `calc::network`.
3. Handover folder entry ("7 Assembly documents.pdf") and the Dutch UI strings.
4. Busbar short-circuit (Annex K/ 10.11 busbar data), Annex H conductor loss, RDF check against loads (5.4, Annex E).
5. Buy own licensed IEC 61439-1, IEC 60947-2 current edition; verify the table values flagged in code (`short_circuit::peak_factor`, `routine::dielectric_test_v`, `min_insulation_mohm`, clause numbers).

## Open questions
- Unit serial numbers are free text; whether units should be objects in the model (WS-02) is open.

2. DONE (follow-up 2): staleness covers every heat input (fingerprint), test per input.

3. DONE (follow-up 3): Dutch print of the assembly sheet. Open: handover folder entry (7 Assembly documents.pdf), per-point Ik (see PER-POINT-IK.md).
