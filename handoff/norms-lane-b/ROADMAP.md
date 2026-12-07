# Norms lane B: conductors and terminals

Scope: IEC 60204-1:2018 conductor and terminal rules, plus the IEC 61439-1 Annex A terminal range, checked against the real copies (clause numbers language independent).

Done
- `iec60204.min-section` (12.2, Table 5): floors by main or control, single conductor or cable core, inside or outside an enclosure (both wire ends at one `+location` means inside).
- `iec60204.voltage-drop` (12.5): 5 % machine limit, cumulative from the supply or converter output; replaces the building default for wires when the 60204-1 set is selected and the project states no limit (24 V dc control keeps its own limit).
- `iec60204.supply-terminal-marking` (5.1) and `iec60204.pe-terminal-marking` (5.2): letter codes on incoming supply and PE terminals.
- `terminal_range` (61439-1 Annex A): terminal part range must cover the Annex A range of the protective device above the run; Check list kind "Wire size at terminal", warning.
- Reference layer entries (`IEC_CLAUSES`), planning-value register entries, fix hints.

Next
- `iec60204.pe-terminal-present` (5.2) built; the strip stands in for the compartment, the size branch has no test yet (needs terminal symbols with wires and a part range).
- Dutch: rule titles and the Check kind are in `nl.json`; requirement texts of the standards document have no translation path yet.
- 60445 code table (not on file) would confirm the supply codes; status stays "points elsewhere".
- Annex B thermal PE sizing uses k 143/176 (30 C start); `wire_conductors` uses the more cautious 115/143, left unchanged on purpose.
- Table 3 of 61439-1 (door PE by device current) and unprotected conductor lengths (Table 4) are not built.
- Flexible column of Annex A and solid 1.5 mm2 floor outside enclosures are not told apart.
