# PR 2092 evidence

Code head `56e8bfdb` (HEAD.txt has the full sha); every report says "source at git 56e8bfdb". Scenarios 7370, 7411 and 310 at 1366x768 and 1920x1080: all pass (7411 at 1366x768 has one S4 overlap note, the same as before).

Baseline on clean main `847f5458` (before this change): 7370, 7411 and 310 each failed with an S3 "not on screen" finding. 7370 and 7411: the hint text now sits behind the window's "?", so the scenarios were stale (tiles are the check now). 310: real bug, the parts offer replaced the "now wire its outputs" status line; fixed in `macro_actions.rs`.

Everything else in this PR (scripts, workflows, installer script, docs) cannot be exercised on Linux; the Windows-only list is in `handoff/installer-polish/PROGRESS.md`.
