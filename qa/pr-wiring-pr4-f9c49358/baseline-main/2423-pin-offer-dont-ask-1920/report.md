# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 0 passed, 1 failed; 1 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796094450 (unix time), source at git 92647ef7c5.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Part terminals: do not ask again switches the offer off for the project and Project > Rules switches it on (1920x1080) (2423-pin-offer-dont-ask-1920) | Parts | 1920x1080 | fail | F-001 | 7 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1920x1080 | `Name the terminals like the pins` not on screen | shots/2423-pin-offer-dont-ask-1920-1920x1080-07-finding-1.png |

### F-001 S3 `Name the terminals like the pins` not on screen

Scenario `2423-pin-offer-dont-ask-1920` at 1920x1080. Kind: expect.

Steps:

1. `user_catalog qa/fixtures/pin-offer-parts.json`
2. `open qa/fixtures/pin-offer.kopercad`
3. `wait 30`
4. `key ctrl+a`
5. `wait 20`
6. `click_text "Choose..."`
7. `wait 20`
8. `click_text "QA QA-REL-1"`
9. `wait 20`
10. `expect "Name the terminals like the pins"`
11. `shot offer`
12. `click_text "Keep, and do not ask again in this project"`
13. `wait 20`
14. `shot never`
15. `expect_not "Name the terminals like the pins"`
16. `expect "Will not ask again in this project"`
17. `click_text "Change..."`
18. `wait 20`
19. `click_text "QA QA-REL-2"`
20. `wait 20`
21. `shot second-part-quiet`
22. `expect_not "Name the terminals like the pins"`
23. `key ctrl+k`
24. `wait 10`
25. `text rules`
26. `wait 10`
27. `key Return`
28. `wait 20`
29. `scroll 960 500 -600`
30. `wait 10`
31. `shot rules-off`
32. `click_text "Offer to rename a part's terminals after a part is assigned"`
33. `wait 10`
34. `shot rules-on`
35. `click_text "Done"`
36. `wait 20`
37. `click_text "Change..."`
38. `wait 20`
39. `click_text "QA QA-REL-1"`
40. `wait 20`
41. `shot offer-again`
42. `expect "Name the terminals like the pins"`

- Expected: a control or text containing `Name the terminals like the pins`
- Saw: not found in the widget tree

![F-001](shots/2423-pin-offer-dont-ask-1920-1920x1080-07-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
