# PR 2020 dock sweep

Source at git 773935d1d7908a8a412d600b2cd1f575cde740c0 (HEAD.txt), main merged through #2032. Scenarios at 1366x768 and 1920x1080, check_layout in each:

- 24-: 11 run(s), 1 failed, 1 finding(s).
- 65-: 9 run(s), 0 failed, 0 finding(s).
- 1120-: 1 run(s), 0 failed, 0 finding(s).
- 1135-: 2 run(s), 0 failed, 0 finding(s).
- 1136-: 2 run(s), 0 failed, 0 finding(s).
- 1140-: 1 run(s), 0 failed, 0 finding(s).
- 1142-: 1 run(s), 0 failed, 0 finding(s).
- 1143-: 1 run(s), 0 failed, 0 finding(s).
- 1144-: 1 run(s), 0 failed, 0 finding(s).
- 1145-: 1 run(s), 0 failed, 0 finding(s).
- 1147-: 1 run(s), 0 failed, 0 finding(s).
- 1151-: 1 run(s), 0 failed, 1 finding(s).
- 1851-: 2 run(s), 0 failed, 0 finding(s).
- 1146-: 1 run(s), 0 failed, 0 finding(s).
- 1590-: 5 run(s), 0 failed, 2 finding(s).
- 1612-: 3 run(s), 1 failed, 3 finding(s).
- 9941: 2 run(s), 0 failed, 5 finding(s).
- 9942: 2 run(s), 0 failed, 2 finding(s).

Only failures: 224-macro-on-generated-page-1920 and 1612-live-why-open-coil-return-1920 (inside the 24- and 1612- runs); both fail the same way on clean main (baselined). 1142 and 1143 re-run after the scenario revert: 0 failed. Remaining findings are S4 'may overlap' notes. Docked windows pictured at both sizes: 9941 (macros, wire numbering, enclosure size and list) and 9942 (EPLAN import, rails and ducts, 3D align strip, calculations). Pictures, logs, results.json: /mnt/project-files/qa/pr2020-773935d1/
