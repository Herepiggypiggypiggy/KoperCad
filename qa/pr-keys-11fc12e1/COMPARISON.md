# Keys PR evidence, source at git 11fc12e1d5f30c0ad41dc302bc2cb5e85bd4ce8a

Head: 9 runs, 0 failed, check_layout in the new scenarios. 20916 Ctrl+Enter sends in Ask Claude (1366x768); 20917 Ctrl+7 opens
Commissioning from the Cabinet and from 3D (1366x768 and 1920x1080). Regression runs 10-ask-claude-wire-number, 09-ask-claude, 37-recover-discoverable pass.
Clean main 08d4c28: the program was built from the crates/ sources of origin/main 08d4c28 (the head's crates/ replaced by main's, scenarios kept), so
its report's "source at git" line shows the work tree's HEAD (11fc12e1), not main. Both new scenarios FAIL there at every size:
20916 the question is not sent (F-001..004), 20917 Commissioning ("Redlines") does not open from Cabinet or 3D (F-005..008).
Pictures: shots-head/ and shots-main/.
