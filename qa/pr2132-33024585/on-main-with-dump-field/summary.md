**QA gate: FAIL** (2 run(s), 2 failed, 2 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 20186-linked-to-coil-is-not-a-refusal-1366x768 | FAIL F-001 | - |
| 20187-linked-to-coil-is-not-a-refusal-1920x1080 | - | FAIL F-002 |

Blocking findings:

- F-001 S3 (Schematic, 1366x768): `notice: Linked to -K1, refusal: false` not in the project data
- F-002 S3 (Schematic, 1920x1080): `notice: Linked to -K1, refusal: false` not in the project data
