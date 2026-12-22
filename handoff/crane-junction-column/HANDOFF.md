# Handoff: generator potentials

What a net needs to count as fed (gate `unfed-net`): a potential defined on it or carried to it through switched poles.
The crane kit draws many generic boxes (`module_box_8`) that stand for a switch, key, relay output or distribution
block; they have no behaviour, so nothing passed through them. Three tools now exist:

- Spec wire `potential = "<name>"` (and module wire `potential`): the wire defines that potential on its net (brake
  rectifier output, DC link, sensor signals). Names are listed as `[[potential]]` in `example.toml`.
- Symbol map (`addons/crane-kit/pack/data/symbols/crane-basic.symbols.toml`) per kind: `pass = [["in","out"]]` (template
  pins), `pass_suffixes = [["_1","_2"]]` (pins found by name), `pass_feed = true` (a feed `L` and its outlets `L_e`, `L_c`),
  `sources = { V24 = "DRIVE_24V" }` (a pin that makes its own voltage; wires at it define the potential).
  The emitter writes `pass = [[...]]` on the symbol element (pin names of the placed symbol); the build sets
  `SymbolInstance::pass_through`, the netlist keeps the nets apart.
- A coil, lamp or other load that is the first pin wired to a rail no longer makes the rail unfed: the rail's potential
  is written on the wires that join it (the layout is unchanged; excluding loads from "driven" rails moved wires and made
  diagonals, do not do that).

Ratchet after this change (full run, seed 1): unfed-net 40 (was 78), wire-overlap 6, overlap warning 6, unfed-circuit 97.
Debug trick: print the nets without potential per page in `gates/crane.rs` (not committed) and read rand/1/084/two_cranes.
