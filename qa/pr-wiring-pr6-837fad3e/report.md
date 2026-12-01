# PR 6 evidence, jumper bar across a skipped terminal

Source at git 837fad3e (HEAD.txt). check_layout in every scenario, no findings.

- 2470 (1366x768) and 2471 (1920x1080): in the Terminal strips lesson terminals 5 and 7 are connected with 6 skipped. Pictures `00-before` and `01-bridged-over-the-skip` show the heavy bar spanning the gap (it vanished before). The scenario asserts only the status line "Bridged, skipping terminal 6"; the bar itself is proved by the picture and the unit test `a_run_of_connected_terminals_gets_one_bar_first_lead_to_last` (skip of 32 mm keeps one bar, a far terminal still starts its own).
- 2460-1920 and 2461-1920: the two scenarios from #2062 run at 1920x1080 (the owner's nit); both pass.

Not done: a picture of a fused or PE strip with the bar. The drawer ticks do not select page terminals and boxing them on the page did not select the pair in the lesson; next PR with the terminal Inspector.
