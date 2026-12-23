# Progress

- 2026-12-22 generator potentials PR: brake rectifier outputs, pass groups, sources, DC link and sensor signals; unfed
  pages in rand/1/084 went from 84 to 26, worst combination 40 (pairs) and 36 (random). Left: see ROADMAP.

## 2026-12-22 generator potentials 2
- Device-level `pass` on module-set devices (core-estop Xd), radio stop relay pins split per channel, load-cell wires with named potentials, key switch feed, aux motor PE, receiver outputs sourced from the control rail.
- Unfed-net ratchet 40 -> 28 (random full run worst). Pass groups only declare the behaviour of boxes that have none; they are not a simulation of the feeding.
- Open: radio stop chain join across cranes, PLC output stage ips, paired hoisting fault ip, tandem stop-chain returns.

## 2026-12-22 interruption points pair per crane
- Root cause of the radio stop chain, E-stop S12/S22 and paired hoisting unfed nets: ips were paired by short name over the whole project in page order, so with two cranes the first points of both cranes met each other. `pair_scoped` pairs a crane's points first; only leftovers pair across cranes (tandem). Door E-stop `estop_2ch` also passes 11-12 and 21-22.
- Open (worst combos are tandem, ratchet unchanged at 28): tandem status ips, HST_TOP_SPEED_BLOCK ip, brake rectifier motors, PLC command stage whose `_S0` ip has no partner.

## 2026-12-23 stages, tandem unit, brakes
- `stages.any` was documented as "derived by the wizard" but nothing derived it: limit pages, PLC stage and tandem interface were drawn with mismatched interruption point names. `crane_answers.rs` derives it (tandem or plc.sensors).
- Tandem interface permission outputs (`blackbox_tandem_unit`) pass `_1` to `_2`; no brake coil for a motor with `brake = none` (bridge, crab); the PLC crab stage follows `tandem.crab_interface`.
- Ratchets: unfed-net 28 to 26, UnconnectedPin 22 to 18. Open: crab pages with two hoist units use one set of crab interruption point names for both (needs a `{unit}` suffix across travel-crab, sensors-plc and the tandem crab page), hoist brake coils, status lamp ips, top speed block ip, third motion PE.

## 2026-12-23 per-unit pairing, field potentials
- Interruption points now pair by (crane, hoist unit) first, then within the crane, then across cranes (`pair_scoped` with a scope tuple), so two hoist units of one crane no longer take each other's crab points.
- Real potentials: third motion PE net (aux motor), load cell S+/S- on hoist limits, PLC limit input terminal (field contact is outside the drawing), E-stop chain return S12/S22 read by the safety controller; status lamp only for a VFD hoist (the ready relay is part of that module).
- Ratchets (per-combination worst): unfed-net 26 to 20, unfed-circuit 97 to 95, open-pin 188 to 186, UnconnectedPin 18 to 16. Unfed lines over all pair combinations 5157 to 4059.
- Open: crab relay chains in two-speed control (`Nd:12 Nb2:A1`), operator interface crane side, radio receiver on existing control, tandem interface crane cabinet, crab ips under stages with two hoist units.
