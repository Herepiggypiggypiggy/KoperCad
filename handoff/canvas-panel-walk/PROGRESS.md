# Canvas and panel walk fixes (thread "Fix canvas and panel bugs from lesson walk")

Rows of handoff/lesson-walk-literal (FINDINGS.md, LEDGER.md) owned here.

## PR 1 (branch claude/project-thread-wfms1f)
- F30-6: cabinet Table Rail column shows R1, R2 (rail_marks), Inspector says "Rail 1".
- SO-48: terminal edit window width follows its title (tag no longer cut).
- F30-1 (part): device hover tooltip on the plate has min width 260, max 420. Not seen on a build.
- SO-44, SO-46, SO-51, W-PANELS (part): a lesson start leaves the Review layout and shows Pages, not Issues.
- M1: `tie <option>` with nothing selected warns and ties nothing.
- W-ANCH: anchors inspector.description, inspector.rated_current, wire.length, wire.section, wire.load.
- F14-8 (part): Macros Import/Export pack/Trash and the status line sit above the list. The per-macro Export... stays in the Selected row.

## Not done (need the screenshots, which are not on the mount)
AC-20, AC-21, F14-6, SO-47, SO-22, SO-24, F30-5, SO-15, SO-52, AC-15, AC-28.
QA scenarios 616270..616272 are written blind: no GPU in the cloud container, never run.
