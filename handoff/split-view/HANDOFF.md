# Handoff

Code: `crates/novo-app/src/app/split/` (layout.rs geometry, mod.rs panes and drawing, sync.rs selection).
A second pane of one kind keeps its own state and is swapped into the app's field while drawn or focused.
`panel::set_bare` hides floating cards in unfocused panes. Scenarios `qa/scenarios/2738*-split-view*`.
Branch `claude/project-thread-vdzvkv`.

Traps: the canvas `card_room` must be zero while split, or a narrow pane zooms out to a stamp when the
Inspector opens. Commissioning and Learn are whole-window and end or hide the split.

`split/linked.rs`: each pane marks what the pointer was on in another pane on the last frame.
