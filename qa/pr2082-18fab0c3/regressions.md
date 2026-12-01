# Regressions, head 18fab0c3082aa260f8d1603937471377af55bde1 against clean main 28c8aef6d (same scenarios, both sizes)

Same existing scenarios on both: 1870, 1955, 9830, 186724, 06.

| Scenario | main | head |
| --- | --- | --- |
| 1870 step-health line (1366 and 1920) | fail (icon click lands on empty space) | pass |
| 1955, 9830, 186724, 06 | pass | pass |

Findings: the same S4 "controls may overlap" pairs on Parts windows on both (3, 3, 2 and 1 pairs per size, same counts); no new finding. main also had the S3 "step-health not on screen" finding from 1870, which is gone.
