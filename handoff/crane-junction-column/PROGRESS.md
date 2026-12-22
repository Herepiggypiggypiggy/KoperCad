# Progress

- 2026-12-22 generator potentials PR: brake rectifier outputs, pass groups, sources, DC link and sensor signals; unfed
  pages in rand/1/084 went from 84 to 26, worst combination 40 (pairs) and 36 (random). Left: see ROADMAP.

## 2026-12-22 generator potentials 2
- Device-level `pass` on module-set devices (core-estop Xd), radio stop relay pins split per channel, load-cell wires with named potentials, key switch feed, aux motor PE, receiver outputs sourced from the control rail.
- Unfed-net ratchet 40 -> 28 (random full run worst). Pass groups only declare the behaviour of boxes that have none; they are not a simulation of the feeding.
- Open: radio stop chain join across cranes, PLC output stage ips, paired hoisting fault ip, tandem stop-chain returns.
