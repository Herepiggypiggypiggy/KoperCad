# PR 2103 evidence (source at git bdcb44381289903e2537a7593a471510ab3cf4b3)

Scenario 187001 (new) at 1366x768 and 1920x1080: 2 runs, 0 failed, 0 findings, check_layout. Scenario 186727 (same panel, short name) passed at both sizes earlier in the same build.
Pictures: /mnt/project-files/qa/pr2103-bdcb4438/ (the docked import panel title ends in an ellipsis and stays clear of the dock buttons).
Before the change (same file, earlier build): the title ran over the dock buttons at 1366 ("Import Devices-import-18..." over the arrow buttons).
Limit: the title is painted text, so check_layout and expect cannot see it; this scenario passes on main too. The guard is the picture and the file_title unit test. Regressions: panel tests (142) pass.
