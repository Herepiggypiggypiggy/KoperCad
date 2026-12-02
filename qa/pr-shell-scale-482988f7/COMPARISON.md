Docked pane in a 683 point window (1366x768 at 200 % interface size). Code head 482988f7a6d6203a825df962b69b23205a53f02d.
Main baseline: 3bcc405e56 (crates swapped into the work tree, so main/report.md prints the work-tree sha).

- Guard: unit test panel_dock::tests::a_docked_pane_keeps_its_default_width_in_a_683_point_window FAILS on main (pane 220 wide) and passes on the head (pane 320 wide).
- Scenario 20923 (683x384 window, Preferences docked from the command field): the picture is the evidence. On main the title reads "...ferences" over the header buttons and "Takes its wires along" is cut; on the head both are whole. The scenario has no text step that can tell the two apart (the title is painted, not a widget), so it passes on both; the layout check passes on both.
- 1901-prefs-interface-200: pass at both sizes on the head (regression run).
Pictures: project mount qa/pr-shell-scale-482988f7/ (shots-head, main/shots).
