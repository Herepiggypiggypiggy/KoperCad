# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 12 run(s): 12 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796052001 (unix time), source at git 60e0c8aac3.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Assign parts to all devices never gives a drive a power supply (1581-assign-all-never-matches-wrong-kind) | Parts | 1366x768 | pass | - | 2 |
| Assign parts to all devices never gives a drive a power supply (1581-assign-all-never-matches-wrong-kind) | Parts | 1920x1080 | pass | - | 2 |
| Assign parts to all devices with a long device list scrolls and keeps its buttons (1582-assign-all-long-list) | Parts | 1366x768 | pass | F-001 | 3 |
| Assign parts to all devices with a long device list scrolls and keeps its buttons (1582-assign-all-long-list) | Parts | 1920x1080 | pass | F-002 | 3 |
| Assign parts to all devices says plainly when no catalog part fits (1583-assign-all-nothing-fits) | Parts | 1366x768 | pass | - | 2 |
| Assign parts to all devices says plainly when no catalog part fits (1583-assign-all-nothing-fits) | Parts | 1920x1080 | pass | - | 2 |
| Assign parts to all devices offers nothing of another family for a limit switch, a meter or a generator (2008-assign-sensor-meter-generator) | Parts | 1366x768 | pass | - | 1 |
| Assign parts to all devices offers nothing of another family for a limit switch, a meter or a generator (2008-assign-sensor-meter-generator) | Parts | 1920x1080 | pass | - | 1 |
| Part terminals: assigning a part offers the usual pin names (1366x768) (2416-pin-offer) | Parts | 1366x768 | pass | - | 6 |
| Part terminals: assigning a part offers the usual pin names (1920x1080) (2417-pin-offer-1920) | Parts | 1920x1080 | pass | - | 6 |
| Part tools centre: catalog, assign, describe and clean up as tiles (7373-parts-centre) | Layout | 1366x768 | pass | - | 4 |
| Part tools centre: catalog, assign, describe and clean up as tiles (7373-parts-centre) | Layout | 1920x1080 | pass | - | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1582-assign-all-long-list-1366x768-03-finding-1.png |
| F-002 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1582-assign-all-long-list-1920x1080-03-finding-2.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1582-assign-all-long-list` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `click_text "New project"`
3. `wait 20`
4. `key ctrl+k`
5. `text "Motor starter DOL"`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `click_text Options`
10. `wait 10`
11. `click_text Place #1`
12. `wait 20`
13. `key Escape`
14. `key ctrl+k`
15. `text "Frequency converter drive"`
16. `wait 10`
17. `key Return`
18. `wait 20`
19. `click_text Options`
20. `wait 10`
21. `click_text Place #1`
22. `wait 20`
23. `key Escape`
24. `key ctrl+k`
25. `text "Power supply 24 V"`
26. `wait 10`
27. `key Return`
28. `wait 20`
29. `click_text Options`
30. `wait 10`
31. `click_text Place #1`
32. `wait 20`
33. `key Escape`
34. `key ctrl+k`
35. `text "PLC network with switch"`
36. `wait 10`
37. `key Return`
38. `wait 20`
39. `click_text Options`
40. `wait 10`
41. `click_text Place #1`
42. `wait 20`
43. `key Escape`
44. `key ctrl+k`
45. `text "Assign parts to all"`
46. `wait 10`
47. `key Return`
48. `wait 20`
49. `expect "Assign parts to all devices"`
50. `shot long-list-top`
51. `scroll 683 450 -300`
52. `wait 5`
53. `shot long-list-scrolled`
54. `expect "Cancel"`
55. `expect "Tick sure parts"`
56. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Untick all' over 'Schneider Electric LRD14'

![F-001](shots/1582-assign-all-long-list-1366x768-03-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1582-assign-all-long-list` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `click_text "New project"`
3. `wait 20`
4. `key ctrl+k`
5. `text "Motor starter DOL"`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `click_text Options`
10. `wait 10`
11. `click_text Place #1`
12. `wait 20`
13. `key Escape`
14. `key ctrl+k`
15. `text "Frequency converter drive"`
16. `wait 10`
17. `key Return`
18. `wait 20`
19. `click_text Options`
20. `wait 10`
21. `click_text Place #1`
22. `wait 20`
23. `key Escape`
24. `key ctrl+k`
25. `text "Power supply 24 V"`
26. `wait 10`
27. `key Return`
28. `wait 20`
29. `click_text Options`
30. `wait 10`
31. `click_text Place #1`
32. `wait 20`
33. `key Escape`
34. `key ctrl+k`
35. `text "PLC network with switch"`
36. `wait 10`
37. `key Return`
38. `wait 20`
39. `click_text Options`
40. `wait 10`
41. `click_text Place #1`
42. `wait 20`
43. `key Escape`
44. `key ctrl+k`
45. `text "Assign parts to all"`
46. `wait 10`
47. `key Return`
48. `wait 20`
49. `expect "Assign parts to all devices"`
50. `shot long-list-top`
51. `scroll 683 450 -300`
52. `wait 5`
53. `shot long-list-scrolled`
54. `expect "Cancel"`
55. `expect "Tick sure parts"`
56. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Untick all' over 'Schneider Electric LRD14'

![F-002](shots/1582-assign-all-long-list-1920x1080-03-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.

## Part too small (Issues list)
## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Issues lists Part too small for a 7 to 10 A overload relay on a 30 kW feeder (2009-part-too-small-issue) | Parts | 1366x768 | pass | - | 1 |
| Issues lists Part too small for a 7 to 10 A overload relay on a 30 kW feeder (2009-part-too-small-issue) | Parts | 1920x1080 | pass | - | 1 |

## Findings

## Notes for PR 2008

- Source at git 60e0c8aac3 (HEAD.txt). Sizes 1366x768 and 1920x1080, `check_layout` run in the new scenarios: clean.
- Both findings above (S4, 'Untick all' over a list row in 1582-assign-all-long-list) are the same one pair at each size on clean main (checked: main built and run the same way, also 1 pair at 1366x768 and 1 pair at 1920x1080). Not caused by this PR.
- New scenarios: `2008-assign-sensor-meter-generator` (no part of another family for a sensor, meter, generator; no LRD14, no pilot lamp, no Phoenix supply), `2009-part-too-small-issue` (Issues lists "Part too small"; fixture `qa/fixtures/part-too-small.kopercad` from `crates/novo-tests/examples/part_rating_fixture.rs`).

Scenario renamed to 2009-part-too-small-issue after CI found a duplicate number; no code change, so the run at 60e0c8aa stands.
