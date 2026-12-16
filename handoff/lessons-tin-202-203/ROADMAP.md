# Roadmap: Tin lessons TIN-202 (cabinet and panel building) and TIN-203 (the workshop)

Thread: Tin lane B, QA numbers 29300-29399. Rulebook: `handoff/curriculum-lead/PIPELINE-with-W1-W36.md` (W1 to W37).

Done (PR on branch `claude/project-thread-6fi1gc`):
- TIN-202 path `tin-202`: cabinet-layout, rails-and-ducts, wire-routing, cut-lengths, panel-labels, panel-plate-drawing, enclosure-door-and-depth (stands in for "right-sizing").
- TIN-203 path `tin-203`: workshop-pack (slimmed to the overview and the pack), bench-output (new), drill-plan (new), work-cards, kitting, wire-it.
- All 12 quality findings of these lessons fixed, the quality-baseline lines deleted.
- Walk scenarios 29300 to 29312.

Next, in order:
1. Right-sizing lesson (plate too small, "Apply plate W x H" banner, enclosure from the placed parts). Blocked on app anchors, see HANDOFF.
2. Rebase the lessons from frozen `project.json` to spec-built examples once `@example:<id>` opens any shipped example in the app (today only `roller-door`).
3. A `finished` version for bench-output (scorecard shows missing; the lesson does not change the drawing, so the scorecard should learn n/a, W23).
4. Real-input walk of the Cabinet drags (the walk generator uses Skip for Cabinet edits).
