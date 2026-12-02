# KoperCAD QA run

Platform linux, window sizes 1366x768. 1 run(s): 0 passed, 1 failed; 1 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796222734 (unix time), source at git 81cef43f9e.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Journey: workshop and bench output from the example project (11-journey-workshop-output) | Journeys | 1366x768 | fail | F-001 | 9 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S2 | Journeys | 1366x768 | file `/tmp/kopercad-test-user-5599/home/Documents/KoperCAD/*labels.pdf` missing or too small | shots/11-journey-workshop-output-1366x768-05-finding-1.png |

### F-001 S2 file `/tmp/kopercad-test-user-5599/home/Documents/KoperCAD/*labels.pdf` missing or too small

Scenario `11-journey-workshop-output` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text Export wire cut list (CSV)`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot export-1`
10. `expect_file "~/Documents/KoperCAD/*wire cut.csv" 20`
11. `key ctrl+k`
12. `wait 4`
13. `text Export bench cut list (PDF)`
14. `wait 6`
15. `key Enter`
16. `wait 30`
17. `shot export-2`
18. `expect_file "~/Documents/KoperCAD/*bench cut list.pdf" 1500`
19. `key ctrl+k`
20. `wait 4`
21. `text Export ferrule table (PDF)`
22. `wait 6`
23. `key Enter`
24. `wait 30`
25. `shot export-3`
26. `expect_file "~/Documents/KoperCAD/*ferrules.pdf" 1500`
27. `key ctrl+k`
28. `wait 4`
29. `text Export label sheets (PDF)`
30. `wait 6`
31. `key Enter`
32. `wait 30`
33. `shot export-4`
34. `expect_file "~/Documents/KoperCAD/*labels.pdf" 1500`

- Expected: the file exists and has at least 1500 bytes
- Saw: 0 bytes

![F-001](shots/11-journey-workshop-output-1366x768-05-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
