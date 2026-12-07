# Output centre: handoff

Branch claude/project-thread-wts1u8 (kopercad). State: PR 1 open (see PROGRESS.md for head).
Code: `crates/novo-workflow/src/outputs.rs` (pure log), `crates/novo-app/src/app/outputs.rs` (+ tests), centre UI in `app/centre/mod.rs` (`result_line`, `last_output_of`, `output_overview`), hook in `messages.rs::message_file`, command tracking in `run_command.rs` (`wb.exports.command`), TOC fix in `novo-reports/src/toc.rs::untitled_title`.
Resume: `CARGO_TARGET_DIR=/home/user/target cargo test -p novo-app --lib outputs`; scripts/fmt.sh; clippy.
Traps: only exports that call `message_file` are recorded; a file recorded after a dialog finishes gets the last export command. Settings key is `pdf::owner_tag` of the project file ("untitled" otherwise).
Generated pages branch already exists in novo-tree (NodeKind::Generated); stale marker not done.
