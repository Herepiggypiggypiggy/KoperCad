# Cable entries E3: parts rows and drilling cut-outs

Scope: slice E3 of `docs/design/cable-entries.md`.

Done (branch `claude/project-thread-1thsbj`):
- `novo-layout::entry_work`: gland thread and nut table (`DIMS`), gland plates (`entryplate.<name>`), wall mapping (`on_wall`), drill rows, nut-clearance check, parts lines (`part_lines`).
- `CabinetLayout` carries `entries`, `entry_plates`, `entry_problems`; `model::entries_of` reads them.
- Drill table: entry holes are round cut-outs on floor/roof/left/right, gland plates are rectangular cut-outs, entries on a plate are holes on the sheet `Gland plate <name>`. Drill plan basis `Entry` ("project entry").
- BOM section `entries` ("Cable entries") in `novo-reports`.
- Gland plate words: `punched M25:4,M20:2` (delivered holes; unused ones become blanking plug rows, too many entries is a problem), `fix <dia>|none` (corner and edge fixing holes in the wall, planning rule, screw rows in the BOM).
- New optional word `depth <mm>` on `entry.<name>` and `entryplate.<name>`.

Next (not built):
- UI: Cabinet "Entries" tab and 3D are E4; routing, lengths and checks are E2.
- A part's own thread/hole data (from maker) overriding the table: needs `drill_basis` style keys on the gland part.
