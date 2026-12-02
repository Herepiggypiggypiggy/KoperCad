# Handoff lane 5b

Branch `claude/project-thread-yd6yy6` in kopercad. Two commits: snapshot test first, then the split. PR number and head sha are in PROGRESS.md.

How it works: each area file holds `pub(super) const ENTRIES`; `commands.rs` / `language.rs` join them with a const fn (`merge()`), so `COMMANDS` and `DUTCH` keep their types and order. The snapshot test dumps groups, commands, default keys, Dutch aliases and arguments.

Adding a command: edit the area file that matches its group comment; keep the order if the menus depend on it. Regenerate the snapshot with `UPDATE_SNAPSHOT=1 cargo test -p novo-workflow --test command_table_snapshot` only for an intended change.

Trap: open PR #2211 edits `commands.rs` and `language.rs`; whichever merges second must move its lines into the area files (mechanical).
Resume: `cargo test -p novo-workflow`; run the QA subset with `scripts/qa.sh`.
