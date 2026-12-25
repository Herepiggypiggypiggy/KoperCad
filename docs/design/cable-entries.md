# Cable entries: gland plates, entry positions and cable assignment

Status: design (this note), slice E1 to follow. Builds on `docs/design/cabinet-entry.md`
(one entry point per enclosure, `entry.x_mm` / `entry.y_mm`), which stays valid.

## Why

One entry point per enclosure is the smallest honest model, and every wire that leaves the
cabinet goes through it. A real cabinet has several entries: a gland plate at the bottom with a
row of glands, a power gland on the left, a signal gland on the right, a roof entry for the
field bus. Which cable goes through which entry changes the wire lengths, the EMC
separation, the parts list (glands, lock nuts, gland plates, blanking plugs), the drilling
plan and the picture of the cabinet. The designer decides it, KoperCAD proposes it and checks it.

## Model

No change to `novo-core`: like openings (`docs/design/cabinet-layout.md`), an entry is a
structure property, so it undoes like any edit and the file format does not move.

`entry.<name>` on the enclosure structure, a text of space separated words:

```
<wall> <x> <y> <size> [plate <plate name>] [part <order number>] [shield] [cables <tag>,<tag>]
```

| Word | Meaning |
| --- | --- |
| `wall` | `bottom`, `top`, `left`, `right` (side of the plate the entry is on), or `roof` / `floor` for the enclosure's top and bottom faces |
| `x y` | where the cable's wires leave the plate area, plate millimetres (origin top left), the same point routing ends at |
| `size` | the gland: `M20`, `M25`, `PG21`, ... (hole diameter and clamping range come from the gland table) or `hole <d>` for a plain hole of `d` mm |
| `plate` | the gland plate this entry is a position on |
| `part` | the gland's article (order number in the project parts), for the parts list |
| `shield` | the entry is an EMC gland (360 degree shield contact) |
| `cables` | the cable tags assigned to it (explicit assignment) |

`entryplate.<name>` = `<wall> <x> <y> <w> <h> [part <order number>]`: a gland plate, a
rectangle on a wall that carries entries. Its positions are the entries that name it.
The old `entry.x_mm`, `entry.y_mm`, `entry.wall` and `entry.outside_mm` still read: with no
`entry.<name>` present they are one entry named `main`, and they stay the place of the wires
that have no cable.

## Gland table

A table in `novo-layout::entries::gland` (data, not code): thread (M12 ... M63, PG7 ... PG48),
hole diameter, nominal clamping range of the cable outside diameter, wrench size. Values are
the common metric and PG series (EN 60423 for PG, ISO 965 / EN 62444 for metric); a part with its own
range overrides the table. A figure from the table is marked as such ("typical").

## Cable outside diameter

From the cable's part (`outer_diameter_mm`, `novo-parts`), else estimated from the cores
(count and section), marked estimate. A cable with neither gets no gland size, and the check
says why.

## Assignment

For every cable that leaves the enclosure (its two ends on different locations, or a field
end), the entry is:

1. The entry that names it in `cables`, if any (explicit).
2. Otherwise the proposal: among the entries on the wall facing where the cable goes (its far
   end's location, else the wall nearest the near device), those whose gland fits the cable's
   outside diameter and still has room, preferring an EMC (`shield`) entry for a shielded
   cable and keeping power and signal cables apart (`novo-emc` classes) when entries allow.
   Ties: nearest to the near terminal, then entry order.

The proposal is never written without the designer's action ("Assign cables" in the Cabinet window);
until then routing uses the proposal and says so.

One entry takes one cable by default (a gland); a multi-cable frame (`part` with a
capacity) takes up to its capacity.

## What reads it

- **Routing** (`novo-routing`): a wire with a cable ends at its cable's entry point instead of
  the single entry point. `Routed::entry_legs` already holds the plate; it gains the entry name.
- **Lengths** (`novo-reports::lengths`): unchanged rules, with the cable's entry. Wires of one cable
  share one entry.
- **Checks** (`novo-checks`): cable with no entry, entry too small or too large for the cable
  (outside the clamping range), two cables of different EMC class in one entry, a
  shielded cable in a non-EMC gland, an entry closer than the gland's clearance to a device or
  to another entry, an entry outside the plate or on a wall that does not exist.
- **Parts list** (`novo-reports::bom`): glands (one per assigned cable, size from the table or the
  part), a lock nut each, a blanking plug for every unused hole of a gland plate, the gland
  plates. Rows from the table are marked "typical" until a part is chosen.
- **Drilling plan** (`novo-layout::drill`): each entry's hole is a cut-out on its wall.
- **3D** (`novo-view3d`, `novo-scene3d`): glands drawn on the walls (a ring and a body), the
  cable drawn from the gland to its far end where it is known, entries marked on the plate.
- **Cabinet window**: an "Entries" tab next to Rails and Ducts: the list of entries with wall,
  position, size and cables; add by clicking a wall edge on the plate or in 3D; drag to move;
  "Assign cables" proposes and writes the assignment; "Propose entries" adds one entry per
  cable group on a gland plate at the bottom. The inspector says which entry a wire leaves
  through and why.
- **Ask Claude**: `set_cabinet_entries`, `assign_cable_entries`, and the entries in the
  cabinet picture.

## Exact and estimated

Exact (to the model): the entry positions and sizes the designer states, the assignment
the designer writes. Estimated and marked so: gland sizes from the table, outside diameters from
cores, a proposed assignment. Nothing is invented silently.

## Plan (slices)

- **E1** (this lane first): the model, the gland table, the outside diameter, the assignment
  engine, in `novo-layout::entries`, pure and with tests; reading the old single entry as `main`.
- **E2**: routing and lengths use the assigned entry; the checks above.
- **E3**: parts list rows, drilling plan cut-outs.
- **E4**: the Cabinet "Entries" tab and the 3D drawing, Ask Claude actions.

E2, E3 and E4 start from the E1 API and can run in parallel threads.

## Room at the entries

`novo-layout::entry_space`, shown under the list on the Cable entries tab:

- per gland plate, the number of glands and the share of the plate their lock nuts take;
- a lock nut that hangs over its gland plate's edge (also in the drill table's problems);
- a cable with less straight room behind a plate-edge entry than its bend needs. The radius is a
  planning value, 6 times the outside diameter (`bend_radius_factor` on the enclosure replaces
  it); the cable's data sheet decides. Floor and roof entries turn in the depth and are not judged.
