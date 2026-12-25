# Finding your way: what is left

Not started (surveyed 2026-12-24):

1. Shortcuts: rebinding Escape, Delete, R, mirror, connect and page keys has no effect on the drawing (the editor
   reads fixed keys, `novo-editor/src/view/input.rs`). Read from the code, not yet reproduced. Fix first.
2. Shortcuts: check the whole keymap file at once (swaps work) and refuse keys the editor reserves.
3. Shortcuts: write the file back, reload without restart, then a change-key window on the `?` sheet.
4. Start page: templates row, open notes and punch items on recent projects, pin and filter recents.
5. A bar of actions for the current selection.
6. Recorded actions (record commands, replay as one undo step). "Macro" already means a saved circuit.
7. QA evidence and scenarios for stacks A and B.
