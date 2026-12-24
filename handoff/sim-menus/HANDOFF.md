# Sim menu tidy: handoff
- PR 3340 (head 17556ec6): local CI passed, waits for Main A (qa/pr3340-17556ec6).
- Next: AUDIT.md item 1 (motor start Setup), new branch from main; commit this handoff folder with that PR.
- Traps: scenarios click by coordinates; after a layout change run every scenario that opens the window.
  qa runs in parallel can lose the X server; rerun a "stopped responding" result alone.
