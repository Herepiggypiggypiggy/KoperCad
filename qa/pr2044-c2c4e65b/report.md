# PR 2044 evidence

Code head d6eb75907ffb71d602a60e1335abe2580235d280 (the PR head at c2c4e65 plus scenario 9946, no code change after c2c4e65). Pictures, logs and results.json: `/mnt/project-files/qa/pr2044-c2c4e65b/run-<scenario>/`. Both sizes 1366x768 and 1920x1080, check_layout in each.

| Scenario | Result |
|---|---|
| 9944 docked Macros, Place from a list (16 lines), Edit macro parameters | pass both sizes (4 maybe-overlap notes: clipped rows inside scrolling lists) |
| 9945 Cables drawer picker click assigns (Undo enabled) | pass both sizes, 1366 clean; 1920 note is a list row cut at the scroll edge |
| 9946 Ctrl+K "save as macro": command row first, lesson second | pass both sizes, no findings |
| 24-starter-macros (starters place) | pass both sizes, no findings |
| 9941 docked windows (macros, numbering, enclosures) | FAIL both sizes: `Renumber all` not on screen in the Wire numbering pane. This PR touches no numbering code; the window layout changed in #2038 (Wiring follow-up) and 9941 was not updated. Not baselined on a clean-main build in this session. Needs the wiring owner. |

Where the user sees it: File > Macros (starters you delete or rename stay gone after a restart), Ctrl+K "place list", Ctrl+K "edit macro parameters", bottom drawer Cables > Part > Change....
Known limit: a starter deleted before the ledger existed comes back once, then stays gone.
