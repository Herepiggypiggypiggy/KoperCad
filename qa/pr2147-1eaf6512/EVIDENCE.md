# Evidence for PR #2147 (running lesson overrides Ask me, now visible)

Code head: 1eaf651257267c4de06c1a86dcba5dc0e511441d. Pictures: /mnt/project-files/qa/pr2147-1eaf6512/ (not committed).

- Scenarios 21231 (1366x768) and 21232 (1920x1080): pass, report.md says "source at git 1eaf6512".
- Guard: both fail on clean main 01d2af6a (no "A lesson is running" line in Preferences).
- cargo test -p novo-app --lib: 2586 passed.
- SCH-143 itself does not reproduce in a clean project (see the PR text); this PR fixes the silent override found while looking.
