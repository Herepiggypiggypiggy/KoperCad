# Handoff: Learn and window layout fixes

Where each fix lives:
- AC-01: `DefectsLive::any_masked` hides the status-bar DEFECT INJECTED chip and the "Fix it" lesson title while a lesson keeps its fault hidden (status_bar.rs, learn/ui.rs).
- AC-03: not reproducible headless; tests in learn/fault_tests.rs show Do it for me repairs a planted fault. Needs a human try on a build if it still fails.
- AC-02: opening the Defects card folds the Live potentials card (run_command.rs), so Repair is reachable at 1366.
- AC-05: the Safety function result line sits under the Name row (safety/functions.rs).
- AC-06: floating dialogs stay left of the right strip (panel.rs `dialog_window`).
- AC-13: asking for Drive run while it is open raises it (drive_run.rs `raise`).
- Macro Save: Save as macro folds the Inspector while it opens (macros/actions.rs).
- EMC Legend starts folded on a short canvas (emc/view.rs); Heat-up row starts a new line (heat/mod.rs).
- Rows 206/207/530: Heat Auto's first run hides the result buttons and the preview; the scenarios now Cancel and untick Auto first (208 already did).
Guard scenarios: 29800..29803.

Not fixed here (for the Heat lane / lesson writer):
- 530: Heat Auto replaces the instant preview with a solver run, so "Preview, not a solver result" is never on screen; the Temperature card now unfolds in the scenario so "Total loss 34 W" shows. The lesson claim and the Auto default disagree.
- 96/96b: the EMC list is docked now (scenario scroll position and row target need retargeting); the Legend starts folded so six hot-spot rows show at 1366.
- 112: Cooling advice docked window and the Heat Result row were not re-verified in a screenshot; the Heat-up row now starts its own line (unverified).
- AC-03 not reproducible headless.
