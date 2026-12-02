# PR 2187 evidence (source at git 78f2db31e88189861f36cee090dc398d25640e92)

Program built from this code. Scenario 187201 (new) at 1366x768 and 1920x1080: 2 runs, 0 failed, check_layout in each; one S4 "may overlap" note at 1920 (a dialog stacked on the Review tab, not this panel). Pictures: /mnt/project-files/qa/pr2187-78f2db31/ (the refused row: name, sentence, no chip, no part, Import ticked greyed).
Baseline actually run: main b65afc1a5 (binary built from it) fails 187201 at both sizes: "this kind of file is not stored" not on screen, and "Checked" is on screen for the exe. Report: baseline-main-b65afc1a5-1366.md; pictures in main/ in the pictures folder.
Regression: scenario 186725 (Add CAD files, STEP health line, 1920x1080) passes on this build.
Tests: novo-parts all pass; novo-app parts tests (135) pass; clippy -D warnings clean on novo-parts and novo-app.
