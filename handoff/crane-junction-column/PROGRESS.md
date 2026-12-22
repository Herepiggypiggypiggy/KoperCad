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
