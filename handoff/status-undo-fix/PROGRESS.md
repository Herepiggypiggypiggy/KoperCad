2026-12-09 00:2x UTC 87b fix + 135b scenario committed on f8676f6; 21040 investigated, left red (flaky Live card press)
2026-12-09 UTC #2643 merged (87b fix, 135b scrolls). 21040 root cause found: stale selection rect after deselect made the Live card jump; fix in PR 2645 (branch claude/live-card-stable), evidence qa/pr2645-6573ccc6.
