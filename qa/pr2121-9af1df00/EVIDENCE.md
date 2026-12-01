# Addendum for PR #2121 after merging main again

Code head: 9af1df0026ae0f4cc84f4236770d10b80d3e0ea3 (main 3875844 merged, clean). Earlier evidence: qa/pr2121-b528be2e (same code, older main). Pictures: /mnt/project-files/qa/pr2121-9af1df00/.

- Scenarios 21211-21217 (this PR) and 21221-21223 (merged bridge refusal, SCH-092) at 1366x768 and 1920x1080: 12 runs, all pass. The refusal from #2122 and this PR do not contradict: #2121 leaves bridging untouched.
- novo-editor, novo-checks, novo-terminals, novo-canvas tests and the novo-app learn, macro, commissioning, inspector, terminals tests pass on this head.
- Guard scenarios fail on clean main (see the earlier evidence).
