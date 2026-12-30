2026-12-23 14:16 UTC PR 3213 ready at f8702818, review requested.
2026-12-23 14:45 UTC pushed 5f72490f: clean layout (door devices), menu scenario; per-surface Place rules.
2026-12-23 19:57 UTC pushed d7206270, local CI PASS, evidence rebuilt.

- 2026-12-24 16:25Z: PR 3496 opened and handed over (ventilation, water treatment, documents, gland fix).

- 2026-12-24 19:05Z: 3496 synced (de59d721); 3524 opened (switch contacts, Allow button); lessons finished and walked at both sizes on claude/pumping-lessons (96fb4556), PR after both merge.

2026-12-24 21:15Z: 3496 and 3524 merged. PR 3567 opened: Pump pit and Air unit windows that run the drawn control by water and
air, plus the two lessons. Models tested against hand calculations; generated stations and units run by themselves in 12 app tests.

2026-12-24 22:50Z: PR 3574 opened (Filter plant: dirt, backwash, dosing and UV lamp run the drawn sequence). 526 of 527 affected
app tests pass, the one failure is main's own (3571); 10 walks pass. 3567: lint repaired, new head fda1439e.

2026-12-25 07:05Z: night build. 3574 merged with 3567 in it. The stack moved to main 709a69da; 3603 in review. New drafts: dosing
station (3926), process checks (3942), small controllers (4029), three lessons (4039). All 34 novo-examples test programs pass.
