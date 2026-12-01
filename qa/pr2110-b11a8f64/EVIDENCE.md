# PR 2110 evidence

Source at git b11a8f647a3afcd0779e7f32eadc2a9547c921ef (HEAD.txt). Baseline: clean main f2edb9c04f (before #2086), reports in `baseline-main-f2edb9c0/`: both scenarios fail there. On this head 9511 (1366x768) and 9512 (1920x1080) pass; the report also lists unrelated scenarios that matched the filter "951", all passing. The two S4 overlap notes are the popover standing over its own triangle. No results.json or logs committed.

Re-run after merging main (e45d4f5a, a merge-only delta: only handoff/scenario-fixes docs conflicted): 9511 at 1366x768 and 9512 at 1920x1080 pass again.
