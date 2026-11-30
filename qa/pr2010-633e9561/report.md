# PR 2010 QA evidence

Source at git 633e9561 (HEAD.txt has the full sha). Pictures: `/mnt/project-files/qa/pr2010-633e9561/{quiet-autowire,cable-all-cores}/shots/`, 1366x768 and 1920x1080.

| Scenario | Size | Result |
| --- | --- | --- |
| 2010-quiet-autowire (1366) and 2015-quiet-autowire-1920: Preferences window scrolled to CONNECTIONS, "Ask me" selected; placement shows the proposal "accept · Tab next" and no wire; Connect tool starts on a pin with a triangle; Cable tool | both | pass; check_layout clean except one S4 at 1920: the half-cut row at the bottom edge of the scrolled Preferences list (scroll clipping, not a control overlap) |
| 2011-cable-all-cores: three wires between two parts, one short click line over one wire takes all three as -W1 | both | pass, check_layout clean |

Preferences note: opening Preferences docks it at the right as a narrow pane whose list is cut off after "Menu names in the top bar" with a clipped orange "Do..." (Done) button. This is the same on clean main (origin/main, 1366x768) and is not touched by this PR; the pictures use the pane's maximise button to open the real window. It is a separate follow-up.

Regressions, baselined on clean main (same scenarios, both sizes): 07-autowire-pin-kind passes; 08-autopilot* has 3 failed runs and 12 findings on this head and identical ones on clean main; 1710 and 17103 pass. The full suite was not run.
