# PR 2094 evidence: head 6c02ec33 against clean main e3e2037c

Both sizes (1366x768 and 1920x1080), 25 scenario files, 50 runs on head (46 pass, 4 fail: 725 and 9860 at both sizes, all four red on main too), 49 on main (43 pass, 6 fail: those four plus 20911)
(7604 now runs at both sizes). Files: report-head.md, report-main.md, shots-head/, shots-725/.

## Result
- Pass on main and on head: about 43 runs of the menu, Ctrl+K, status bar, toast, manual and Live scenarios (03, 04, 1903, 721, 723, 7395, 80, 9529c, 9861, 9883, 18110, 18111, 18133, 186714, 55, 330, 601, 54, 37, 20910, 20912, 7604).
- Fail on main, pass on head: 20911 (keymap warning triangle) at both sizes. That is the fix.
- Fail on main and on head, same step: 9860 (Ctrl+K greyed command says why: after "save as" + Enter with no project, "No project is open" is not found) at both sizes; not touched by this PR.
- Fail on main and on head, same step: 725 (menu trim) at both sizes. On main the step `expect_not "Section plane"` finds "Cut the 3D view with a section plane" in View > 3D (a row added after the scenario was written). Still red on head at the same step; I did not weaken it.
- Pass on head, no run on main: none beyond the new scenarios 20910, 20911, 20912.

## Scenario edits and what they change
- 37 (Recover): File > Open row moved to y 85 because Revisions now sits under it; `move 122 123` became `move 122 85`. The scenario passes at both sizes; nothing hidden.
- 725 and 1903: View > 3D is now four lists, so "Isometric" moved. Both click "3D views" for the Isometric check. 725 goes back to the plain "3D" list for the three `expect_not` lines, so the Section plane failure is still seen exactly as on main.
- 7604: now opens each of 3D, 3D views, 3D selection, 3D display and 3D build and wire-it, with check_layout at both sizes; the old "scroll to the end, expect Top view" step is gone because nothing scrolls any more.
- New: 20910 (cut message at 900x700, Show in... greyed and live, View > 3D, Ctrl+K rails first, shortcut sheet), 20911 (bad keymap.txt via KOPERCAD_PROFILE_DIR fixture), 20912 (F1 on two workspaces, one toast).

## Pictures to look at (shots-head/)
- 20911 ...02-warning-open: the triangle and "Keymap lines skipped" card after a project opened.
- 20912 ...02-f1-cabinet-one-toast: one "Manual written" toast.
- 20910 ...02-live-message-cut: status bar "Live potentials" with a "?" at 900x700.
- 20910 ...03/04: Show in cabinet greyed ("Select a device first") and enabled with -K1 selected.
- 20910 ...06-ctrl-k-rails: Rails and ducts first.
- 7604 ...01..05: the five View 3D lists, each whole, at both sizes.
