**QA gate: FAIL** (4 run(s), 4 failed, 4 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 91050-esc-closes-docked-standards | FAIL F-001 | FAIL F-002 |
| 91051-issues-rows-name-their-standard | FAIL F-003 | FAIL F-004 |

Blocking findings:

- F-001 S3 (Check, 1366x768): step failed: open qa/fixtures/chk-golden.kopercad
- F-002 S3 (Check, 1920x1080): step failed: open qa/fixtures/chk-golden.kopercad
- F-003 S3 (Check, 1366x768): `NFPA 79` not on screen
- F-004 S3 (Check, 1920x1080): `NFPA 79` not on screen
