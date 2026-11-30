# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796051922 (unix time), source at git 52b98417f9.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Plant data: networks, remote runs and the drop in the Electrical inputs (2007-plant-data) | Schematic | 1366x768 | pass | - | 3 |
| Plant data: networks, remote runs and the drop in the Electrical inputs (2007-plant-data) | Schematic | 1920x1080 | pass | F-001 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Schematic | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/2007-plant-data-1920x1080-04-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `2007-plant-data` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/plant-remote-motor.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text electrical inputs`
6. `wait 4`
7. `key Enter`
8. `wait 10`
9. `shot electrical-inputs-top`
10. `try scroll 1200 300 -300`
11. `try scroll 1750 300 -300`
12. `wait 6`
13. `shot plant-section`
14. `expect "Voltage networks"`
15. `expect "Drop (estimate)"`
16. `expect "Remote runs"`
17. `expect "Earthing system"`
18. `check_layout`
19. `key Escape`
20. `wait 4`
21. `key ctrl+k`
22. `wait 4`
23. `text calculations`
24. `wait 4`
25. `key Enter`
26. `wait 10`
27. `shot calculations`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Not now' over 'Motor starters'

![F-001](shots/2007-plant-data-1920x1080-04-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.

## Notes for the reviewer (added by the PR thread)

- Head: 52b98417f917a6b0df9d09000e151f7873ca4a3e. The program was built from this exact tree (clean working tree).
- Scenario `2007-plant-data` (new, in this PR) opens `qa/fixtures/plant-remote-motor.novo`, opens Check > Electrical inputs, scrolls to the Plant section and the Remote runs table, and then opens Calculations. Both sizes pass, `check_layout` ran at both.
- F-001 (S4, 1920x1080) is the Calculations window stacked over the docked Electrical inputs panel and the Pages dock: dialogs stack on purpose, see shots/2007-plant-data-1920x1080-04-finding-1.png.
- Regressions: `regression/` holds `20-regressions-critic` at both sizes: pass, 0 findings. It was run on this head only; I did not run it on a separate clean main build, because it shows no finding to baseline.
- Pictures to look at: shots/*-02-plant-section.png (Plant section and the "Drop (estimate)" column).
