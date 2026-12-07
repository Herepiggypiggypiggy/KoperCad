# Wiring flow: handoff

Branch `claude/project-thread-7ftymu` (kopercad). PR 1: pin context menu on kit rows (see ROADMAP.md).

Code: `crates/novo-editor/src/view/menus.rs` (`context_menu`, `kit_row`, `menu_row`); `ContextMenu` struct in `view.rs`.
Object menus (device or pin): Connect from here, Rename, Properties, Choose part, Go to partner, Rotate, Delete, then More (everything else). Wire, feed and terminal-only menus list their rows directly, now as kit rows.

Resume:
```
export CARGO_TARGET_DIR=/home/user/kcad-target
cargo test -p novo-editor
scripts/qa.sh --only pin-menu --out /mnt/project-files/qa/pr<N>-<sha8>/
```
Traps: feed chips stay raw widgets (tests read `chip_rects`); QA scenarios click "Connect from here" by text, keep that label.
