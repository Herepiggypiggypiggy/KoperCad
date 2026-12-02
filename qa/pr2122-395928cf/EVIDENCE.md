# Evidence for PR #2122

Code head 395928cf (it only differs from 0fec5a88 by QA scenarios 2470, 2471, 7374, 7375). The evidence commit after it adds only this folder.

Scenarios (8 runs, 0 failed, 1 S4 layout note): 21221 / 21223 (4 and 6 bridged over 5 is refused, "terminal 5 lies between them", the guard), 21222 (lesson step shows the pointer on 5 and 6, bridge made, J1 in the drawer), 2470 / 2471 (bridge bar between neighbours), 7374 / 7375 (right-click rows).

Guard: 21221 and 21223 fail on main 15369a33 (the bridge is allowed there, `terminal 5 lies between` never on screen) and pass on this head.

Baseline: `--only terminal` (43 runs) on clean main 15369a33: 6 failed (21221, 21223, 2470, 2471 and 7374/7375 coordinates stale). On 395928cf (the four are fixed there): 4 failed (2470, 2471, 7374, 7375, all stale coordinates); Other S4 overlap notes (1923, 2835, 2846, 9942 at 1920x1080) are the same on main.

Not tested: Windows, other sizes. Known: the lesson still ticks the connect step when the bridge was refused (the command event stands in as the check).
