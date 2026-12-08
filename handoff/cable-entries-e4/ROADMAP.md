# Cable entries E4: Entries tab, 3D glands, Ask Claude
Scope: docs/design/cable-entries.md slice E4. E2 (routing, lengths, checks) and E3 (parts rows, drilling cut-outs) are other threads.
Done: project adapter `novo-layout::entry_project` (read, set, remove, move cable, write assignment, propose entries, cables that leave); Entries tab (`app/cabinet/entries.rs`, side tab, command `cabinet.entries`); glands drawn on the plate (click edge adds, drag moves) and in 3D (`app/view3d/entries.rs`); Ask Claude `set_cabinet_entries`, `assign_cable_entries`, `cable_entries` in the cabinet section (`novo-ai/src/engineer/cable_entries.rs`).
3D move: click a gland, then the plate edge (`view3d/entries.rs` GlandMove, unit tested); the cable is an arrow stub because its far end is not in the scene.
Next: open the PR after #2576 (E2a) merges; E3's optional `depth <mm>` word on Entry (keep it, expose a field in the tab); wall `toward` for cables (None, E2 decides).
Open: E2a's cable_need estimates a 4G1.5 at about 8 mm; the gland table then offers M20, real cables are nearer 10 to 11 mm. Not changed here.
