# PR 2010 QA evidence

Source at git 5731d81d (HEAD.txt has the full sha). Pictures: `/mnt/project-files/qa/pr2010-5731d81d/{quiet,cable}/shots/`, 1366x768 and 1920x1080.

| Scenario | Sizes | Result |
| --- | --- | --- |
| 2010-quiet-autowire: Preferences > Connections shows "Ask me"; placement shows a proposal ("accept · Tab next"), no wire drawn; Connect tool starts a wire on a pin that carries a triangle; Cable tool hint | both | pass, check_layout clean |
| 2011-cable-all-cores: three wires between two parts accepted, one short click line over one wire takes all three as -W1 | both | pass, check_layout clean |

Regressions, baselined on clean main (origin/main, same scenarios, 1366x768 and 1920x1080): 07-autowire-pin-kind passes (3 runs); 08-autopilot* has 3 failed runs and 12 findings on this head and the same 3 and 12 (identical titles) on clean main; 1710 and 17103 pass. The full 904-scenario suite is too long for one session and was not run.
