# ALU-301 walk findings (owner: Aluminium lead thread)
Walks by real input, scenarios 4300-4304 at 1366x768 and 1920x1080. Evidence: /mnt/project-files/qa/alu301-walk3 (first full pass, findings below) and /mnt/project-files/qa/alu301-walk4 (after the fixes: 10 of 10 pass, 96 findings, all S4 "controls may overlap" = the Safety window floating over the sheet, checked in the pictures, no real overlap).
| # | Where | Finding | Fix | Status |
|---|---|---|---|---|
| 1 | walk 1 | Draft lessons are hidden from the palette ("No match") | status early | closed |
| 2 | walk 2 | Reading steps with a manual reason were not advanced by the walk | dropped `manual` on paused reading steps (pause is enough, W14) | closed |
| 3 | walk 3 | alu301-parts-data: wear-out line is at the bottom of the block, text said under the header | text and how lines in EN and NL | closed |
| 4 | walk 3 | alu301-parts-data: Actuator header shows PL below a at category 2 and the text was silent | sentence added, claims test | closed |
| 5 | walk 3 | alu301-estimate-honesty: label sits above the result line, the explaining words are the orange banner at the top | steps rewritten to the banner and the label, claims test on both strings | closed |
| 6 | walk 3 | alu301-estimate-honesty: Copy function as text click did not tick the step | the window now raises the click event; step has a solve | closed |
| 7 | walk 3 | alu301-estimate-honesty: SFF assumption was not on screen | moved to the copy step, where the copied text shows SFF; claims test | closed |
| 8 | walk 3 | how lines showed a chip "command palette: ui.confirm" | plain "press Enter" | closed |
| 9 | walk 3 | alu301-pl-calc: Sensor header still PL below a after the DCavg step, text silent | sentence added, claims test | closed |
| 10 | walk 3 | alu301-two-routes: PFHd on screen is 9.65e-8 (below 1e-7) next to PL d | sentence says so, claims test | closed |
| 11 | replay | number fields append typed text unless selected | solves press ctrl+a first | closed |
| 12 | walk 3 | controls below the fold of the Safety window (Actuator block, result line) | window scrolls the control a step points at into view | closed |
Open: PR waits for the safety engine PR 2895 to merge; status stays early until the laptop walk; Table 6 differences (category 2 DC low, category 3 DC 99 %) belong to the safety thread and are not quoted.
