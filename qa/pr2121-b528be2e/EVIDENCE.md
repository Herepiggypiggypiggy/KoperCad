# Evidence for PR #2121 (schematic guards)

Code head: b528be2e6b71ac90e6ab24c8daf830865d891b81 (main merged in, clean). Pictures: /mnt/project-files/qa/pr2121-b528be2e/ (not committed).

- Scenarios 21211-21217 at 1366x768 and 1920x1080, with check_layout: 8 runs, all pass (report.md).
- Guard check: the same 8 runs against clean main bacb4084 all fail (placement off the sheet and in the title block accepted, duplicate and shorting wires accepted, macro search takes no typing, inspector shows no reason).
- Regression: 69 wire, place, terminal-strip and inspector scenarios at 1366x768 on this head. Two blocking failures, 1120-dock-inspector ("Siemens") and 1855-wire-shape-switch-1920 ("right-angle corners"), fail the same way on clean main 38758442, so they are not from this PR.
- Full workspace tests (unit and doc) pass on this head.

Where users find it: placing or pasting symbols and wiring in the Schematic page (refusal reason on the status line), Check/Issues row "Duplicate or shorting wire", Inspector tag field reason, Place macro window search, terminal strip arrow keys.
