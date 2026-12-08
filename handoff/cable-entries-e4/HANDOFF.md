# E4 handoff (2026-12-08)
Branch claude/project-thread-hfnh32 in kopercad, contains a local merge of PR #2576 (E2a, head 94cd4b68) because the tab uses `novo_routing::entry::cable_need`. No PR yet: wait for #2576 to merge, merge main, resolve, open the PR (routing by parity: send the head SHA to the coordinator).
Where the user finds it: Cabinet, rail row "Cable entries" or Ctrl K "Cable entries", tab Entries; 3D view shows glands; Ask Claude actions.
Tests: `cargo test -p novo-tests --test cable_entries_project`, `-p novo-ai`, `-p novo-app --lib -- cabinet::tests::entries view3d::entries`. QA scenarios 26200 (tab), 26201 (3D); guard 26200 fails on main (no such command).
Traps: a new side-panel anchor must be registered in app/learn (mod.rs list and labels.rs) or the app panics at the first frame; the harness only shows "the app stopped responding". A new command touches homes, menus, help_learn, export (nl), presentation, rail/cabinet, command_table, run_command. Edits go through `cabinet_edit` so each is one undo step. E3 adds `depth` to Entry: constructors `Entry { .. }` in entries.rs (new_entry, propose_entries, novo-ai entry_of) must get the field.

Entries now carry E3's optional `depth` (tab field on side, roof and floor walls; Ask Claude `depth`; propose sets none). PR 2581 evidence: qa/pr2581-cac2cd01/. Do not push after READY.
