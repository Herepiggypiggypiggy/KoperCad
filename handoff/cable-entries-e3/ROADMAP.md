# Cable entries E3: parts rows and drilling cut-outs

Scope: slice E3 of `docs/design/cable-entries.md`.

Done (branch `claude/project-thread-1thsbj`):
- `novo-layout::entry_work`: gland thread and nut table (`DIMS`), gland plates (`entryplate.<name>`), wall mapping (`on_wall`), drill rows, nut-clearance check, parts lines (`part_lines`).
- `CabinetLayout` carries `entries`, `entry_plates`, `entry_problems`; `model::entries_of` reads them.
- Drill table: entry holes are round cut-outs on floor/roof/left/right, gland plates are rectangular cut-outs, entries on a plate are holes on the sheet `Gland plate <name>`. Drill plan basis `Entry` ("project entry").
- BOM section `entries` ("Cable entries") in `novo-reports`.
- New optional word `depth <mm>` on `entry.<name>` and `entryplate.<name>`.

Next (not built):
- Blanking plugs for unused holes of a gland plate (holes of a plate are not modelled).
- Gland plate fixing holes in the wall.
- UI: Cabinet "Entries" tab and 3D are E4; routing, lengths and checks are E2.
- A part's own thread/hole data (from maker) overriding the table: needs `drill_basis` style keys on the gland part.
