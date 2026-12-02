# PR 2211: device table window

Code source at git 88c1007db825f70a78393f112155dd2e28c6f810 (HEAD.txt). The branch is based on an older main than the baseline; the baseline is clean main ed03231a6832593382f5caae0b678753aa45a844.

Scenario 187801-device-table-window.qa, binaries from exact checkouts:
- PR code 88c1007db8: passes at 1366x768 and 1920x1080, check_layout clean.
- Clean main ed03231a68: fails at both sizes (baseline-main-ed03231a6/), the command does not exist.
Test: device_table::tests::the_table_opens_from_the_command_and_applies_as_one_undo_step
