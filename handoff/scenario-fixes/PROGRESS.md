2026-12-01 14:00 UTC PR #2108 opened (ad0ec313): 5 stale scenarios refreshed; 9511/9512 deferred to after #2086.
2026-12-01 14:20 UTC #2086 merged; PR #2110 (code b11a8f64) fixes 9511/9512 by stepping to 4 of 6 on the -T1 triangle. #2108 READY (Main A).
2026-12-01 16:35 UTC #2108 and #2110 merged. PR #2131 (code 22f82894): 61 wait_s, sweep restarts the app on a lost keyboard (378 commands, 0 missing), scripts/qa-generate.sh.
2026-12-01 19:55 UTC PR #2140 (code 94502938): scenario 70 at 1920 clicks the light curtain beside the relay (overlap drop refused by the app, correctly).
2026-12-02 11:10 UTC PR #2191 (code 4dfcbf37): 604 expects 3D enabled and its empty state; 08-autopilot (fixed by #2152) and 1809 pass on main 697473b24.
2026-12-02 14:00 UTC #2191 merged. PR #2209 (code f1dcbc91): 192 was a real app bug (second Add review note loses typing: focus retry stopped at the first frame that held focus); fixed in review_notes.rs, 190-193 pass.
- 2026-12-02: PRs #2240 (11 label save dialog answered), #2241 (12 click inside the sheet frame at 1920), #2242 (795 wire_in_progress in the scene): three stale scenarios from the restructure gate run; the app behaviour was right in each case.
