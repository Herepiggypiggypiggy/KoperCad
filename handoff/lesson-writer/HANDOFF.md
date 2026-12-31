# Lesson writer: handoff (2026-12-25)

## Pull request stack, in merge order
1. #3610 `claude/writer-text-sweep` (base main): text rows of the build 8 walk, terminal lesson sample.
2. #3646 `claude/writer-walk8-rows` (draft, stacked on 1): more walk rows, NL answer-length check.
3. #3712 `claude/writer-plc-rows` (draft, stacked on 2): PLC and drive rows.
4. `claude/writer-new-lessons-1` (stacked on 3): read-a-data-sheet, measure-dead, pump-station-dry-run,
   mcc-feeders, water-bays, hoist-interlock, mcc-one-trips (#3806); paths workshop-practice and plants.

Other open PRs: #3871 and #4027 (walk batches 27 and 28, base main), #3922 (cooling-selection wording),
#3947 (safety PLC lesson, draft on #3914).

## Traps
- Step text over 400 characters drops a lesson's scorecard from done to partial (repo_lessons test).
- A new lesson needs its own `baseline.txt` (`kopercad-cli lesson baseline --update`, then keep only
  the new files).
- `lesson quality --strict` over all lessons takes several minutes on a debug build.
- 31307 and 31317 also fail on main (the Add option button moved); not touched.
