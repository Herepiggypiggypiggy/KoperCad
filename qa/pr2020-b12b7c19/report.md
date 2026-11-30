# PR 2020 dock sweep

Source at git b12b7c19539e6ff588d5c3569372a399f98913b8 (HEAD.txt). Scenarios, both sizes, run on this source with the local novo-checks ALL 78 to 79 compile patch (main broke it; not in this PR):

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

Failures that are also red on clean main: 224-macro-on-generated-page-1920 and 1612-live-why-open-coil-return-1920. Everything else passes. Remaining findings are S4 'may overlap' notes. Pictures, logs and results.json: /mnt/project-files/qa/pr2020-b12b7c19/
