# Dock fill (2026-12-10)
Decision (the owner, approved by review): docking by default is a dock rule, not a per-panel setting. Every dockable panel (Inspector, Strip style, lesson cards, Pages, Heat, EMC, Review notes, Stats, Wire runs and so on) now opens docked on the right at window width 1100 and above, until the person floats it.
The last open pane of a side slot fills the slot; panels that scroll their own body (Heat) dock via `open_tall` with `scrolls:false`. Pane titles are labels (in the widget tree). Code: `app/panel_dock.rs` (`stack_layout`, `dump`), `app/panel.rs` (`dockable`).
Guards: QA 27540/27540b (Heat), 27541/27541b (Heat, Inspector, Strip style, lesson, Pages together); the scene dump `docks` entry (`dock_right panes ... gap N`).
Scenarios that clicked fixed coordinates of a floating card now float it first (2053, 1762d).
