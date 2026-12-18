# Wiring between cabinet sections

A switchgear row is several enclosures (`+CAB1..N`), each with its own plate. Before this, a wire
between two plates was listed as unrouted (or routed to each plate's entry point with no whole
length). Now sections of one row have a whole, routed length.

## Model (no change to `novo-core`)

Three structure properties, written through `novo_routing::lineup::set_place` so they undo:

| Key | Meaning |
| --- | --- |
| `lineup.name` | the row; sections with the same name are neighbours |
| `lineup.order` | place in the row, left to right |
| `lineup.link_y_mm` | plate height of the side-wall passage (optional) |
| `lineup.passage_mm2` | opening between this section and the next (optional, default 6000 mm2) |

No passage height stated: the centre line of the section's first horizontal duct, else mid-plate.

## Routing

For a connection whose two ends sit on plates of one row (`route_connections`):

- each end is routed on its own plate to the side-wall passage facing the other section (left edge
  or right edge of the plate, at the passage height), through that plate's ducts, as any wire;
- the transit is plate edge to plate edge: both side gaps (enclosure width minus plate width, over
  two), the full outer width of every section between, and 30 mm per wall crossed;
- `Routed::transits` holds the transit, `Routed::whole_length(id)` is leg + leg + transit. The
  wire is no longer in `unrouted`.

Sections of different rows (or none) keep the old behaviour: entry points, no whole length.

## Honest limits

- Widths are the chosen enclosure's. Without an enclosure the width is the plate plus 50 mm a side,
  and the length is labelled `~ across sections (width assumed)` (an estimate in the packet).
- Wall allowance (30 mm) and the default opening (120 x 50 mm) are planning values.
- The model is a row: sections are in a straight line and a wire crosses the walls at the passage
  height. A wire that goes round (through a cable duct on the roof) is not modelled.
- Busbars: potentials carried by a shared busbar are not turned into wires; a wire between
  sections is a real conductor. Busbar connections between sections are a separate follow-up.

## Outputs

- Wire list / cut list / cable schedule: length is the whole length, basis `across sections`. A
  cable with a stated length at least as long wins (`cable length`).
- Check: a wall whose wires fill more than the fill limit of its opening is an `OverfullDuct`
  finding naming both sections.
- Cabinet > Routes: the **Row** fields (name, place) and **Wall passage at** y of the selected
  section; the route table shows `across sections` with the whole length on both plates.
- 3D: the wire's facts say it is drawn to the side-wall passage, how many walls and sections it
  crosses and the length between plates; the other leg is drawn in the other section.

## Devices on a door

A wire between a device on the door (or another surface) of one section and a device on the plate of another section of the same row is routed like any section wire: the leg from the door device to the plate goes through the section's wiring opening nearest to it (the same choice as inside one section, see `docs/design/` surfaces), the plate leg runs through the ducts to the side-wall passage, and the transit and the other plate leg are as before. The door leg (opening to terminal, slack, plate-to-door distance) is part of the length of its section's plate leg, so `whole_length` counts it, and the wire list shows the surface leg as for a wire inside one section. A section without a wiring opening to the door leaves the wire unrouted, which the checks say. A wire with a surface device at both ends stays unrouted. Where to see it: Cabinet workspace (wires of door lamps in a multi-section line-up, such as the process site example), the 3D view, Reports > Wire lengths.

