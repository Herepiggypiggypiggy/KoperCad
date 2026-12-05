# Wire sizing from load current: roadmap

Scope: the cross-section every power wire needs for the current it carries, shown in the wire list and the 3D cabinet, with undersized wires flagged.

Done
- `novo-checks::wire_size`: design current max(Ib, In), IEC 60364-5-52 tables with ambient and grouping derating, voltage-drop minimum, verdict per wire, grouping counted from shared ducts.
- Wire list columns "Needs mm²" and "Sizing" (optional columns, Dutch headers).
- 3D cabinet: a wire with no section is drawn at the section it needs.

Next, in order
1. DONE (#2436): a design-check problem per undersized wire (Check list).
2. Phase colours L1/L2/L3 and DC black: sibling thread (real phase potentials); sizing exposes the run, not the colour.
3. Width from current in the 2D Cabinet window (the Cabinet window draws no wire thickness yet).
4. DONE (#2441): short-circuit withstand (k²S² ≥ I²t) from the protective device let-through.
5. DONE (#2443): neutral and PE per-wire sizing, Check-list errors and wire list Sizing column.

6. DONE: the 2D Cabinet plate draws unsized wires at their needed section (estimate), on top of #2423's width from the stated section.

Still open: a motor protection setting tighter than the breaker rating.

Open questions
- Motor circuits: design current uses the breaker's rating (top of adjustable range), consistent with the existing Ib ≤ In ≤ Iz check. A motor protection setting would be tighter.
