# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 1 passed, 1 failed; 1 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796153826 (unix time), source at git 0fb03f9268.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Safety, PLC and network symbols are found by Ctrl+K, place with their pins and stay inside the window (70-safety-plc-network-symbols) | Schematic | 1366x768 | pass | - | 5 |
| Safety, PLC and network symbols are found by Ctrl+K, place with their pins and stay inside the window (70-safety-plc-network-symbols) | Schematic | 1920x1080 | fail | F-001 | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Schematic | 1920x1080 | `iec/safety/light_curtain_rx` not in the project data | shots/70-safety-plc-network-symbols-1920x1080-02-finding-1.png |

### F-001 S3 `iec/safety/light_curtain_rx` not in the project data

Scenario `70-safety-plc-network-symbols` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `text "safety relay"`
5. `wait 5`
6. `key Enter`
7. `wait 10`
8. `expect "Click to place Safety relay"`
9. `click 330 150`
10. `wait 10`
11. `key Escape`
12. `key ctrl+k`
13. `text "light curtain receiver"`
14. `wait 5`
15. `key Enter`
16. `wait 10`
17. `click 600 150`
18. `wait 10`
19. `key Escape`
20. `key ctrl+k`
21. `text "plc cpu"`
22. `wait 5`
23. `key Enter`
24. `wait 10`
25. `click 330 380`
26. `wait 10`
27. `key Escape`
28. `key ctrl+k`
29. `text "ethernet switch"`
30. `wait 5`
31. `key Enter`
32. `wait 10`
33. `click 640 380`
34. `wait 10`
35. `key Escape`
36. `key ctrl+k`
37. `text "emergency stop 2 channel"`
38. `wait 5`
39. `key Enter`
40. `wait 10`
41. `click 840 150`
42. `wait 10`
43. `key Escape`
44. `shot symbols-placed`
45. `expect_scene "iec/safety/relay"`
46. `expect_scene "iec/safety/light_curtain_rx"`

- Expected: the scene dump contains `iec/safety/light_curtain_rx`
- Saw: not found

![F-001](shots/70-safety-plc-network-symbols-1920x1080-02-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
