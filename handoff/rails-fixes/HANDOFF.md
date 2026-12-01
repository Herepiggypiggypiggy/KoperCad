# Rails fixes: handoff
Branch claude/project-thread-24n5tl. Tests: `cargo test -p novo-layout` and `cargo test -p novo-app --lib cabinet`.
Code: novo-layout/src/reuse.rs (reuse_empty_rails, Plan.reused, applied in model::apply_plan, called from app/cabinet_rules.rs plan); state.rs snapped_clear (used in cabinet.rs drag and drop); app/cabinet_rails.rs show_window (set_max_width, horizontal_wrapped, table in horizontal ScrollArea); app/cabinet_openings.rs (drawn after draw_grips in cabinet.rs).
Reuse rule: a planned row moves onto the nearest empty horizontal rail that spans it, when it keeps 10 mm clearance and stays on the plate; otherwise the rail stays and Plan.notes says why.
PR 2126 head 7d4eeb71 (code 9b3901d1). Evidence qa/pr2126-9b3901d1 (branch and clean main 1cf65825). Scenarios 21260-21264. Open: 5 mm snap has no app scenario (unit test only, see evidence README); reviewer R5 verdict pending.
